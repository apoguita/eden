//! The chat feed: the game link's finalized messages into the chat model and
//! window, and the window's sent lines out
//! ([`ChatHost::take_sent`], [`compose_line`]); the world hands them to the
//! flow as `CtoS 100` (`crate::world_ui`).
//!
//! `eden-client` has no `eden-network` edge, so the link's types stop here:
//! [`incoming`] copies one `eden_link::game::ChatMessage` into an
//! `eden_client::chat::Incoming`, field for field, with no logic. [`Sinks`]
//! is the model's `WireSink` over both halves of the string pipeline: a line
//! the log drops is released from the service and from `eden-ui`'s store in
//! the same call. [`ChatHost`]
//! holds the model, the window and an inbox for the world's game content.
//!
//! **Nothing here logs a message, a name or a count derived from either**
//! — drops are counted inside the model by category only.

use std::collections::VecDeque;
use std::path::PathBuf;

use eden_client::chat::compose::{self, Outgoing};
use eden_client::chat::sent::{RecentWhispers, SentLog};
use eden_client::chat::{ChatModel, ChatTab, ChatUnits, Incoming, KeptLine, Sender, WireSink};
use eden_client::ui_forms::UiForms;
use eden_client::ui_strings::{StringKey, StringService, WireHandle, WireText};
use eden_link::game::{ChatMessage, ChatSender};
use eden_ui::game::chat::{ChatEvent, ChatWindow, SentLine, keys};
use eden_ui::game::strings::Strings;
use eden_ui::game::{KeyEvent, Notify, Tree};

/// The finalized messages the inbox holds before the oldest go: the link's
/// own queue bound (`CHAT_LOG_SIZE`).
pub const MAX_INBOX: usize = eden_link::game::MAX_QUEUED_CHAT_MESSAGES;

/// One item of the chat feed, in arrival order: a finalized message, or a
/// player-table row the `94`/`97` senders are named from (`89`/`90`;
/// the slot is all those two carry). The name is personal
/// data: `Debug` prints no unit of it.
#[derive(Clone)]
pub enum ChatFeedItem {
    /// A finalized message.
    Message(ChatMessage),
    /// `89 ClassPlayer`: slot `slot` is this character.
    Player {
        /// The player-table slot.
        slot: u16,
        /// The character name, UTF-16.
        name: Vec<u16>,
    },
    /// `90 ClassPlayerBlank`: slot `slot` is empty.
    Blank {
        /// The player-table slot.
        slot: u16,
    },
    /// `60 BadgeUpdate`, slot `slot`'s beta-mode badges
    /// (`eden_client::qol::beta_modes`); the chat model skips it.
    Badges {
        /// The player-table slot.
        slot: u16,
        /// The bits set.
        set: u32,
        /// The bits cleared first.
        clear: u32,
    },
}

impl std::fmt::Debug for ChatFeedItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Message(message) => f.debug_tuple("Message").field(message).finish(),
            Self::Player { slot, .. } => f.debug_struct("Player").field("slot", slot).finish(),
            Self::Blank { slot } => f.debug_struct("Blank").field("slot", slot).finish(),
            Self::Badges { slot, set, clear } => f
                .debug_struct("Badges")
                .field("slot", slot)
                .field("set", set)
                .field("clear", clear)
                .finish(),
        }
    }
}

impl From<ChatMessage> for ChatFeedItem {
    fn from(message: ChatMessage) -> Self {
        Self::Message(message)
    }
}

/// The player-table rows of the link's class records (`89`, `90`) as feed
/// items; a slot past `u16` (the finalizes' wire width) is no chat sender.
pub fn player_rows(records: &[eden_link::kinds::KindEvent]) -> Vec<ChatFeedItem> {
    use eden_link::kinds::KindEvent;
    records
        .iter()
        .filter_map(|record| match record {
            KindEvent::Player { player, name, .. } => Some(ChatFeedItem::Player {
                slot: u16::try_from(*player).ok()?,
                name: name.0.clone(),
            }),
            KindEvent::PlayerBlank { player, .. } => Some(ChatFeedItem::Blank {
                slot: u16::try_from(*player).ok()?,
            }),
            // `60`, the name tags' badges.
            KindEvent::Badges { player, set, clear } => Some(ChatFeedItem::Badges {
                slot: u16::try_from(*player).ok()?,
                set: *set,
                clear: *clear,
            }),
            _ => None,
        })
        .collect()
}

/// The game link's finalized messages on their way from the session worker
/// (where `LinkGame` polls the link) to the UI thread (where the window
/// lives): one bounded queue, shared by the two ends. Past [`MAX_INBOX`] the
/// oldest goes and is counted. It holds `ChatMessage`s and player rows
/// ([`ChatFeedItem`]), whose strings redact their `Debug`; its own `Debug`
/// prints counts only.
#[derive(Clone, Default)]
pub struct ChatInbox(std::sync::Arc<std::sync::Mutex<InboxState>>);

