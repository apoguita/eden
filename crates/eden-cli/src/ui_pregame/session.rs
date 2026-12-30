//! The pregame screens' side of a session flow (`ui_flow`): the login
//! fields handed to the flow and its updates followed. The world a Play
//! reaches is the shell's to host ([`crate::shell`]); the screens show the
//! loading screen until the shell takes the window.

use std::rc::Rc;
use std::sync::Arc;

use eden_client::session::flow::{AccountAlias, FlowStage, FlowUpdate, MapEntry};
use eden_client::{CharacterName, DeleteOutcome, PregameCharacters};
use eden_ui::game::screens::char_select::slot_order_after_delete;
use eden_ui::game::screens::loading::LoadingProgress;
use eden_ui::game::screens::{PregameModel, Screen};
use eden_ui::game::{Resources, Tree};

use super::{PregameContent, Selection, exe_tables, loading, report};
use crate::ui_flow::{FlowCommand, PlayedCard, SessionLink, SessionResume, SessionUpdate};
use eden_client::ui_forms::UiForms;

/// The screens' side of a session flow.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent screen states")]
pub(super) struct SessionScreens {
    pub(super) link: SessionLink,
    /// Log In was pressed; its credentials are taken after the input.
    pub(super) submit_login: bool,
    /// The flow asked for a one-time code (the second-factor
    /// dialog is up).
    pub(super) awaiting_code: bool,
    /// The dialog's OK was pressed; the code is taken after
    /// the input.
    pub(super) submit_code: bool,
    /// The forced rename's OK for this roster card; the name is taken
    /// after the input.
    pub(super) submit_rename: Option<(usize, bool)>,
    /// The account-create key page's Next was
    /// pressed; the key is taken after the input.
    pub(super) submit_key: bool,
    /// Edit Account's key send (`None` the check, `Some(force)` the add);
    /// the key is taken after the input.
    #[allow(
        clippy::option_option,
        reason = "none, the check, or the add with its force"
    )]
    pub(super) edit_key: Option<Option<bool>>,
    /// A server delete's roster slot, until the shrunk roster arrives.
    pub(super) deleted: Option<usize>,
    /// An offline create's roster slot, until the grown roster arrives.
    pub(super) created: Option<usize>,
    /// Where `StoC 405` sent the player, once it arrived; cleared when the
    /// player is back in the pregame.
    pub(super) in_world: Option<MapEntry>,
    /// The flow's last stage, as its updates said.
    pub(super) stage: Option<FlowStage>,
    /// A command went to the flow and no update has come back yet.
    pub(super) answer_due: bool,
    /// The account's current character, as the flow last named it
    /// (`FlowUpdate::CurrentCharacter`, a slot of the roster it follows,
    /// which is the screens' `model.roster`): what a fresh character select
    /// selects. `None` until the flow names one.
    pub(super) current: Option<Selection>,
    /// The game accounts the next `ChooseAccount` stage offers
    /// (`FlowUpdate::GameAccounts`, sent just before it). Redacted in
    /// `Debug`.
    pub(super) game_accounts: Vec<AccountAlias>,
    /// When Log In sent the sign-in, until a stage other than `Connecting`
    /// comes back or Cancel: the "connecting" box is open, and shows
    /// [`eden_ui::game::screens::net_cancel::SHOW_AFTER`] later.
    pub(super) connecting_at: Option<std::time::Instant>,
}

impl SessionScreens {
    fn new(link: SessionLink) -> Self {
        Self {
            link,
            submit_login: false,
            awaiting_code: false,
            submit_code: false,
            submit_rename: None,
            submit_key: false,
            edit_key: None,
            deleted: None,
            created: None,
            in_world: None,
            stage: None,
            answer_due: false,
            current: None,
            game_accounts: Vec::new(),
            connecting_at: None,
        }
    }

    /// Sends a command that the flow answers with an update.
    pub(super) fn ask(&mut self, command: FlowCommand) {
        self.answer_due = true;
        self.link.send(command);
    }

    /// The window must keep drawing without input: an answer is due or the
    /// flow is between stages. A sign-in refused twice for the same reason
    /// is told again by the worker (`ui_flow::repeated_refusal`).
    pub(super) fn wants_frames(&self) -> bool {
        self.answer_due
            || matches!(
                self.stage,
                Some(
                    FlowStage::Connecting
                        | FlowStage::Deleting
                        | FlowStage::Joining
                        | FlowStage::LeavingWorld
                        | FlowStage::CreateJoining
                )
            )
    }
}

