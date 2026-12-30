//! The friends window: the session's friend
//! table (`eden_client::friends::FriendTable`, kept by the shell from the
//! account link's feed) projected as `eden_ui::game::friends_window::
//! FriendsView`, the window toggled by the bound action `0xb9` (`N`), and
//! its actions out.
//!
//! **Sends** (user actions only, exactly the client's):
//! The status selector's player status set → `CtoA 14 {player status}`, as a
//! [`super::super::WorldRequest::PlayerStatus`] the shell sends; the add box
//! and the menu's remove / move as a [`super::super::WorldRequest::Friend`] the
//! shell runs on its table (`FriendTable::request`: a local entry changes
//! there, a server one sends `CtoA 26` / `12`). Nothing is sent on open.
//!
//! What the host does as the client does: the five groups and their order, the
//! add boxes' gate, the collapse bits (all open at start), the menu's entries
//! per group and the table's broadcasts: an add, removal or update resets and
//! clears the edit controls; a refused add resets them without clearing and
//! writes its chat line (chat channel 7).
//!
//! The rename dialog (`eden_ui::game::friends_window::rename`) opens from menu
//! action 5; its OK sends the friend rename (`CtoA 27`) when its `Guid` still
//! names a friend (the friend lookup by GUID), and the answer closes it or shows
//! the refusal.
//!
//! The whisper (menu action 0 or a row's double click) goes to the chat's
//! `ChatHost::start_whisper` with the friend's character name.
//!
//! Eden-original glue; the rules are `eden_client::friends`'.

use eden_client::friends::{self as fr, FriendNotice, FriendRequest, FriendTable, action};
use eden_client::guild_window::seal;
use eden_client::ui_strings::{StringKey, StringService, WireHandle, WireText};
use eden_feeds::wire_release::release_all;
use eden_ui::game::friends_window::rename::{RenameDialog, RenameNotify};
use eden_ui::game::friends_window::{
    AddBoxView, FriendRowView, FriendsLook, FriendsNotify, FriendsView, FriendsWindow, GroupView,
};
use eden_ui::game::text::LabelText;
use eden_ui::game::{Notify, Resources, Tree};

use super::wire_pool::WirePool;

/// The bound action (`0xb9`, `N`).
pub(crate) const TOGGLE_FRIENDS: u16 = fr::TOGGLE_ACTION;
/// The friends window with a friend's action menu open.
pub(crate) const SHOT_MENU_PAGE: &str = "hud_friends_menu";
/// The friend row under the pointer.
pub(crate) const SHOT_HOVER_PAGE: &str = "hud_friends_hover";

/// A colour word (`0xAARRGGBB`) as RGBA.
const fn rgba(word: u32) -> [u8; 4] {
    let [alpha, red, green, blue] = word.to_be_bytes();
    [red, green, blue, alpha]
}

/// The window, the table it shows, and the requests.
#[derive(Debug)]
pub(crate) struct FriendsHost {
    table: FriendTable,
    /// The shell table's generation last copied.
    seen: Option<u64>,
    window: Option<FriendsWindow>,
    /// Bit `g` set = group `g` open.
    open: u32,
    wires: WirePool,
    /// The player's own coded name (`CharName`).
    own_name: Option<WireText>,
    own_handle: Option<(WireText, WireHandle)>,
    /// Taken notifies waiting for the frame.
    queued: Vec<FriendsNotify>,
    /// The hover shot page's pointer goes over the first row.
    hover_shot: bool,
    /// The status selector's picks (friend status), for the shell.
    statuses: Vec<u8>,
    /// The table's broadcasts waiting for the frame.
    notices: Vec<FriendNotice>,
    /// The friend-API requests, for the shell.
    requests: Vec<FriendRequest>,
    /// Refusals' chat lines (chat channel 7), coded.
    lines: Vec<Vec<u16>>,
    /// The title hotkey's label.
    hotkey: Option<LabelText>,
    /// The open rename dialog.
    rename: Option<Rename>,
    /// Texts a closed dialog held, released at the next frame.
    stale: Vec<WireHandle>,
    /// The whispers' character names, for the chat.
    whispers: Vec<Vec<u16>>,
    /// The open action menu's entry texts, kept in the
    /// string service until the next menu or a pick (the view's sweep
    /// released them the frame they were made: the entries lost their text).
    menu: Vec<Vec<u16>>,
    /// GWToolbox's look for this instance type.
    look: FriendsLook,
    /// …and "Show as Hidden" there.
    hidden: bool,
}