#[derive(Default)]
struct InboxState {
    queue: VecDeque<ChatFeedItem>,
    overflowed: u64,
}

impl std::fmt::Debug for ChatInbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (queued, overflowed) = self
            .0
            .lock()
            .map_or((0, 0), |s| (s.queue.len(), s.overflowed));
        f.debug_struct("ChatInbox")
            .field("queued", &queued)
            .field("overflowed", &overflowed)
            .finish()
    }
}

impl ChatInbox {
    /// Appends the link's messages (the session side).
    pub fn extend(&self, messages: impl IntoIterator<Item = ChatMessage>) {
        self.extend_feed(messages.into_iter().map(ChatFeedItem::Message));
    }

    /// Appends feed items, player rows included (the session side).
    pub fn extend_feed(&self, items: impl IntoIterator<Item = ChatFeedItem>) {
        let Ok(mut state) = self.0.lock() else {
            return;
        };
        for item in items {
            if state.queue.len() >= MAX_INBOX {
                state.queue.pop_front();
                state.overflowed = state.overflowed.saturating_add(1);
            }
            state.queue.push_back(item);
        }
    }

    /// Takes the queued messages (tests; the player rows queued with them
    /// go).
    #[cfg(any(test, feature = "test-support"))]
    pub fn take(&self) -> Vec<ChatMessage> {
        self.take_feed()
            .into_iter()
            .filter_map(|item| match item {
                ChatFeedItem::Message(message) => Some(message),
                _ => None,
            })
            .collect()
    }

    /// Takes everything queued, in order (the UI side).
    pub fn take_feed(&self) -> Vec<ChatFeedItem> {
        self.0
            .lock()
            .map_or_default(|mut s| s.queue.drain(..).collect())
    }

    /// Messages dropped at [`MAX_INBOX`].
    #[cfg(any(test, feature = "test-support"))]
    pub fn overflowed(&self) -> u64 {
        self.0.lock().map_or(0, |s| s.overflowed)
    }
}

/// A link message built the way the link builds one (tests): a `93` chunk of
/// `units`, then the system's `94` finalize on `channel`, through
/// `eden-network`'s own accumulator (a dev-dependency; `ChatMessage` is
/// `#[non_exhaustive]`).
#[cfg(any(test, feature = "test-support"))]
#[allow(clippy::expect_used, reason = "tests only, in this crate and above")]
pub fn link_message(channel: u8, units: &[u16]) -> ChatMessage {
    use eden_network::game::chat::ChatAccumulator;
    use eden_network::game::typed::{ChatText, CommChannel, GameMessage, SYSTEM_SENDER_SLOT};

    let mut accumulator = ChatAccumulator::default();
    let chunk = accumulator.push(&GameMessage::ChatChunk(ChatText(units.to_vec())));
    assert!(chunk.is_none(), "a chunk finalizes nothing");
    accumulator
        .push(&GameMessage::ChatFinalize {
            player: SYSTEM_SENDER_SLOT,
            channel: CommChannel(channel),
        })
        .expect("a finalize completes the message")
}

/// One link message as the model's input; `None` for a sender kind this
/// build of the link adds and the model does not know yet.
pub fn incoming(message: &ChatMessage) -> Option<Incoming> {
    let units = |u: &[u16]| ChatUnits::from_wire(u.to_vec());
    let sender = match &message.sender {
        ChatSender::System => Sender::System,
        ChatSender::Slot(slot) => Sender::Slot(*slot),
        ChatSender::Agent { name, .. } => Sender::Agent {
            name: units(&name.0),
        },
        ChatSender::External { name, guild_tag } => Sender::External {
            name: units(&name.0),
            guild_tag: units(&guild_tag.0),
        },
        ChatSender::PlayerSlot(slot) => Sender::PlayerSlot(*slot),
        _ => return None,
    };
    Some(Incoming {
        channel: message.channel.0,
        sender,
        text: units(&message.text.0),
    })
}

/// What a line Enter sent puts on the wire: the `CtoS 100` fields (`agent`,
/// composed text) through `eden_client::chat::compose`, `selected` the manual
/// selection. `None`: nothing goes out — a local command (`/wiki`,
/// [`wiki_line`]; `/help`, [`help_line`]; `/report`, [`report_line`]), a line
/// past a cap, or a whisper with an empty name box (unless typed with its own
/// designator, `"Name,text`).
pub fn compose_line(line: &SentLine, selected: Option<u32>) -> Option<(u32, Vec<u16>)> {
    let bypass = line
        .typed
        .first()
        .is_some_and(|c| compose::BYPASS.contains(c));
    if line.tab == ChatTab::Whisper && !bypass && line.name.is_empty() {
        return None;
    }
    match compose::compose(line.tab, &line.typed, &line.name, selected) {
        Ok(Outgoing::Send { agent, text }) => Some((agent, text)),
        Ok(Outgoing::Local(_)) | Err(_) => None,
    }
}