/// The card in `roster` with `held`'s name, as the select frame's card update
/// selects by name; `None` when no card has it (a
/// deleted or renamed character), as the client then selects nothing.
pub(super) fn reselect(roster: &PregameCharacters, held: &PlayedCard) -> Option<usize> {
    let name = &held.roster.characters().get(held.index)?.name;
    roster
        .characters()
        .iter()
        .position(|card| same_name(&card.name, name))
}

/// The client's string compare `== 0`, as `<=` both ways
/// (`CharacterName::sorts_at_or_before`): no text leaves either name.
fn same_name(a: &CharacterName, b: &CharacterName) -> bool {
    a.sorts_at_or_before(b) && b.sorts_at_or_before(a)
}

impl PregameContent {
    /// The login screen with no session yet: no roster until the server's
    /// arrives (the slot order and capacity are the server's too, and
    /// neither is modelled: arrival order, no empty cards). The shell's
    /// [`ui_demo::Build`](crate::ui_demo::Build); the session comes with
    /// [`Self::adopt_session`].
    pub(crate) fn for_session(
        tree: &mut Tree,
        res: &mut Resources,
        forms: Option<UiForms>,
    ) -> Box<dyn crate::ui_demo::Content> {
        Box::new(Self::session_screens(tree, res, forms))
    }

    pub(super) fn session_screens(
        tree: &mut Tree,
        res: &mut Resources,
        forms: Option<UiForms>,
    ) -> Self {
        let mut model = PregameModel::demo();
        model.roster = Arc::new(PregameCharacters::from_login(0, 0, Vec::new()));
        model.slot_order = Vec::new();
        model.capacity = None;
        (model.missions, model.card_frame) = exe_tables();
        Self::with_model(tree, res, forms, Screen::Login, model)
    }

    /// The screens take `link`; with `resume` (the shell rebuilt them after
    /// the world) they stand where the session is: its roster, then its
    /// stage's screen at the next switch.
    pub(crate) fn adopt_session(&mut self, link: SessionLink, resume: Option<SessionResume>) {
        self.flow = Some(SessionScreens::new(link));
        if let Some(resume) = resume {
            if let Some(roster) = resume.roster {
                // The login's capacity with it, as a `Roster` update
                // sets it (`SlotCount`'s "8 of 8"); without it the rebuilt
                // char select fell back to the bare count.
                self.model.capacity = Some(roster.slot_capacity());
                let before = self.model.roster.chapter_masks();
                self.model.roster = roster;
                self.roster_masks(before);
            }
            // The select frame's card update on a fresh build: the server's
            // current character, by name; the one played before the world.
            if let Some(played) = resume.played.as_ref() {
                self.select_after_build = Some(reselect(&self.model.roster, played).into());
            }
            if let Some(prefs) = resume.account_prefs {
                self.import_account_prefs(&prefs.0);
            }
            self.flow_stage(resume.stage);
        }
    }

    /// The login's account prefs into the Options model, and
    /// preference 4 for `CurrTerritory` as the model now holds it (as Play
    /// reads it, `district_prefs`; 0 unset).
    fn import_account_prefs(&mut self, blob: &[u8]) {
        self.options.import_account(blob);
        self.model.district_territory = self.district_prefs().0;
        // `SlotOrder`, the order "None" sorts the
        // cards by; it came after the roster, see
        // [`Self::follow_flow`] for a character select already up.
        if let Some(order) = eden_client::prefs::slot_order(blob)
            && order != self.model.slot_order
        {
            self.model.slot_order = order;
        }
    }

    /// Edit Account's site link `request` answered: the screen leaves its
    /// "Connecting..." box; a link still wanted goes to the opener and is
    /// dropped here; a failure shows its error once. An answer nothing waits
    /// for (an abandoned request's) does nothing at all. Nothing is retried.
    pub(super) fn site_link_answered(
        &mut self,
        tree: &mut Tree,
        res: &mut Resources,
        request: u32,
        link: Result<
            eden_client::session::flow::AccountLinkUrl,
            eden_client::session::flow::PortalError,
        >,
    ) {
        let forms = self.forms.as_ref();
        match link {
            Ok(link) => {
                if self.ui.site_link_answer(tree, res, forms, request, None) {
                    super::url_launch::launch_account_link(self.urls.as_mut(), &link);
                }
            }
            Err(error) => {
                let code = super::login_error::site_link_net_error(&error);
                self.ui
                    .site_link_answer(tree, res, forms, request, Some(code));
            }
        }
    }