/// The rename dialog and what it keeps.
#[derive(Debug)]
struct Rename {
    dialog: RenameDialog,
    /// The friend's `Guid` (the friend lookup by GUID on OK).
    guid: [u8; 16],
    /// The error line's coded text, held in the string service.
    error: Option<WireHandle>,
    /// A marked name waiting for the frame's string service.
    invalid: Option<Vec<u16>>,
}

impl Rename {
    /// Closes the dialog; its held text, for the next frame to release.
    fn close(self, tree: &mut Tree) -> Option<WireHandle> {
        self.dialog.close(tree);
        self.error
    }

    /// The error line shows `units` (coded), replacing the last text.
    fn show(&mut self, tree: &mut Tree, service: &mut StringService, units: Option<Vec<u16>>) {
        let Some(wire) = units.and_then(seal) else {
            return;
        };
        if let Some(old) = self.error.take() {
            service.release(old);
        }
        let h = service.submit_wire(wire);
        self.error = Some(h);
        self.dialog.show_error(tree, Some(StringKey::Wire(h)));
    }
}

/// GWToolbox's `FriendListWindow` settings for the
/// instance type (`map`; a loading screen keeps Window): the look of the
/// client's friends window and whether it is hidden (`IsWidget` /
/// `IsWindow`, `FriendListWindow.cpp` 1020-1031: "Show as" 0 Window, 1
/// Widget, 2 Hidden).
pub(crate) fn look_of(
    get: impl Fn(eden_client::options::EdenPref) -> u32,
    map: Option<eden_client::agent_text::filter::MissionMap>,
) -> (FriendsLook, bool) {
    use eden_client::agent_text::filter::MissionMap as M;
    use eden_client::options::EdenPref as P;
    /// "Widget".
    const WIDGET: u32 = 1;
    /// "Hidden".
    const HIDDEN: u32 = 2;
    let mode = match map {
        Some(M::Outpost) => get(P::FriendsOutpostShowAs),
        Some(M::Explorable) => get(P::FriendsExplorableShowAs),
        Some(M::Loading) | None => 0,
    };
    let widget = (mode == WIDGET).then(|| eden_ui::game::friends_window::WidgetLook {
        lock_move: get(P::FriendsLockMove) != 0,
        lock_size: get(P::FriendsLockSize) != 0,
        hover: eden_client::qol::colour::rgba(get(P::FriendsHoverColour)),
    });
    let look = FriendsLook {
        hide_status: get(P::FriendsShowMyStatus) == 0,
        widget,
    };
    (look, mode == HIDDEN)
}

impl Default for FriendsHost {
    fn default() -> Self {
        Self {
            table: FriendTable::new(),
            seen: None,
            window: None,
            open: fr::GROUPS_OPEN,
            wires: WirePool::default(),
            own_name: None,
            own_handle: None,
            queued: Vec::new(),
            hover_shot: false,
            statuses: Vec::new(),
            notices: Vec::new(),
            requests: Vec::new(),
            lines: Vec::new(),
            hotkey: None,
            rename: None,
            stale: Vec::new(),
            whispers: Vec::new(),
            menu: Vec::new(),
            look: FriendsLook::default(),
            hidden: false,
        }
    }
}

impl FriendsHost {
    /// OURS: the player's own status, for scripts.
    pub(in crate::world_ui) const fn own_status(&self) -> u8 {
        self.table.player_status()
    }