/// The text of a sent line that is `/armory` (the Armory's local command,
/// `eden_client::armory::parse_command`; `compose` keeps it off the wire):
/// for `SessionWorld::armory_command`. `None` for any other line.
pub fn armory_line(line: &SentLine) -> Option<String> {
    let local = compose::local_command(&line.typed, line.tab);
    (local == Some(compose::LocalCommand::Armory)).then(|| String::from_utf16_lossy(&line.typed))
}

/// Whether a sent line is `/help` or an alias: the Help window opens.
pub fn help_line(line: &SentLine) -> bool {
    compose::local_command(&line.typed, line.tab) == Some(compose::LocalCommand::Help)
}

/// The name a sent `/report` line opens the report window for: the whisper
/// tab's. `None` for any other line.
pub fn report_line(line: &SentLine) -> Option<&[u16]> {
    let local = compose::local_command(&line.typed, line.tab);
    (local == Some(compose::LocalCommand::Report)).then_some(&line.name[..])
}

/// The page a sent `/wiki` line opens: a wiki search for the text after the
/// command, the main page without one. `None` for any other line. The text is
/// the player's: never logged.
pub fn wiki_line(line: &SentLine) -> Option<String> {
    let local = compose::local_command(&line.typed, line.tab);
    if local != Some(compose::LocalCommand::Wiki) {
        return None;
    }
    let typed = String::from_utf16_lossy(&line.typed);
    let term = typed.split_once(' ').map_or("", |(_, rest)| rest);
    Some(eden_client::help_guide::wiki_search(term))
}

/// The model's sink over the service and `eden-ui`'s store.
pub struct Sinks<'a> {
    /// Keeps and resolves the lines.
    pub service: &'a mut StringService,
    /// The UI's string states.
    pub strings: &'a mut Strings,
}

impl WireSink for Sinks<'_> {
    fn submit(&mut self, text: WireText) -> WireHandle {
        self.service.submit_wire(text)
    }

    fn release(&mut self, handle: WireHandle) {
        self.service.release(handle);
        self.strings.release(handle);
    }
}

/// One input of the next pump, in arrival order: a message, or a player-table
/// row the messages after it are named from.
#[derive(Debug)]
enum Queued {
    Message(Incoming),
    Player {
        slot: u16,
        name: ChatUnits,
    },
    Whisper(QueuedWhisper),
    /// A reply name off a system text.
    ReplyName(ReplyName),
}

/// A reply name; `Debug` prints its length.
struct ReplyName(Vec<u16>);

impl std::fmt::Debug for ReplyName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ReplyName([{} units])", self.0.len())
    }
}

/// An `AtoC 12` whisper past its filter: the sender and the composed line
/// (`friends::whisper::line`). A third party's name and words: `Debug`
/// prints lengths.
struct QueuedWhisper {
    sender: Vec<u16>,
    line: Vec<u16>,
}

impl std::fmt::Debug for QueuedWhisper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "QueuedWhisper([{} units], [{} units])",
            self.sender.len(),
            self.line.len()
        )
    }
}

/// The chat model, its window and the messages waiting for the next pump.
#[derive(Debug, Default)]
pub struct ChatHost {
    model: ChatModel,
    window: Option<ChatWindow>,
    inbox: VecDeque<Queued>,
    /// Messages the inbox dropped at [`MAX_INBOX`].
    overflowed: u64,
    /// Where the window's `ChatState` pref lives ([`prefs`]); `None` keeps
    /// nothing.
    store: Option<PathBuf>,
    /// Lines Enter sent, for [`ChatHost::take_sent`].
    sent: Vec<SentLine>,
    /// A keep's rows, added at the next [`ChatHost::pump`] (it has the sinks).
    restored: Vec<KeptLine>,
    /// The friend table generation the ignore list was copied from.
    ignores_from: Option<u64>,
    /// The feed's player rows and name pings for GWToolbox's chat
    /// lines and taskbar flash (`crate::world_ui::hud::qol`), until taken;
    /// at most [`MAX_INBOX`], the oldest dropped.
    qol_taps: VecDeque<crate::chat_feed::qol_filter::QolTap>,
    /// The chat lines that can raise a desktop
    /// notification (`eden_client::qol::toast`), until taken; at most
    /// [`MAX_INBOX`], the oldest dropped.
    toast_taps: VecDeque<ToastTap>,
    /// GWToolbox's chat filter categories (`ChatFilter`), as the
    /// world UI last set them; a message they block is not queued.
    qol_filter: crate::chat_feed::qol_filter::QolChatFilter,
    /// Toast lines with coded words, waiting for their received
    /// line to resolve (`ChatBody::Decoded`); at most [`MAX_INBOX`].
    toast_coded: VecDeque<(eden_client::qol::toast::Trigger, Option<u16>, StringKey)>,
    /// GWToolbox's `clear_chat_message_when_hiding_chat`
    /// And whether the window was closed at the last pump.
    clear_on_hide: bool,
    was_closed: Option<bool>,
    /// Players' lines (`StoC 97`: slot, channel,
    /// coded text) past the chat filter, for their speech bubbles, until
    /// taken; at most [`MAX_INBOX`], the oldest dropped.
    bubble_taps: VecDeque<(u16, u8, Vec<u16>)>,
}