    /// Log In's credentials go to the flow, moved out of the login fields,
    /// which are zeroed; the second-factor dialog's code and
    /// "Remember this network" likewise.
    pub(super) fn submit(&mut self, tree: &mut Tree) {
        let Some(flow) = self.flow.as_mut() else {
            return;
        };
        if std::mem::take(&mut flow.submit_key) {
            if let Some(key) = self.ui.take_access_key(tree) {
                flow.ask(FlowCommand::CheckAccessKey(key));
            }
            return;
        }
        if let Some(send) = flow.edit_key.take() {
            if let Some(key) = self.ui.take_edit_account_key(tree) {
                flow.ask(match send {
                    None => FlowCommand::EditKeyCheck(key),
                    Some(force) => FlowCommand::EditKeyAdd { key, force },
                });
            }
            return;
        }
        // The forced rename's typed name, moved to the flow.
        if let Some((slot, paid)) = flow.submit_rename.take() {
            if let Some(name) = self.ui.rename_units(tree) {
                flow.ask(FlowCommand::Rename { slot, name, paid });
            }
            return;
        }
        if std::mem::take(&mut flow.submit_code) {
            if let Some((code, remember)) = self.ui.take_second_factor(tree) {
                flow.ask(FlowCommand::Code(code, remember));
            }
            return;
        }
        let Some(login) = self.ui.login().copied() else {
            return;
        };
        // The client signs in at startup, as Log In does and without `-autologin`,
        // when the account, password (`-password`) and character are all non-empty
        // (account and character from `-email` / `-character` or the remembered
        // prefs). Assumed: no character gate (Eden keeps no last-character pref).
        let auto = if flow.awaiting_code
            || flow.connecting_at.is_some()
            || login
                .account_units(tree)
                .is_none_or(|units| units.is_empty())
        {
            None
        } else {
            super::take_command_line_password()
        };
        if auto.is_none() && (!std::mem::take(&mut flow.submit_login) || flow.awaiting_code) {
            return;
        }
        // Log In checks the account as an e-mail address first; a bad one opens
        // the login's error box (text `0x4fc` with the account as param 7) and
        // sends nothing; the password stays typed.
        let account_ok = login
            .account_units(tree)
            .is_some_and(|units| eden_ui::game::screens::login::login_account_valid(&units));
        if !account_ok {
            self.login_error = Some(eden_ui::game::screens::login::account_invalid_text());
            return;
        }
        if let Some(password) = auto {
            let units = login.account_units(tree).unwrap_or_default();
            crate::python::signs_in(&String::from_utf16_lossy(&units));
            let account =
                eden_client::session::flow::LoginName::new(String::from_utf16_lossy(&units));
            flow.ask(FlowCommand::SignIn(account, password));
            flow.connecting_at = Some(std::time::Instant::now());
            return;
        }
        // Nothing while the saved credential's answer is awaited.
        if login.waits_for_stored_password(tree) {
            return;
        }
        // A saved password held: the sign-in carries the saved account and
        // password; the mask in the password edit is never taken or sent.
        if let Some(stored) = self.credentials.stored.as_ref() {
            let Some(password) = super::credentials::copy_password(&stored.password) else {
                return;
            };
            crate::python::signs_in(&stored.account);
            let account = eden_client::session::flow::LoginName::new(stored.account.clone());
            flow.ask(FlowCommand::SignIn(account, password));
            self.credentials.signing_in(None);
            flow.connecting_at = Some(std::time::Instant::now());
            return;
        }
        let typed_account = login
            .account_units(tree)
            .map(|units| String::from_utf16_lossy(&units));
        if let Some((account, password)) = login.take_credentials(tree) {
            crate::python::signs_in(typed_account.as_deref().unwrap_or_default());
            // With flag `0x5f`, a copy for the store, kept until the sign-in
            // ends (`credentials`).
            let save = {
                use eden_client::options::{PrefId, flag};
                self.options.pref(PrefId::Flag(flag::SAVE_PASSWORD)) != 0
            };
            let typed = typed_account
                .filter(|_| save)
                .zip(super::credentials::copy_password(&password));
            self.credentials.signing_in(typed);
            flow.ask(FlowCommand::SignIn(account, password));
            // The client's login disables the dialog and creates the box.
            flow.connecting_at = Some(std::time::Instant::now());
        }
    }