    /// The shell's table when it changed, its broadcasts since the last
    /// pump, and the player's coded name.
    pub(crate) fn pump(
        &mut self,
        table: &FriendTable,
        notices: Vec<FriendNotice>,
        own_name: Option<WireText>,
    ) {
        if self.seen != Some(table.generation()) {
            self.seen = Some(table.generation());
            self.table = table.clone();
        }
        self.notices.extend(notices);
        self.own_name = own_name;
    }

    /// GWToolbox's `FriendListWindow` settings for this
    /// instance type (`crate::world_ui::WorldUi::friends_look`): the look and
    /// whether "Show as Hidden" applies.
    pub(crate) fn set_look(&mut self, look: FriendsLook, hidden: bool) {
        self.look = look;
        self.hidden = hidden;
    }

    /// The title hotkey's label (the title hotkey set).
    pub(crate) fn set_hotkey(&mut self, key: Option<LabelText>) {
        self.hotkey = key;
    }

    /// The bound action: toggles the window (with the pin when `pinning`,
    /// pref `0x67`). `true` when it was the toggle.
    pub(crate) fn key(&mut self, tree: &mut Tree, action: u16, pinning: bool) -> bool {
        if action != TOGGLE_FRIENDS {
            return false;
        }
        if let Some(w) = self.window.take() {
            w.close(tree);
            // The dialog is the window's group's child: it goes with it.
            self.close_rename(tree);
        } else {
            let w = FriendsWindow::open(tree, &FriendsView::default());
            eden_ui::game::widgets::window_frame::show_pin(tree, w.window, pinning);
            w.set_hotkey(tree, self.hotkey.clone());
            self.window = Some(w);
        }
        true
    }

    /// The window lays out again (the forms file).
    pub(crate) fn layout(&self, tree: &mut Tree, forms: Option<&eden_client::ui_forms::UiForms>) {
        if let Some(w) = &self.window {
            w.layout(tree, forms);
        }
    }

    /// The `hud_friends_menu` shot page: an invented friend
    /// in the window, its action menu opened by the next
    /// [`Self::shot_strings`] (the entries' names go through the string
    /// service the page hook lacks).
    pub(crate) fn open_shot(
        &mut self,
        tree: &mut Tree,
        forms: Option<&eden_client::ui_forms::UiForms>,
    ) {
        let mut table = FriendTable::new();
        let id = table.apply(&fr::FriendEvent::Data {
            state: 1,
            guid: [4; 16],
            friend_name: "Qz Acct".encode_utf16().collect(),
        });
        self.table = table;
        self.seen = None;
        if self.window.is_none() {
            self.key(tree, TOGGLE_FRIENDS, false);
        }
        self.layout(tree, forms);
        if let Some(row) = id {
            self.queued.push(FriendsNotify::MenuOpen { row });
        }
    }

    /// The shot page's frame with the string service: rows, then the menu.
    pub(crate) fn shot_strings(&mut self, tree: &mut Tree, service: &mut StringService) {
        if self.window.is_none() || (self.queued.is_empty() && !self.hover_shot) {
            return;
        }
        let menu = std::mem::take(&mut self.queued);
        self.frame(tree, service);
        self.queued = menu;
        self.frame(tree, service);
        // The hover page's pointer over the first row.
        if self.hover_shot
            && let Some(w) = self.window.as_ref()
        {
            let _ = w.hover_row(tree, 0);
        }
    }

    /// The hover shot page: the invented friend's row under
    /// the pointer, no menu.
    pub(crate) fn open_hover_shot(
        &mut self,
        tree: &mut Tree,
        forms: Option<&eden_client::ui_forms::UiForms>,
    ) {
        self.open_shot(tree, forms);
        self.queued.clear();
        self.hover_shot = true;
    }