/// A received line a toast may show. Holds a player's words:
/// `Debug` prints the trigger only.
pub struct ToastTap {
    /// Which trigger.
    pub trigger: eden_client::qol::toast::Trigger,
    /// The sender and the words, or the decoded line.
    pub text: eden_client::qol::toast::ChatBody,
    /// The sender's player slot, for team chat's own-line test.
    pub slot: Option<u16>,
}

impl std::fmt::Debug for ToastTap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToastTap")
            .field("trigger", &self.trigger)
            .finish_non_exhaustive()
    }
}

/// What the chat keeps from one world to the next (`crate::shell`): the
/// log's rows, the sent log and the typed, unsent fragment, and the system
/// lines not shown yet (one said as the world goes). The game keeps
/// all three across a map change and drops them at a character change;
/// GWToolbox's Chat Log module (`GWToolboxdll/Unused/ChatLog.cpp`) keeps them
/// across that too — Eden's pref `EdenKeepChat`. Holds the player's text:
/// `Debug` prints counts only.
#[derive(Clone, Default)]
pub struct KeptChat {
    lines: Vec<KeptLine>,
    sent: SentLog,
    whispers: RecentWhispers,
    draft: Vec<u16>,
    queued: Vec<Incoming>,
}

impl std::fmt::Debug for KeptChat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptChat")
            .field("lines", &self.lines.len())
            .field("sent", &self.sent)
            .field("whispers", &self.whispers)
            .field("draft", &self.draft.len())
            .field("queued", &self.queued.len())
            .finish()
    }
}

impl ChatHost {
    /// A host whose window keeps its `ChatState` pref at `store`.
    pub fn with_store(store: Option<PathBuf>) -> Self {
        Self {
            store,
            ..Self::default()
        }
    }

    /// Opens the window (once) when the forms file has its forms, in the
    /// saved open/closed state (open without one).
    pub fn open(&mut self, tree: &mut Tree, forms: &UiForms) {
        if self.window.is_none() {
            self.window = ChatWindow::open(tree, forms).ok();
            let saved = self.store.as_deref().and_then(prefs::load);
            if let (Some(window), Some(state)) = (self.window.as_mut(), saved) {
                window.set_state(tree, state);
            }
        }
    }

    /// Queues the link's feed for the next [`ChatHost::pump`]: messages and
    /// the player rows that name their senders, in order.
    pub fn push(&mut self, items: impl IntoIterator<Item = impl Into<ChatFeedItem>>) {
        for item in items {
            let item = item.into();
            // GWToolbox's lines and name-ping flash read the feed.
            if let Some(tap) = crate::chat_feed::qol_filter::QolTap::of(&item) {
                if self.qol_taps.len() >= MAX_INBOX {
                    self.qol_taps.pop_front();
                }
                self.qol_taps.push_back(tap);
            }
            let queued = match item {
                // GWToolbox's chat filter (`hud::qol`).
                ChatFeedItem::Message(message) if self.qol_filter.blocks(&message) => continue,
                ChatFeedItem::Message(message) => {
                    // A player's line, for its bubble.
                    if let ChatSender::PlayerSlot(slot) = &message.sender {
                        if self.bubble_taps.len() >= MAX_INBOX {
                            self.bubble_taps.pop_front();
                        }
                        self.bubble_taps.push_back((
                            *slot,
                            message.channel.0,
                            message.text.0.clone(),
                        ));
                    }
                    match incoming(&message) {
                        Some(message) => Queued::Message(message),
                        None => continue,
                    }
                }
                ChatFeedItem::Player { slot, name } => Queued::Player {
                    slot,
                    name: ChatUnits::from_wire(name),
                },
                // Tapped above, nothing for the chat model: a blanked slot
                // keeps its name there (`ChatModel::set_player`).
                ChatFeedItem::Blank { .. } | ChatFeedItem::Badges { .. } => continue,
            };
            self.queue(queued);
        }
    }