    /// The "connecting" box follows the sign-in: open (the `Login` dialog
    /// disabled) while it runs, shown once it has run
    /// [`SHOW_AFTER`](eden_ui::game::screens::net_cancel::SHOW_AFTER), closed
    /// (the dialog enabled) when it ends or is cancelled.
    pub(super) fn sync_connecting(&mut self, tree: &mut Tree, res: &mut Resources) {
        let at = self.flow.as_ref().and_then(|flow| flow.connecting_at);
        match at {
            Some(at) => {
                self.ui.open_connecting(tree, res);
                let due = std::time::Duration::from_secs_f32(
                    eden_ui::game::screens::net_cancel::SHOW_AFTER,
                );
                if at.elapsed() >= due {
                    self.ui.show_connecting(tree, res);
                }
            }
            None if self.ui.connecting().is_some() => self.ui.close_connecting(tree),
            None => {}
        }
    }

    /// The login's chapter masks (content bits,
    /// `eden_client::ChapterMasks`) as character select reads them with no
    /// `StoC 380`: `account_restricted` (both 0) and the creation model's masks
    /// until a 380 sets them. Only a new login's masks (not `before`, the last
    /// roster's) apply, so a create's or delete's copy keeps a 380's; a roster
    /// with no masks (offline) changes nothing.
    pub(super) fn roster_masks(&mut self, before: Option<eden_client::ChapterMasks>) {
        if let Some(masks) = self.model.roster.chapter_masks()
            && before != Some(masks)
        {
            self.model.restrictions.account_restricted = self.model.roster.account_restricted();
            // `CharRename` while paid renames
            // are left.
            self.model.restrictions.rename_available = self.model.roster.rename_available();
            // Six bits at most (the chapter masks).
            self.model.creation.chapter_mask_pvm = u8::try_from(masks.pvm).unwrap_or(u8::MAX);
            self.model.creation.chapter_mask_pvp = u8::try_from(masks.pvp).unwrap_or(u8::MAX);
        }
    }

    /// [`Self::follow_flow`]'s roster: the capacity, then the create's or
    /// delete's answer, or the screen rebuilt on it.
    fn follow_roster(&mut self, tree: &mut Tree, roster: Arc<PregameCharacters>) {
        // The login's capacity (the character list's padding and
        // the `SlotCount` total).
        self.model.capacity = Some(roster.slot_capacity());
        let held = self.selected.map(|index| PlayedCard {
            roster: Arc::clone(&self.model.roster),
            index,
        });
        let before = self.model.roster.chapter_masks();
        self.model.roster = roster;
        self.roster_masks(before);
        let deleted = self.flow.as_mut().and_then(|flow| flow.deleted.take());
        let created = self.flow.as_mut().and_then(|flow| flow.created.take());
        if let Some(index) = created {
            // The create's answer: character select, the new card
            // selected (`apply_create`).
            self.select_after_build = Some(Selection::Card(index));
            self.next = Some(Screen::CharSelect);
        } else if let Some(index) = deleted
            && let Some(screen) = self.ui.char_select_mut()
        {
            screen.character_deleted(tree, &self.model, index);
            self.follow_screen();
        } else if self.ui.screen() == Screen::CharSelect {
            // A roster for a screen already up: rebuilt on it,
            // re-selecting the name it held (the card update).
            if let Some(held) = held.as_ref() {
                self.select_after_build = Some(reselect(&self.model.roster, held).into());
            }
            self.next = Some(Screen::CharSelect);
        }
    }