    /// Closes the shot page's window and forgets its invented friend.
    pub(crate) fn close_shot(&mut self, tree: &mut Tree) {
        if let Some(w) = self.window.take() {
            w.close(tree);
            self.close_rename(tree);
        }
        self.table = FriendTable::new();
        self.seen = None;
        self.queued.clear();
        self.hover_shot = false;
    }

    /// The status selector's picks since the last call.
    pub(crate) fn take_statuses(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.statuses)
    }

    /// The whispers opened since the last call (character names).
    pub(crate) fn take_whispers(&mut self) -> Vec<Vec<u16>> {
        std::mem::take(&mut self.whispers)
    }

    /// The friend-API requests since the last call.
    pub(crate) fn take_requests(&mut self) -> Vec<FriendRequest> {
        std::mem::take(&mut self.requests)
    }

    /// The refusals' chat lines since the last call (queued chat messages `(7,
    /// ..)`), coded.
    pub(crate) fn take_lines(&mut self) -> Vec<Vec<u16>> {
        std::mem::take(&mut self.lines)
    }

    /// The rename dialog re-measures its labels.
    pub(crate) fn measured(&mut self, tree: &mut Tree, res: &mut Resources) {
        if let Some(r) = self.rename.as_mut() {
            r.dialog.relayout(tree, res);
        }
    }

    /// A notify for the rename dialog. `true` when taken.
    fn on_rename_notify(&mut self, tree: &mut Tree, n: Notify) -> bool {
        let Some(r) = self.rename.as_mut() else {
            return false;
        };
        match r.dialog.notify(tree, n) {
            RenameNotify::Pass(_) => return false,
            RenameNotify::Consumed => {}
            RenameNotify::Invalid(typed) => r.invalid = Some(typed.0),
            // OK: the friend lookup by GUID; a friend gone since does
            // nothing.
            RenameNotify::Rename(typed) => {
                if let Some(f) = self.table.find_by_guid(&r.guid) {
                    self.requests.push(FriendRequest::Rename {
                        id: f.id,
                        name: typed.0,
                    });
                    r.dialog.sent(tree);
                }
            }
            RenameNotify::Cancel => self.close_rename(tree),
        }
        true
    }

    /// Closes the rename dialog, if open.
    fn close_rename(&mut self, tree: &mut Tree) {
        if let Some(h) = self.rename.take().and_then(|r| r.close(tree)) {
            self.stale.push(h);
        }
    }

    /// A notify for the window. `true` when taken; its action runs at the
    /// next frame (which has the string service).
    pub(crate) fn on_notify(&mut self, tree: &mut Tree, n: Notify) -> bool {
        if self.on_rename_notify(tree, n) {
            return true;
        }
        let Some(w) = self.window.as_mut() else {
            return false;
        };
        match w.notify(tree, n) {
            FriendsNotify::Pass(_) => false,
            other => {
                self.queued.push(other);
                true
            }
        }
    }

    /// One frame: the broadcasts, the taken notifies, then the open window
    /// follows the table.
    pub(crate) fn frame(&mut self, tree: &mut Tree, service: &mut StringService) {
        release_all(service, std::mem::take(&mut self.stale));
        for n in std::mem::take(&mut self.notices) {
            self.on_broadcast(tree, service, n);
        }
        for n in std::mem::take(&mut self.queued) {
            self.act(tree, service, n);
        }
        // Text `0x2cb` with the typed name as param 7 for a marked name.
        if let Some(r) = self.rename.as_mut()
            && let Some(typed) = r.invalid.take()
        {
            r.show(tree, service, fr::rename::invalid_line(&typed));
        }
        if self.window.is_none() {
            return;
        }
        let view = self.view(service);
        for units in &self.menu {
            self.wires.keep(units.clone());
        }
        self.wires.sweep(service);
        if let Some(w) = self.window.as_mut() {
            w.update(tree, &view);
            // "Show as Hidden" in this instance type: kept
            // open, not drawn (the frame only: the open window's row stays
            // visible).
            tree.set_shown(w.window, !self.hidden);
        }
    }

    /// Builds the view from the table.
    fn view(&mut self, service: &mut StringService) -> FriendsView {
        // `CharName`: the player's coded name, submitted once per name.
        let char_name = self.own_name.as_ref().map(|name| {
            if let Some((held, h)) = &self.own_handle
                && held == name
            {
                return StringKey::Wire(*h);
            }
            if let Some((_, old)) = self.own_handle.take() {
                service.release(old);
            }
            let h = service.submit_wire(name.clone());
            self.own_handle = Some((name.clone(), h));
            StringKey::Wire(h)
        });
        let mut groups: Vec<Vec<&fr::Friend>> = vec![Vec::new(); fr::GROUP_HEADER.len()];
        for f in self.table.entries() {
            if let Some(g) = fr::group_of(f).and_then(|g| groups.get_mut(g)) {
                g.push(f);
            }
        }
        let map_name = |m: u32| {
            u16::try_from(m)
                .ok()
                .and_then(|m| eden_base::game_tables::exe_tables().0.name_id(m))
        };
        let wires = &mut self.wires;
        let groups = groups
            .into_iter()
            .enumerate()
            .map(|(g, mut rows)| {
                rows.sort_by(|a, b| fr::compare(a, b));
                GroupView {
                    header: fr::GROUP_HEADER.get(g).copied().unwrap_or(0),
                    open: self.open >> g & 1 == 1,
                    add: fr::add_prompt(g).map(|prompt| AddBoxView {
                        prompt,
                        enabled: fr::add_allowed(&self.table, g).unwrap_or(false),
                    }),
                    rows: rows
                        .iter()
                        .filter_map(|f| {
                            let name =
                                wires.key(service, fr::row_name(f, g, map_name(f.mission)))?;
                            Some(FriendRowView {
                                key: f.id,
                                name,
                                tag: fr::status_tag(f.status).map(StringKey::Id),
                                colour: rgba(fr::name_colour(g)),
                            })
                        })
                        .collect(),
                }
            })
            .collect();
        FriendsView {
            char_name,
            status_row: fr::status_row(self.table.player_status()).unwrap_or(0),
            groups,
            look: self.look,
        }
    }

    /// One broadcast.
    fn on_broadcast(&mut self, tree: &mut Tree, service: &mut StringService, n: FriendNotice) {
        let clear = match n {
            FriendNotice::Added(_) | FriendNotice::Removed(_) | FriendNotice::Updated { .. } => {
                true
            }
            FriendNotice::AddFailed { error, friend_name } => {
                self.lines.extend(fr::error_line(error, &friend_name));
                false
            }
            // The rename dialog's answer: done closes it, refused re-enables the
            // edit and Cancel and shows the refusal.
            FriendNotice::Renamed { name, error } => {
                if error == 0 {
                    self.close_rename(tree);
                } else if let Some(r) = self.rename.as_mut() {
                    r.dialog.refused(tree);
                    r.show(tree, service, fr::error_line(error, &name));
                }
                return;
            }
        };
        if let Some(w) = &self.window {
            w.reset_edits(tree, clear);
        }
    }

    /// One taken notify's action.
    fn act(&mut self, tree: &mut Tree, service: &mut StringService, n: FriendsNotify) {
        match n {
            FriendsNotify::Pass(_) | FriendsNotify::Consumed => {}
            FriendsNotify::Closed => {
                if let Some(w) = self.window.take() {
                    w.close(tree);
                }
                self.menu.clear();
                self.close_rename(tree);
            }
            FriendsNotify::Status(row) => {
                if let Some(&status) = fr::STATUS_BY_ROW.get(row) {
                    self.table.set_player_status(status);
                    self.statuses.push(status);
                }
            }
            FriendsNotify::Toggle(g) => {
                if let Some(bit) = 1u32.checked_shl(u32::try_from(g).unwrap_or(u32::MAX)) {
                    self.open ^= bit;
                }
            }
            FriendsNotify::MenuOpen { row } => self.open_menu(tree, service, row),
            FriendsNotify::MenuPick { row, action } => self.pick(tree, row, action),
            FriendsNotify::Add { group, name } => {
                // An existing friend name moves, else it is added. The box stays
                // disabled until a broadcast resets it.
                let category = fr::add_category(group);
                let request = match self.table.find_friend(&name.0) {
                    Some(f) => FriendRequest::Move { id: f.id, category },
                    None => FriendRequest::Add {
                        character_name: name.0.clone(),
                        friend_name: name.0,
                        category,
                    },
                };
                self.requests.push(request);
            }
        }
    }

    /// The menu's entries for `row`: one per action of its group.
    fn open_menu(&mut self, tree: &mut Tree, service: &mut StringService, row: u32) {
        let Some(f) = self.table.get(row) else {
            return;
        };
        let Some(group) = fr::group_of(f) else {
            return;
        };
        // The action button's name is the friend name.
        let name = f.friend_name.clone();
        self.menu.clear();
        let entries: Vec<(u32, StringKey)> = fr::menu_actions(group)
            .into_iter()
            .filter_map(|a| {
                let units = fr::action_text(a, &name)?;
                self.menu.push(units.clone());
                Some((a, self.wires.key(service, Some(units))?))
            })
            .collect();
        if let Some(w) = self.window.as_mut() {
            w.open_menu(tree, row, &entries);
        }
    }

    /// A menu pick: 1 / 3 move the friend to category 1 / 2, 2 / 4 remove it.
    fn pick(&mut self, tree: &mut Tree, row: u32, picked: u32) {
        self.menu.clear();
        let Some(f) = self.table.get(row) else {
            return;
        };
        let request = match picked {
            // The character name, the only one the chat can address.
            action::WHISPER => {
                self.whispers.push(f.character_name.clone());
                return;
            }
            // One rename dialog at a time.
            action::RENAME => {
                let (name, guid) = (f.friend_name.clone(), f.guid);
                self.close_rename(tree);
                self.rename = Some(Rename {
                    dialog: RenameDialog::open(tree, &name),
                    guid,
                    error: None,
                    invalid: None,
                });
                return;
            }
            action::REMOVE | action::REMOVE_IGNORED => FriendRequest::Remove(row),
            action::TO_FRIENDS => FriendRequest::Move {
                id: row,
                category: fr::category::FRIEND,
            },
            action::TO_IGNORE => FriendRequest::Move {
                id: row,
                category: fr::category::IGNORE,
            },
            _ => return,
        };
        self.requests.push(request);
    }
}