    /// GWToolbox's `clear_chat_message_when_hiding_chat`.
    pub const fn set_clear_on_hide(&mut self, on: bool) {
        self.clear_on_hide = on;
    }

    /// GWToolbox's `block_messages_from_inactive_channels`.
    pub const fn set_block_inactive(&mut self, on: bool) {
        self.model.set_block_inactive(on);
    }

    /// GWToolbox's `ChatSettings.cpp` 369–372: the window's state changed to closed
    /// since the last pump, with the switch on: the typed message goes.
    fn qol_clear_on_hide(&mut self, tree: &mut Tree) {
        let Some(window) = self.window.as_ref() else {
            self.was_closed = None;
            return;
        };
        let closed = window.state() == eden_ui::game::chat::ChatState::Closed;
        if eden_client::qol::popups::clears_chat_draft(self.clear_on_hide, self.was_closed, closed)
        {
            window.set_draft(tree, &[]);
        }
        self.was_closed = Some(closed);
    }

    /// GWToolbox's chat filter for the messages pushed from now.
    pub fn set_qol_filter(&mut self, filter: crate::chat_feed::qol_filter::QolChatFilter) {
        self.qol_filter = filter;
    }

    /// The players' lines since the last call,
    /// oldest first.
    pub fn take_bubble_taps(&mut self) -> Vec<(u16, u8, Vec<u16>)> {
        self.bubble_taps.drain(..).collect()
    }

    /// The feed's taps since the last call, oldest first.
    pub fn take_qol_taps(&mut self) -> Vec<crate::chat_feed::qol_filter::QolTap> {
        self.qol_taps.drain(..).collect()
    }

    /// A line a toast may show, kept until taken.
    fn tap_toast(taps: &mut VecDeque<ToastTap>, tap: ToastTap) {
        if taps.len() >= MAX_INBOX {
            taps.pop_front();
        }
        taps.push_back(tap);
    }

    /// The toast lines since the last call, oldest first.
    pub fn take_toast_taps(&mut self) -> Vec<ToastTap> {
        self.toast_taps.drain(..).collect()
    }

    /// The coded toast lines whose received line resolved
    /// become taps with the decoded line (GWToolbox's `AsyncDecodeStr`
    /// callback); a failed one goes without a toast, a pending one waits.
    fn decode_toasts(&mut self, strings: &mut Strings) {
        use eden_client::qol::toast::ChatBody;
        use eden_ui::game::strings::{StringState, plain_text};
        let mut waiting = VecDeque::new();
        for (trigger, slot, key) in self.toast_coded.drain(..) {
            match strings.get(key) {
                StringState::Pending => waiting.push_back((trigger, slot, key)),
                StringState::Ready(text) => {
                    let tap = ToastTap {
                        trigger,
                        text: ChatBody::Decoded(plain_text(&text)),
                        slot,
                    };
                    Self::tap_toast(&mut self.toast_taps, tap);
                }
                StringState::Failed(_) => {}
            }
        }
        self.toast_coded = waiting;
    }

    /// The session's observer flag into the model, before [`Self::pump`]
    /// (`97` on chat channel 11 uses `0x66c` while observing).
    pub fn set_observing(&mut self, observing: bool) {
        self.model.set_observing(observing);
    }

    /// Queues one message already copied off the link.
    pub fn push_incoming(&mut self, message: Incoming) {
        self.queue(Queued::Message(message));
    }

    /// Queues a line this program writes itself: coded `units` from the
    /// system sender on `channel`.
    pub fn system_line(&mut self, channel: u8, units: Vec<u16>) {
        self.push_incoming(Incoming {
            channel,
            sender: Sender::System,
            text: eden_client::chat::ChatUnits::from_wire(units),
        });
    }

    /// [`Self::system_line`] of `text` as written; nothing when it cannot be
    /// made a literal.
    pub fn system_text(&mut self, channel: u8, text: &str) {
        if let Some(units) = eden_client::qol::lines::literal_body(text) {
            self.system_line(channel, units);
        }
    }

    /// Queues an `AtoC 12` whisper that passed the whisper filter preference:
    /// `sender`'s literal name and the composed line.
    pub fn push_whisper(&mut self, sender: &[u16], line: Vec<u16>) {
        self.queue(Queued::Whisper(QueuedWhisper {
            sender: sender.to_vec(),
            line,
        }));
    }

    /// Adds `name` to the reply names, in arrival order with the lines
    /// (`chat::system_text`).
    pub fn push_reply_name(&mut self, name: &[u16]) {
        self.queue(Queued::ReplyName(ReplyName(name.to_vec())));
    }