    /// The session flow's updates, in order: the screen, the roster, a
    /// delete's outcome, the join. Kinds and numbers are logged, never a
    /// name.
    #[allow(clippy::too_many_lines, reason = "one arm per flow update")]
    pub(super) fn follow_flow(&mut self, tree: &mut Tree, res: &mut Resources) {
        // An account pref the Options window changed;
        // no answer is awaited.
        if let Some(flow) = self.flow.as_ref()
            && let Some(change) = self.options.take_prefs_save()
        {
            flow.link.send(FlowCommand::SavePrefs(change));
        }
        if let Some(flow) = self.flow.as_ref()
            && let Some(language) = self.options.take_language_told()
        {
            flow.link.send(FlowCommand::Language(language));
        }
        let Some(updates) = self.flow.as_ref().map(|flow| flow.link.drain()) else {
            return;
        };
        if let Some(flow) = self.flow.as_mut()
            && !updates.is_empty()
        {
            flow.answer_due = false;
        }
        for update in updates {
            match update {
                SessionUpdate::Roster(roster) => self.follow_roster(tree, roster),
                // The chooser's rows, for the stage that follows.
                // The key check's answer: Edit Account's when it waits.
                SessionUpdate::Flow(FlowUpdate::AccessKey(outcome)) => {
                    let refused = match outcome {
                        eden_client::session::access_key::AccessKeyOutcome::Known(_) => None,
                        eden_client::session::access_key::AccessKeyOutcome::Refused { error } => {
                            Some(error)
                        }
                    };
                    if self.ui.edit_account_awaits_key() {
                        let forms = self.forms.as_ref();
                        self.ui.edit_key_checked(tree, res, forms, refused);
                    } else {
                        self.ui.access_key_answer(tree, res, refused);
                    }
                }
                // Edit Account's add answered (or lost with the link).
                SessionUpdate::Flow(FlowUpdate::KeyAdded(outcome)) => {
                    let forms = self.forms.as_ref();
                    self.ui.edit_key_added(tree, res, forms, outcome);
                }
                // A key send the flow refused: nothing went out.
                SessionUpdate::Flow(FlowUpdate::KeyNotSent { add }) => {
                    let forms = self.forms.as_ref();
                    self.ui.edit_key_not_sent(tree, res, forms, add);
                }
                // Edit Account's site link: opened in the browser and
                // dropped, never kept; a failure is the screen's error box.
                SessionUpdate::Flow(FlowUpdate::AccountSiteLink { request, link }) => {
                    self.site_link_answered(tree, res, request, link);
                }
                SessionUpdate::Flow(FlowUpdate::GameAccounts(rows)) => {
                    if let Some(flow) = self.flow.as_mut() {
                        flow.game_accounts = rows;
                    }
                }
                SessionUpdate::Flow(FlowUpdate::Stage(stage)) => self.flow_stage(stage),
                SessionUpdate::Flow(FlowUpdate::Deleted(DeleteOutcome::Deleted { index })) => {
                    let slots = self.model.roster.characters().len();
                    // The select frame's character delete leaves the slot as an
                    // empty card, so Create
                    // shows on it. The capacity is the login's
                    // (`slot_capacity`); without one (no roster yet), the
                    // assumed stand-in: the count before the delete.
                    if self.model.capacity.is_none() {
                        self.model.capacity = u32::try_from(slots).ok();
                    }
                    self.model.slot_order = slot_order_after_delete(
                        &self.model.roster,
                        &self.model.slot_order,
                        slots,
                        index,
                    );
                    if let Some(flow) = self.flow.as_mut() {
                        flow.deleted = Some(index);
                    }
                }
                SessionUpdate::Flow(FlowUpdate::Deleted(DeleteOutcome::Refused { error })) => {
                    report(&format_args!(
                        "the server refused the delete (network error code {error})"
                    ));
                    // A delete result other than 0 and 1 (cancelled) opens the
                    // net-error box over character select, as a refused Play's
                    // box.
                    if error > 1 {
                        self.login_error =
                            Some(eden_ui::game::screens::login::net_error_text(error));
                    }
                }
                SessionUpdate::Flow(FlowUpdate::GameJoin(join)) => {
                    let spec = loading::spec_for(join, &self.model.missions);
                    let forms = self.forms.as_ref();
                    self.loading
                        .begin(tree, res, forms, &spec, LoadingProgress::CONNECTING);
                }
                SessionUpdate::LoadProgress(fraction) => self.loading.progress(fraction),
                // `StoC 380` into the creation
                // model; the type picker is built again on it (its cards
                // read the masks at build). Assumed: a creation page already
                // open takes them at its next build.
                SessionUpdate::ChapterMasks { pvm, pvp } => {
                    self.model.creation.chapter_mask_pvm = pvm;
                    self.model.creation.chapter_mask_pvp = pvp;
                    if self.ui.screen() == Screen::CreateType {
                        self.next = Some(Screen::CreateType);
                    }
                }
                // `AtoC 38`'s bit 0, the `Purchase` button: a character select
                // already up shows it, the rest of the screen untouched.
                SessionUpdate::Flow(FlowUpdate::StorePromotion(on)) => {
                    if self.model.restrictions.store_promotion != on {
                        self.model.restrictions.store_promotion = on;
                        if let Some(screen) = self.ui.char_select_mut() {
                            screen.set_store_promotion(tree, on);
                        }
                    }
                }
                // The login's account prefs (read only): the Options model.
                SessionUpdate::Flow(FlowUpdate::AccountPrefs(prefs)) => {
                    self.import_account_prefs(&prefs.0);
                    // A character select already up: the cards change places.
                    if let Some(screen) = self.ui.char_select_mut() {
                        screen.set_slot_order(tree, &self.model.slot_order);
                    }
                }
                // A create refused (`StoC 395`'s code, or the flow's own
                // `CREATE_NOT_BUILT`): the screen re-enables with the error
                // dialog (the character-create error box), nothing is
                // pending any more.
                SessionUpdate::Flow(FlowUpdate::CreateRefused { code }) => {
                    tracing::info!(code, "pregame ui: the create was refused");
                    if let Some(flow) = self.flow.as_mut() {
                        flow.created = None;
                    }
                    if let Some(screen) = self.ui.char_create_mut() {
                        screen.create_rejected(tree, code);
                    }
                }
                // The server's current character, a slot of the roster just
                // taken (`push_roster` sends it right after).
                SessionUpdate::Flow(FlowUpdate::CurrentCharacter(slot)) => {
                    if let Some(flow) = self.flow.as_mut() {
                        flow.current = Some(slot.into());
                    }
                }
                // Rename: done closes the dialog (the renamed roster follows);
                // refused keeps it and opens the error box.
                SessionUpdate::Flow(FlowUpdate::EmailResendRefused { error }) => {
                    self.login_error = Some(eden_ui::game::screens::login::net_error_text(error));
                }
                SessionUpdate::Flow(FlowUpdate::Renamed(outcome)) => match outcome {
                    eden_client::session::RenameOutcome::Renamed { .. } => {
                        self.rename_dialog = Some(None);
                    }
                    eden_client::session::RenameOutcome::Refused { error } => {
                        self.rename_refused = true;
                        self.login_error =
                            Some(eden_ui::game::screens::login::net_error_text(error));
                    }
                },
                // The login's kept record: the
                // prompt over character select.
                SessionUpdate::Flow(FlowUpdate::ReconnectOffer) => {
                    self.reconnect_offer = Some(true);
                    self.reconnect_timed = None;
                }
                // The in-world loss's timed one.
                SessionUpdate::Flow(FlowUpdate::ReconnectOfferTimed) => {
                    self.reconnect_offer = Some(true);
                    self.reconnect_timed = Some(std::time::Instant::now());
                }
                // A game link lost in an outpost: the client's switch to
                // character select with its net-error box.
                SessionUpdate::Flow(FlowUpdate::GameLinkLost) => {
                    self.login_error = Some(eden_ui::game::screens::login::net_error_text(
                        super::login_error::AUTH_LOST,
                    ));
                }
                SessionUpdate::Flow(FlowUpdate::PlayRefused { error, refused }) => {
                    use eden_client::session::flow::PlayRefusal;
                    use eden_ui::game::screens::login::{instance_error_text, net_error_text};
                    tracing::info!(
                        error,
                        ?refused,
                        "pregame ui: the play or creation was refused"
                    );
                    crate::bug_report::refused::note(error, refused);
                    self.reroll_refused();
                    self.loading.abandon();
                    self.login_error = Some(match refused {
                        PlayRefusal::Select => net_error_text(error),
                        PlayRefusal::Instance(ask) => instance_error_text(error, ask.district),
                    });
                }
                // A Play refused before anything was sent (logged by the
                // worker): back to character select, the card kept, no box.
                SessionUpdate::Flow(FlowUpdate::PlayNotSent) => {
                    tracing::info!("pregame ui: the play was not sent");
                    self.reroll_refused();
                    self.loading.abandon();
                    self.play_loading = None;
                    if self.ui.screen() == Screen::Play || self.next == Some(Screen::Play) {
                        if self.select_after_build.is_none()
                            && let Some(slot) = self.selected
                        {
                            self.select_after_build = Some(Selection::Card(slot));
                        }
                        self.next = Some(Screen::CharSelect);
                    }
                }
                // World messages have no consumer in the pregame screens.
                SessionUpdate::Flow(_) => {}
            }
        }
    }