/// The shot page's invented view (`hud::shot`): profession names stand in for
/// the coded friend names (the shot has no string service for wire text); two
/// present friends (one away), an offline one, an ignored one.
pub(super) fn shot_view() -> FriendsView {
    let name =
        |p: u8| StringKey::Id(eden_client::profession_string_id(p).unwrap_or(fr::GROUP_HEADER[0]));
    let row = |key: u32, p: u8, group: usize, status: u8| FriendRowView {
        key,
        name: name(p),
        tag: fr::status_tag(status).map(StringKey::Id),
        colour: rgba(fr::name_colour(group)),
    };
    let group = |g: usize, rows: Vec<FriendRowView>| GroupView {
        header: fr::GROUP_HEADER.get(g).copied().unwrap_or(0),
        open: true,
        add: fr::add_prompt(g).map(|prompt| AddBoxView {
            prompt,
            enabled: true,
        }),
        rows,
    };
    FriendsView {
        char_name: Some(name(1)),
        look: FriendsLook::default(),
        status_row: 0,
        groups: vec![
            group(0, vec![row(1, 2, 0, 1), row(2, 3, 0, 3)]),
            group(1, vec![row(3, 4, 1, 0)]),
            group(2, vec![row(4, 5, 2, 0)]),
            group(3, Vec::new()),
            group(4, Vec::new()),
        ],
    }
}