    /// The friend table's ignored character names (category 2) become the
    /// model's ignore list, copied again when the table changes.
    pub fn set_ignores(&mut self, table: &eden_client::friends::FriendTable) {
        if self.ignores_from == Some(table.generation()) {
            return;
        }
        self.ignores_from = Some(table.generation());
        self.model.ignores_mut().replace(
            table
                .entries()
                .filter(|f| f.category == eden_client::friends::category::IGNORE)
                .map(|f| ChatUnits::from_wire(f.character_name.clone())),
        );
    }

    fn queue(&mut self, queued: Queued) {
        if self.inbox.len() >= MAX_INBOX {
            self.inbox.pop_front();
            self.overflowed = self.overflowed.saturating_add(1);
        }
        self.inbox.push_back(queued);
    }

    /// Takes the queued messages into the model and shows its rows; a player
    /// row fills the model's table (`StoC 89`) for the messages after it.
    pub fn pump(&mut self, tree: &mut Tree, sinks: &mut Sinks<'_>) {
        self.qol_clear_on_hide(tree);
        let restored = std::mem::take(&mut self.restored);
        if !restored.is_empty() {
            self.model.restore(&restored, sinks);
        }
        for queued in self.inbox.drain(..) {
            match queued {
                // A drop is counted by the model, by category; nothing to do
                // here.
                Queued::Message(message) => {
                    let toast = self.model.toast_line(&message);
                    let received = self.model.receive(&message, sinks);
                    match (received, toast) {
                        (Ok(_), Some((trigger, Some(text), slot))) => Self::tap_toast(
                            &mut self.toast_taps,
                            ToastTap {
                                trigger,
                                text: eden_client::qol::toast::ChatBody::Parts(text),
                                slot,
                            },
                        ),
                        // Coded words: the received line, once it resolves.
                        (Ok(line), Some((trigger, None, slot))) => {
                            if self.toast_coded.len() >= MAX_INBOX {
                                self.toast_coded.pop_front();
                            }
                            self.toast_coded.push_back((trigger, slot, line.key()));
                        }
                        _ => {}
                    }
                }
                Queued::Player { slot, name } => self.model.set_player(slot, name),
                // The sound and the line are the model's; the reply name is the
                // edit's.
                Queued::Whisper(QueuedWhisper { sender, line }) => {
                    let name = ChatUnits::from_wire(sender.clone());
                    let toast = eden_client::qol::toast::whisper_text(&sender, &line);
                    let received = self.model.receive_whisper(&name, line, sinks).is_ok();
                    if received && let Some(text) = toast {
                        Self::tap_toast(
                            &mut self.toast_taps,
                            ToastTap {
                                trigger: eden_client::qol::toast::Trigger::Whisper,
                                text: eden_client::qol::toast::ChatBody::Parts(text),
                                slot: None,
                            },
                        );
                    }
                    if received && let Some(window) = self.window.as_mut() {
                        window.add_whisper(&sender);
                    }
                }
                Queued::ReplyName(ReplyName(name)) => {
                    if let Some(window) = self.window.as_mut() {
                        window.add_whisper(&name);
                    }
                }
            }
        }
        if !self.toast_coded.is_empty() {
            self.decode_toasts(sinks.strings);
        }
        let sounds = self.model.take_sounds();
        if let Some(window) = &self.window {
            window.play(tree, sounds);
            window.sync(tree, &self.model);
        }
    }

    /// A shot page's end: the log emptied (its rows released), the window
    /// in step; lines still queued (the next page's) stay.
    pub fn clear_log(&mut self, tree: &mut Tree, sinks: &mut Sinks<'_>) {
        self.model.clear(sinks);
        if let Some(window) = &self.window {
            window.sync(tree, &self.model);
        }
    }

    /// The keep for the next world: the rows, the sent log, the fragment.
    pub fn keep(&self, tree: &mut Tree) -> KeptChat {
        let (sent, whispers, draft) = self
            .window
            .as_ref()
            .map_or_default(|w| (w.sent_log().clone(), w.whispers().clone(), w.draft(tree)));
        // Not a player's: this world's table names its sender. It names the
        // players in a system line too, so those are put in here.
        let queued = self.inbox.iter().filter_map(|q| match q {
            Queued::Message(m) if m.sender == Sender::System => Some(Incoming {
                text: self
                    .model
                    .name_slots(&m.text)
                    .unwrap_or_else(|| m.text.clone()),
                ..m.clone()
            }),
            _ => None,
        });
        KeptChat {
            lines: self.model.kept(),
            sent,
            whispers,
            draft,
            queued: queued.collect(),
        }
    }

    /// Starts a whisper to `name` (the friends window's whisper).
    pub fn start_whisper(&mut self, tree: &mut Tree, name: &[u16]) {
        if let Some(window) = self.window.as_mut() {
            window.start_whisper(tree, name);
        }
    }