    /// GWToolbox `LoginModule.cpp` 45–58: the `-character` launch name,
    /// taken on the first character select (later visits ignore it, so a
    /// reroll is not undone), selects the card with that name
    /// (`SelectCharacterToPlay(name, false)`: select, not play). A name no
    /// card has selects nothing new: the client's own selection stays. With
    /// the Login module off the name is dropped unused.
    fn launch_selection(&mut self) -> Option<Selection> {
        let name = self.flow.as_ref()?.link.launch.borrow_mut().take()?;
        let module = eden_client::options::EdenPref::LoginModule;
        if self
            .options
            .pref(eden_client::options::PrefId::Eden(module))
            == 0
        {
            return None;
        }
        self.model
            .roster
            .characters()
            .iter()
            .position(|card| same_name(&card.name, &name))
            .map(Selection::Card)
    }

    /// GWToolbox `RerollWindow.cpp` `NavigateToCharname`
    /// (698–710): a reroll not yet played selects its character by name
    /// (`SelectCharacterToPlay(name, true)`), over the played one. A name no
    /// card has ends the reroll (`RerollFailed`);
    /// with `return_on_fail` the reroll back to the first character
    /// selects that one instead.
    fn reroll_selection(&mut self) -> Option<Selection> {
        let slot = Rc::clone(&self.flow.as_ref()?.link.reroll);
        let mut pending = slot.borrow_mut();
        let request = pending.as_ref().filter(|r| !r.played)?;
        if let Some(found) = reselect(&self.model.roster, &request.to) {
            return Some(Selection::Card(found));
        }
        let back = request.reverted(eden_client::qol::reroll::Failure::NoCharacter);
        tracing::info!(
            back = back.is_some(),
            "reroll: no card has the name; stopped"
        );
        let found = back
            .as_ref()
            .and_then(|b| reselect(&self.model.roster, &b.to));
        *pending = back.filter(|_| found.is_some());
        found.map(Selection::Card)
    }