#[cfg(test)]
mod tests {
    use eden_client::friends::{FriendEvent, FriendNotice, FriendRequest, FriendTable, category};
    use eden_client::ui_strings::StringService;
    use eden_ui::game::Notify;
    use eden_ui::game::friends_window::{FriendsNotify, Typed};

    use super::{FriendsHost, action};
    use crate::world_ui::test_support::stepped_1024x768 as tree;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// A list of one friend, and its row id.
    fn friend_table(guid: [u8; 16], name: &str) -> (FriendTable, u32) {
        let mut table = FriendTable::new();
        let id = table
            .apply(&FriendEvent::Data {
                state: 1,
                guid,
                friend_name: u(name),
            })
            .expect("a row");
        (table, id)
    }

    /// The add box and the menu become friend-API requests for the shell;
    /// a refusal's broadcast becomes the chat channel 7 line. Invented names.
    #[test]
    fn actions_become_requests_and_a_refusal_a_chat_line() {
        let mut tree = tree();
        let mut service = StringService::unavailable();
        let (table, id) = friend_table([4; 16], "Qz Acct");
        let mut host = FriendsHost::default();
        host.pump(&table, table.clone().take_notices(), None);
        host.queued.push(FriendsNotify::Add {
            group: 0,
            name: Typed(u("Qz New")),
        });
        // An existing friend name typed into the ignore box moves.
        host.queued.push(FriendsNotify::Add {
            group: 2,
            name: Typed(u("Qz Acct")),
        });
        host.queued.push(FriendsNotify::MenuPick {
            row: id,
            action: action::REMOVE,
        });
        host.frame(&mut tree, &mut service);
        assert_eq!(
            host.take_requests(),
            vec![
                FriendRequest::Add {
                    character_name: u("Qz New"),
                    friend_name: u("Qz New"),
                    category: category::FRIEND,
                },
                FriendRequest::Move {
                    id,
                    category: category::IGNORE,
                },
                FriendRequest::Remove(id),
            ]
        );
        host.pump(
            &table,
            vec![FriendNotice::AddFailed {
                error: 0x24,
                friend_name: u("Qz New"),
            }],
            None,
        );
        host.frame(&mut tree, &mut service);
        let lines = host.take_lines();
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].first().copied(),
            Some(eden_client::friends::error_line(0x24, &u("Qz New")).unwrap()[0])
        );
    }

    /// The
    /// action menu's entries, text `action` with the friend name as param 7
    /// stay in the string service while the menu is open, across frames; a pick
    /// lets them go. Fails when the menu's texts are not kept through the
    /// view's sweep.
    #[test]
    fn the_action_menu_keeps_its_named_entries_while_open() {
        let mut tree = tree();
        let mut service = StringService::unavailable();
        let (table, id) = friend_table([4; 16], "Qz Acct");
        let mut host = FriendsHost::default();
        host.pump(&table, table.clone().take_notices(), None);
        assert!(host.key(&mut tree, super::TOGGLE_FRIENDS, false));
        host.frame(&mut tree, &mut service);
        let rows = service.wires();
        host.queued.push(FriendsNotify::MenuOpen { row: id });
        host.frame(&mut tree, &mut service);
        let entries = host.menu.len();
        assert!(entries > 0, "the friend's actions");
        for want in &host.menu {
            let name = u("Qz Acct");
            assert!(
                want.windows(name.len()).any(|w| w == name.as_slice()),
                "the entry carries the friend name"
            );
        }
        for _ in 0..2 {
            host.frame(&mut tree, &mut service);
            assert_eq!(service.wires(), rows + entries, "kept while open");
        }
        host.queued.push(FriendsNotify::MenuPick {
            row: id,
            action: action::WHISPER,
        });
        host.frame(&mut tree, &mut service);
        assert_eq!(service.wires(), rows, "a pick lets them go");
    }

    /// Menu action 5 opens the rename dialog; its OK becomes the friend rename for
    /// the friend its `Guid` names; a refusal re-enables the edit and shows the
    /// refusal; a done one closes it. Invented names.
    #[test]
    fn the_rename_dialog_runs_the_rename_round_trip() {
        let mut tree = tree();
        let mut service = StringService::unavailable();
        let (table, id) = friend_table([9; 16], "Qz Acct");
        let mut host = FriendsHost::default();
        host.pump(&table, Vec::new(), None);
        host.queued.push(FriendsNotify::MenuPick {
            row: id,
            action: action::RENAME,
        });
        host.frame(&mut tree, &mut service);
        let (edit, ok, error) = {
            let d = &host.rename.as_ref().expect("open").dialog;
            (d.edit, d.ok, d.error)
        };
        for ch in "Qz".chars() {
            for n in tree.text(ch).notifies {
                host.on_notify(&mut tree, n);
            }
        }
        assert!(tree.is_enabled(ok));
        assert!(host.on_notify(&mut tree, Notify::Activated(ok)));
        assert_eq!(
            host.take_requests(),
            vec![FriendRequest::Rename { id, name: u("Qz") }]
        );
        assert!(!tree.is_enabled(edit), "disabled until the answer");
        host.pump(
            &table,
            vec![FriendNotice::Renamed {
                name: u("Qz"),
                error: 0x25,
            }],
            None,
        );
        host.frame(&mut tree, &mut service);
        assert!(tree.is_enabled(edit));
        assert!(tree.visible(error), "the refusal shows");
        host.pump(
            &table,
            vec![FriendNotice::Renamed {
                name: u("Qz"),
                error: 0,
            }],
            None,
        );
        host.frame(&mut tree, &mut service);
        assert!(host.rename.is_none(), "done: closed");
    }

    /// The menu's whisper (and a row's double click, which the window turns
    /// into the same pick) addresses the CHARACTER name.
    #[test]
    fn the_whisper_addresses_the_character_name() {
        let mut tree = tree();
        let mut service = StringService::unavailable();
        let (mut table, id) = friend_table([3; 16], "Qz Acct");
        table.apply(&FriendEvent::Notify {
            status: 1,
            guid: [3; 16],
            friend_name: u("Qz Acct"),
            character_name: u("Qz Char"),
        });
        let mut host = FriendsHost::default();
        host.pump(&table, Vec::new(), None);
        host.queued.push(FriendsNotify::MenuPick {
            row: id,
            action: action::WHISPER,
        });
        host.frame(&mut tree, &mut service);
        assert_eq!(host.take_whispers(), vec![u("Qz Char")]);
        assert!(host.take_requests().is_empty(), "nothing is sent");
    }

    /// The "Show as" modes per instance type, the locks and
    /// the hover colour into the widget look, `show_my_status` into the
    /// status row; a loading screen keeps Window. Fails when the outpost and
    /// explorable modes are swapped.
    #[test]
    fn the_show_as_modes_follow_the_instance_type() {
        use eden_client::agent_text::filter::MissionMap as M;
        use eden_client::options::EdenPref as P;
        let prefs = |p: P| match p {
            P::FriendsOutpostShowAs | P::FriendsLockMove => 1,
            P::FriendsExplorableShowAs => 2,
            P::FriendsHoverColour => 0x3399_9999,
            _ => 0,
        };
        let (look, hidden) = super::look_of(prefs, Some(M::Outpost));
        assert!(!hidden && look.hide_status);
        let w = look.widget.expect("Widget in an outpost");
        assert!(w.lock_move && !w.lock_size);
        assert_eq!(w.hover, [0x99, 0x99, 0x99, 0x33]);
        let (look, hidden) = super::look_of(prefs, Some(M::Explorable));
        assert!(
            hidden && look.widget.is_none(),
            "Hidden in an explorable area"
        );
        let (look, hidden) = super::look_of(prefs, Some(M::Loading));
        assert!(!hidden && look.widget.is_none());
    }
}