    /// `/chat <tab>` (GWToolbox's `OnChatUI_Callback`): as the tab's Shift key
    /// does; the state change is saved as a key's is.
    pub fn start_tab(&mut self, tree: &mut Tree, tab: ChatTab) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        if let (Some(ChatEvent::State(state)), Some(store)) = (
            window.on_key(tree, keys::ChatKey::Tab(tab)),
            self.store.as_deref(),
        ) {
            prefs::save(store, state);
        }
    }

    /// A keep from the last world: the rows (added at the next pump), the
    /// sent log and the fragment.
    pub fn restore(&mut self, tree: &mut Tree, kept: KeptChat) {
        self.restored = kept.lines;
        for message in kept.queued {
            self.push_incoming(message);
        }
        if let Some(window) = self.window.as_mut() {
            window.set_sent_log(kept.sent);
            window.set_whispers(kept.whispers);
            window.set_draft(tree, &kept.draft);
        }
    }

    /// A key, before the tree: the message edit's own keys
    /// while it has the focus; with nothing focused, the chat's Shift keys,
    /// then the game's bound actions (`action`: what the binds give the key).
    /// Nothing while a modal frame is up (the logout dialog's Enter and Escape
    /// win). `true` when the chat used it.
    pub fn key(&mut self, tree: &mut Tree, ev: &KeyEvent, action: Option<u16>) -> bool {
        let Some(window) = self.window.as_mut() else {
            return false;
        };
        if tree.modal().is_some() {
            return false;
        }
        let event = if let Some(edit) = window.edit_key(tree, ev) {
            self.sent.extend(window.take_sent());
            edit
        } else if tree.key_focus().is_some() || !ev.pressed || ev.repeat {
            return false;
        } else if let Some(key) =
            ChatWindow::registered(ev).or_else(|| action.and_then(keys::action_key))
        {
            window.on_key(tree, key)
        } else {
            return false;
        };
        if let (Some(ChatEvent::State(state)), Some(store)) = (event, self.store.as_deref()) {
            prefs::save(store, state);
        }
        true
    }

    /// Closes the chat, as the close-UI key does; the state pref saved as the
    /// toggle key saves it.
    pub fn close_state(&mut self, tree: &mut Tree) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        if window.state() != eden_ui::game::chat::ChatState::Closed {
            window.set_state(tree, eden_ui::game::chat::ChatState::Closed);
            if let Some(store) = self.store.as_deref() {
                prefs::save(store, eden_ui::game::chat::ChatState::Closed);
            }
        }
    }

    /// Puts `units` into the message edit, nothing is sent; too long, the
    /// refusal is queued as a system line (`keys::ADD_TEXT_TOO_LONG` on
    /// comm 7).
    pub fn add_text(&mut self, tree: &mut Tree, units: &[u16]) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        match window.add_text(tree, units) {
            keys::AddText::Added(Some(ChatEvent::State(state))) => {
                if let Some(store) = self.store.as_deref() {
                    prefs::save(store, state);
                }
            }
            keys::AddText::Added(_) => {}
            keys::AddText::TooLong => self.push_incoming(Incoming {
                channel: keys::ADD_TEXT_TOO_LONG_COMM,
                sender: Sender::System,
                text: ChatUnits::coded(keys::ADD_TEXT_TOO_LONG),
            }),
        }
    }

    /// A filter box: the model's filter follows the box. The state button:
    /// the new state is saved.
    pub fn on_notify(&mut self, tree: &mut Tree, notify: Notify) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        match window.on_notify(tree, notify) {
            Some(ChatEvent::Filter { comm, filtered }) => {
                self.model.set_filtered(comm, filtered);
                window.sync(tree, &self.model);
            }
            Some(ChatEvent::State(state)) => {
                if let Some(store) = self.store.as_deref() {
                    prefs::save(store, state);
                }
            }
            Some(ChatEvent::Tab(_)) | None => {}
        }
    }

    /// A web link clicked in the log (`eden_ui::game::chat::WebLink`), after
    /// [`Self::on_notify`]; taken once.
    pub fn take_clicked_link(&mut self, tree: &mut Tree) -> Option<String> {
        let link = self.window.as_ref()?.take_clicked_link(tree)?;
        Some(link.url().to_owned())
    }

    /// A sender's name double-clicked in the log, after [`Self::on_notify`];
    /// taken once.
    pub fn take_target_name(&mut self, tree: &mut Tree) -> Option<Vec<u16>> {
        let name = self.window.as_ref()?.take_target_name(tree)?;
        Some(name.units().to_vec())
    }

    /// A template link clicked in the log (`eden_ui::game::chat::TemplateLink`),
    /// after [`Self::on_notify`]; taken once.
    pub fn take_clicked_template(
        &mut self,
        tree: &mut Tree,
    ) -> Option<eden_ui::game::chat::TemplateLink> {
        self.window.as_ref()?.take_clicked_template(tree)
    }

    /// Each frame: the tabs take their native widths once their labels
    /// landed (`ChatWindow::layout_tabs`).
    pub fn layout(
        &mut self,
        tree: &mut Tree,
        res: &mut eden_ui::game::Resources,
        skills: impl FnOnce() -> Option<eden_client::skill::SkillData>,
    ) {
        if let Some(window) = self.window.as_mut() {
            let now = eden_client::player_stats::filetime_now();
            let zone = eden_platform::utc_offset_seconds(now).unwrap_or(0);
            window.set_now(tree, now, zone);
            window.layout_tabs(tree, res);
            // The template links' skill codes decode against the exe's tables.
            window.set_template_tables(tree, skills);
        }
    }

    /// The line [`Self::suggest`] will ask a context for, if it will.
    pub fn suggest_due(&self, tree: &mut Tree) -> Option<String> {
        self.window.as_ref()?.suggest_due(tree)
    }

    /// Each frame: the command suggestions follow the typed line
    /// (`ChatWindow::suggest`; OURS).
    pub fn suggest(
        &mut self,
        tree: &mut Tree,
        on: bool,
        context: impl FnOnce() -> eden_client::qol::command_list::Context,
    ) {
        if let Some(window) = self.window.as_mut() {
            window.suggest(tree, on, context);
        }
    }

    /// OURS: the rows' texts, oldest first, for a Python script.
    pub fn row_keys(&self) -> impl Iterator<Item = eden_client::ui_strings::StringKey> {
        self.model.lines().map(eden_client::chat::ChatLine::key)
    }

    /// The window is closed (the log alone), or there is none.
    pub fn is_closed(&self) -> bool {
        self.window
            .as_ref()
            .is_none_or(|w| w.state() == eden_ui::game::chat::ChatState::Closed)
    }

    /// The Options window's "Show chat timestamps": `Some`
    /// draws each row's arrival time with these flags.
    pub fn set_timestamps(
        &self,
        tree: &mut Tree,
        flags: Option<eden_client::player_stats::TimeFlags>,
    ) {
        if let Some(window) = &self.window {
            window.set_timestamps(tree, flags);
        }
    }

    /// GWToolbox's channel colours on the log (the token colours
    /// go to the string service's palette).
    pub fn set_colours(
        &self,
        tree: &mut Tree,
        colours: eden_client::qol::chat_colours::ChatColours,
    ) {
        if let Some(window) = &self.window {
            window.set_colours(tree, colours);
        }
    }

    /// GWToolbox's "Open web links from templates" (`openlinks`).
    pub fn set_open_links(&self, tree: &mut Tree, open: bool) {
        if let Some(window) = &self.window {
            window.set_open_links(tree, open);
        }
    }

    /// GWToolbox's chat window font size.
    pub fn set_font_size(&self, tree: &mut Tree, index: usize) {
        if let Some(window) = &self.window {
            window.set_font_size(tree, index);
        }
    }

    /// The lines Enter sent since the last call, in order, for the world to
    /// compose and send ([`compose_line`]).
    pub fn take_sent(&mut self) -> Vec<SentLine> {
        std::mem::take(&mut self.sent)
    }

    /// The window (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn window(&self) -> Option<&ChatWindow> {
        self.window.as_ref()
    }

    /// The model (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn model(&self) -> &ChatModel {
        &self.model
    }

    /// Messages the inbox dropped.
    #[cfg(any(test, feature = "test-support"))]
    pub fn overflowed(&self) -> u64 {
        self.overflowed
    }

    /// Messages queued and not yet pumped (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn queued(&self) -> usize {
        self.inbox.len()
    }

    /// The queued messages' bodies, oldest first (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn queued_texts(&self) -> Vec<ChatUnits> {
        self.inbox
            .iter()
            .filter_map(|q| match q {
                Queued::Message(m) => Some(m.text.clone()),
                _ => None,
            })
            .collect()
    }

    /// The queued messages' channels, oldest first (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn queued_channels(&self) -> Vec<u8> {
        self.inbox
            .iter()
            .filter_map(|q| match q {
                Queued::Message(m) => Some(m.channel),
                _ => None,
            })
            .collect()
    }

    /// Closes the window and empties the log, releasing every line. The world
    /// drops its whole game scene on leaving, service included, so only a test
    /// closes one while the scene lives.
    #[cfg(any(test, feature = "test-support"))]
    pub fn close(&mut self, tree: &mut Tree, sinks: &mut Sinks<'_>) {
        if let Some(window) = self.window.take() {
            window.close(tree);
        }
        self.model.clear(sinks);
        self.inbox.clear();
    }
}

pub mod disk;
pub use eden_base::prefs;
pub mod qol_filter;

#[cfg(test)]
mod tests;