    /// A refused Play (`RerollFailed("Failed to
    /// select character to play")`): with `return_on_fail` the reroll back
    /// to the first character, selected on a fresh character select; else
    /// the reroll ends.
    fn reroll_refused(&mut self) {
        let Some(slot) = self.flow.as_ref().map(|f| Rc::clone(&f.link.reroll)) else {
            return;
        };
        let back = slot
            .borrow()
            .as_ref()
            .and_then(|r| r.reverted(eden_client::qol::reroll::Failure::NotPlayed));
        let card = back
            .as_ref()
            .and_then(|b| reselect(&self.model.roster, &b.to));
        tracing::info!(back = card.is_some(), "reroll: the play was refused");
        let Some(card) = card else {
            slot.borrow_mut().take();
            return;
        };
        *slot.borrow_mut() = back;
        self.select_after_build = Some(Selection::Card(card));
        self.next = Some(Screen::CharSelect);
    }

    /// The reroll's Play at once, once character select stands
    /// on its card (`SelectCharacterToPlay(name, true)` plays). `true` when
    /// it played.
    pub(super) fn reroll_play(&mut self) -> bool {
        let Some(slot) = self.flow.as_ref().map(|f| Rc::clone(&f.link.reroll)) else {
            return false;
        };
        let card = {
            let pending = slot.borrow();
            let Some(request) = pending.as_ref().filter(|r| !r.played) else {
                return false;
            };
            reselect(&self.model.roster, &request.to)
        };
        let Some(card) = card.filter(|&c| {
            self.ui
                .char_select()
                .is_some_and(|s| s.selected() == Some(c))
        }) else {
            return false;
        };
        if let Some(request) = slot.borrow_mut().as_mut() {
            request.played = true;
        }
        tracing::info!(slot = card, "reroll: the character is played");
        self.decide(super::PregameEvent::PlayClicked { slot: card });
        true
    }

    /// A refused Play or a sign-out ends a reroll in flight.
    fn reroll_end(&self) {
        if let Some(flow) = self.flow.as_ref()
            && flow.link.reroll.borrow_mut().take().is_some()
        {
            tracing::info!("reroll: stopped");
        }
    }

    #[allow(clippy::too_many_lines, reason = "one arm per flow stage")]
    pub(super) fn flow_stage(&mut self, stage: FlowStage) {
        // Any other stage closes the second-factor dialog.
        if !matches!(stage, FlowStage::SecondFactor { .. })
            && self.flow.as_ref().is_some_and(|f| f.awaiting_code)
        {
            self.second_factor = Some(None);
        }
        // The EULA stage opens its dialog; any other
        // closes it.
        if let FlowStage::Eula(row) = stage {
            self.eula = Some(Some(row));
        } else if self.ui.eula().is_some() {
            self.eula = Some(None);
        }
        // Likewise the validation dialog.
        if stage == FlowStage::EmailValidation {
            self.validation = Some(true);
        } else if self.ui.validation().is_some() {
            self.validation = Some(false);
        }
        // Any other stage closes the account chooser.
        if !matches!(stage, FlowStage::ChooseAccount { .. })
            && (self.ui.choose_account().is_some()
                || matches!(self.choose_account, Some(super::Chooser::Open(_))))
        {
            self.choose_account = Some(super::Chooser::Close);
        }
        let left_world = self.flow.as_mut().is_some_and(|flow| {
            // Any stage but `Connecting` ends the sign-in's box.
            if !matches!(stage, FlowStage::Connecting) {
                flow.connecting_at = None;
            }
            flow.stage = Some(stage);
            flow.awaiting_code = matches!(stage, FlowStage::SecondFactor { .. });
            matches!(stage, FlowStage::Login { .. } | FlowStage::CharSelect)
                && flow.in_world.take().is_some()
        });
        match stage {
            FlowStage::Login { failure } => {
                // A login that failed remembers nothing, and keeps or
                // forgets no saved password.
                self.login_account = None;
                self.credentials.sign_in_failed();
                self.reroll_end();
                if let Some(failure) = failure {
                    report(&format_args!(
                        "back to the login screen: {failure}{}",
                        failure.code().map_or_default(|c| format!(" ({c})"))
                    ));
                    // The client's error box over the login screen
                    // (`login_error`), opened once the screen is up; none
                    // for error 1.
                    self.login_error = super::login_error::boxed_text(&failure);
                }
                if self.ui.screen() != Screen::Login {
                    self.next = Some(Screen::Login);
                }
                self.loading.abandon();
            }
            // The client's `SecondaryAuth` dialog over the
            // login screen (`eden_ui::game::screens::second_factor`). A
            // rejected code is a `Login` failure: the
            // dialog closes and the login's error box opens, as the client's.
            FlowStage::SecondFactor { method } => {
                report(&format_args!(
                    "the portal asks for a {method} code: the authentication dialog is open"
                ));
                self.second_factor =
                    Some(Some(eden_client::second_factor::auth_type_value(method)));
            }
            // The client's `ChooseAccount` dialog over the login
            // screen (`eden_ui::game::screens::choose_account`), one row per
            // game account. Retail shows error `0xf5` here instead; Eden's
            // portal offers the choice.
            FlowStage::ChooseAccount { count } => {
                report(&format_args!(
                    "{count} game accounts: the account chooser is open"
                ));
                let rows = self
                    .flow
                    .as_mut()
                    .map_or_default(|flow| std::mem::take(&mut flow.game_accounts));
                self.choose_account = Some(super::Chooser::Open(rows));
            }
            FlowStage::Connecting => report(&format_args!("signed in; the account link connects")),
            FlowStage::CharSelect => {
                // The account link's login succeeded. The completed sign-in keeps
                // the typed password with flag `0x5f`, and forgets Eden's entry
                // without it.
                let save = {
                    use eden_client::options::{PrefId, flag};
                    self.options.pref(PrefId::Flag(flag::SAVE_PASSWORD)) != 0
                };
                self.credentials.signed_in(save);
                self.login_succeeded();
                if !matches!(self.ui.screen(), Screen::CharSelect) {
                    // Back from the Play screen (a refused Play, a map that
                    // would not load): the played card stays selected, as
                    // the client's select screen never left it.
                    if self.ui.screen() == Screen::Play
                        && self.select_after_build.is_none()
                        && let Some(slot) = self.selected
                    {
                        self.select_after_build = Some(Selection::Card(slot));
                    }
                    self.next = Some(Screen::CharSelect);
                    // A reroll's character first.
                    if let Some(selection) = self.reroll_selection() {
                        self.select_after_build = Some(selection);
                    }
                    // A fresh build: the card update selects the server's
                    // current character (none when no card is it), unless
                    // the screens already hold a selection to restore.
                    if self.select_after_build.is_none() {
                        self.select_after_build = self
                            .launch_selection()
                            .or_else(|| self.flow.as_ref().and_then(|f| f.current));
                    }
                }
                // A world that never showed (its map would not load): the
                // loading screen goes with it.
                if left_world {
                    self.loading.abandon();
                }
            }
            // The creation instance's `394`: the create screen opens on the
            // type picker's choice (`model.creation.pvp`).
            FlowStage::Creating => {
                if self.ui.screen() == Screen::CreateType {
                    self.next = Some(Screen::CharCreate);
                }
            }
            // `392`: the new character is played at once, as Play does from
            // select.
            FlowStage::Joining => {
                if self.ui.screen() == Screen::CharCreate {
                    self.next = Some(Screen::Play);
                }
            }
            // The map loads on the shell's worker under the loading screen;
            // the shell takes the window when it has (`crate::shell`).
            FlowStage::InWorld(entry) => {
                if let Some(flow) = self.flow.as_mut()
                    && flow.in_world.replace(entry).is_none()
                {
                    self.loading.map_load();
                }
            }
            _ => {}
        }
    }
}
