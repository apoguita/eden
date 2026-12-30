//! GWToolbox's Travel window (`eden_ui::game::travel_window`)
//! on the world UI: opened and closed by its Options switch
//! (`EdenPref::TravelWindow`, hidden by default), its search answered from
//! the outposts' names, and a click checked by `eden_client::qol::travel`
//! and sent as the client's own `CtoS 177 TravelMission` (flag 1, as the
//! world map's travel), only on the player's click.
//!
//! The maps hand over where the player is and the unlocked bits each frame
//! (`eden_maps::maps_hud::MapsHud::travel_here` / `travel_unlocked`), from the
//! map view (`crate::map_view`).
//!
//! The window's destinations are the Options list (read
//! live; a destination's own district wins), and `/tp`
//! ([`WorldUi::qol_tp_command`]) travels by the Options aliases, a map id or
//! a district, the window shown or not — only on the player's typed line.
//!
//! Source: GWToolbox++ `Windows/TravelWindow.cpp` (`origin/dev`
//! `090f4ef59`).

use eden_client::chat::CommType;
use eden_client::eden_text::{EdenText, resolve};
use eden_client::game_order::GameOrder;
use eden_client::inventory::ItemOrder;
use eden_client::options::{EdenPref, PrefId};
use eden_client::qol::lines::literal_body;
use eden_client::qol::lists::ListId;
use eden_client::qol::travel::{self, DISTRICTS, Destination, District, Here};
use eden_client::ui_art::RunContent;
use eden_client::ui_missions::MissionNames;
use std::collections::HashMap;

use eden_client::maps::world_map::nearest::{Adjacency, Outposts};
use eden_client::maps::world_map::tables::MapTables;
use eden_client::ui_strings::{Language, StringKey, StringService, UiText};
use eden_ui::game::strings::{StringState, TextSlot};
use eden_ui::game::text::LabelText;
use eden_ui::game::travel_window::{RESULT_ROWS, TravelAction, TravelWindow};
use eden_ui::game::{Notify, Resources, Tree};

use super::super::WorldUi;
use super::qol::arg_line;
use eden_feeds::chat_feed::ChatHost;

/// Whether a map is unlocked for travel.
type Unlocked<'f> = &'f dyn Fn(u32) -> bool;

/// The world map's travel flag (`CtoS 177`'s last field).
const TRAVEL_FLAG: u8 = 1;

/// The Travel window, the outposts' names and the clicks waiting for the
/// frame's context.
#[derive(Debug, Default)]
pub(crate) struct TravelHost {
    window: Option<TravelWindow>,
    /// Every valid outpost and its name key, in map order (built once).
    outposts: Option<Vec<(u32, StringKey)>>,
    /// The exe's mission names (read once).
    missions: Option<MissionNames>,
    /// The search last answered, and whether every name had landed then.
    searched: Option<(Vec<u16>, bool)>,
    /// Destinations clicked since the last frame, each with its user
    /// destination's index when it was one of those buttons.
    clicks: Vec<(u32, Option<usize>)>,
    /// The user destinations the window was opened with.
    destinations: Vec<Destination>,
    /// `/tp` orders since the last frame (map, district,
    /// number), sent whether the window is shown or not.
    orders: Vec<(u32, District, u32)>,
    /// The window's district and number at the last frame.
    district: Option<(District, u32)>,
    /// `/tp <name>` orders waiting for the names.
    searches: Vec<Search>,
    /// The chat's suggestions asked for `/tp`'s names, and those last found
    /// (`None`: never yet).
    wanted: bool,
    offered: Option<Vec<eden_client::qol::command_list::Value>>,
    /// `/tp outpost` / `nick` / `quest` orders
    /// (`TravelNearest`): a map, or `None` for the player's spot.
    nearest: Vec<Option<u32>>,
    /// The searchable areas and their names.
    areas: SearchLists,
    /// `/tp gh` and `/tp stop` for the maps
    /// ([`WorldUi::take_tp_maps`]).
    maps: TpMaps,
    /// `/tp zv` / `zm` / `zb` waiting for the frame's unlocks
    /// (the giver depends on the Great Temple of Balthazar's).
    dailies: Vec<eden_client::daily_quests::Kind>,
    /// The Zaishen buttons the window was opened with.
    zaishen: bool,
    /// Zaishen buttons pressed since the last frame (their
    /// `/tp` words, `TravelAction::Zaishen`).
    zaishen_words: Vec<&'static str>,
}

/// A `/tp <name>` order (`travel::TpOrder::Search`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Search {
    query: String,
    /// The typed words, for the chat line when nothing matches.
    typed: String,
    district: District,
    number: u32,
    pick: Option<char>,
}

/// What `/tp` asks of the maps since the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TpMaps {
    /// `/tp gh`.
    pub guild_hall: bool,
    /// `/tp stop`: the district-full retry ends.
    pub stop: bool,
}

/// `BuildSearchableAreas`' two lists (`[0]` before the
/// Searing, `[1]` after) as `(map, name key, outpost)`, and each once every
/// name in it has landed (`CheckSearchableAreasDecoded`). Built at the
/// first name search (GWToolbox builds them at start-up).
/// The names are English (GWToolbox's `search_in_english`, on by
/// default: `SearchableArea` decodes `name_id` with
/// `language(English)`, `TravelWindow.cpp` 60–72), asked of the string
/// service in English ([`StringService::request_in`]); the client's language
/// when the text file-id table has no English row (said once) or it is the current one.
/// GWToolbox's switch is `EdenPref::TravelSearchEnglish` (on);
/// off, the client's language is searched.
#[derive(Debug, Default)]
struct SearchLists {
    keys: Option<[Vec<(u32, StringKey, bool)>; 2]>,
    ready: [Option<Vec<travel::SearchArea>>; 2],
    /// The same maps' names as the client shows them, for the suggestions.
    shown: [Vec<(u32, String)>; 2],
    english: English,
    /// Whether `ready` holds English names (the switch turned
    /// drops them).
    ready_english: Option<bool>,
}

/// The search lists' English names.
#[derive(Debug, Default)]
struct English {
    /// The epoch the names were asked under (`None`: not asked); a new
    /// epoch drops the requests, so they are asked again.
    asked: Option<u32>,
    /// The install has no English row: the client's language is searched.
    unavailable: bool,
    /// The names landed so far (a failed one as empty).
    names: HashMap<StringKey, Vec<char>>,
}

impl English {
    /// One frame: the names asked (again, at a new epoch) and the landed
    /// ones taken. `false` when English is not searched (no row, or it is
    /// the current language).
    fn feed(
        &mut self,
        keys: &[Vec<(u32, StringKey, bool)>; 2],
        service: &mut StringService,
    ) -> bool {
        if self.unavailable || service.language() == Language::ENGLISH {
            return false;
        }
        if self.asked != Some(service.epoch()) {
            self.asked = Some(service.epoch());
            self.names.clear();
            for &(_, key, _) in keys.iter().flatten() {
                if !service.request_in(key, Language::ENGLISH) {
                    self.unavailable = true;
                    tracing::info!(
                        "/tp: the install has no English text row; names are searched in the \
                         client's language"
                    );
                    return false;
                }
            }
        }
        // Only the lists' own keys (`/pref`'s labels share the service).
        let ours = |language: Language, key: StringKey| {
            language == Language::ENGLISH && keys.iter().flatten().any(|&(_, k, _)| k == key)
        };
        for (_, landed) in service.poll_in(ours) {
            let text = landed.result.map_or_default(|t| chars_of(&t));
            self.names.insert(landed.key, text);
        }
        true
    }
}

impl SearchLists {
    /// The two key lists over `outposts` and `missions`.
    fn build(outposts: &Outposts<'_>, missions: &MissionNames) -> [Vec<(u32, StringKey, bool)>; 2] {
        let count = u32::try_from(outposts.tables.zones.len()).unwrap_or(0);
        let list = |pre: bool| {
            (1..count)
                .filter_map(|m| {
                    let id = u16::try_from(m).ok()?;
                    let name = missions.name_id(id).filter(|&n| n != 0)?;
                    let region = missions.region(id).unwrap_or(0);
                    let neighbours = !outposts.adjacency.neighbours(m).is_empty();
                    travel::searchable(outposts, m, region, neighbours, pre)
                        .then(|| (m, StringKey::Id(name), outposts.is_valid(m)))
                })
                .collect()
        };
        [list(true), list(false)]
    }

    /// The list for `pre`, once its names have all landed (asked again
    /// each frame until then): English ones when `english`.
    #[allow(
        clippy::type_complexity,
        reason = "the two borrowed tables, side by side"
    )]
    fn names(
        &mut self,
        res: &mut Resources,
        pre: bool,
        english: bool,
    ) -> Option<(&[travel::SearchArea], &[(u32, String)])> {
        let i = usize::from(!pre);
        if self.ready.get(i)?.is_none() {
            let keys = self.keys.as_ref()?.get(i)?;
            let mut areas = Vec::with_capacity(keys.len());
            let mut shown = Vec::with_capacity(keys.len());
            let mut complete = true;
            for &(map, key, outpost) in keys {
                let text = if english {
                    self.english.names.get(&key).cloned()
                } else {
                    // A name that failed for good searches as empty, as the
                    // English path's does: it must not hold the list back.
                    match res.strings().get(key) {
                        StringState::Ready(text) => Some(chars_of(&text)),
                        StringState::Failed(_) => Some(Vec::new()),
                        StringState::Pending => None,
                    }
                };
                match text {
                    Some(t) => {
                        let name: String = t.into_iter().collect();
                        areas.push(travel::SearchArea {
                            map,
                            name: travel::sanitise_for_search(&name),
                            outpost,
                        });
                        shown.push((map, name));
                    }
                    None => complete = false,
                }
            }
            if !complete {
                return None;
            }
            *self.ready.get_mut(i)? = Some(travel::dedupe(areas));
            *self.shown.get_mut(i)? = shown;
        }
        Some((self.ready.get(i)?.as_deref()?, self.shown.get(i)?))
    }
}

impl TravelHost {
    /// A `/tp` order, sent at the next frame.
    pub(crate) fn queue(&mut self, map: u32, district: District, number: u32) {
        self.orders.push((map, district, number));
    }

    /// The district and number the window's list held at the last frame
    /// (`Current`, 0 without the window), as `TravelFavorite` reads them.
    pub(crate) const fn window_district(&self) -> (District, u32) {
        match self.district {
            Some(d) => d,
            None => (District::Current, 0),
        }
    }

    /// A notify on the window: a click is kept for the frame; `true` when
    /// the window took it.
    pub(crate) fn on_notify(&mut self, tree: &mut Tree, notify: Notify) -> bool {
        let Some(window) = self.window.as_ref() else {
            return false;
        };
        // Which user destination, by its button.
        let dest = match notify {
            Notify::Activated(id) => window.destinations().iter().position(|&(b, _)| b == id),
            _ => None,
        };
        match window.on_notify(tree, notify) {
            Some(TravelAction::Travel(mission)) => {
                self.clicks.push((mission, dest));
                true
            }
            Some(TravelAction::District) => true,
            Some(TravelAction::Zaishen(k)) => {
                self.zaishen_words
                    .extend(eden_ui::game::travel_window::ZAISHEN_WORDS.get(k).copied());
                true
            }
            None => false,
        }
    }
}

/// A landed string's characters; `None` while it is pending.
pub(super) fn text_of(res: &mut Resources, key: StringKey) -> Option<Vec<char>> {
    match res.strings().get(key) {
        StringState::Ready(text) => Some(chars_of(&text)),
        _ => None,
    }
}

/// A resolved string's text runs' characters.
fn chars_of(text: &UiText) -> Vec<char> {
    text.rich()
        .runs
        .iter()
        .filter_map(|r| match &r.content {
            RunContent::Text(t) => Some(t.as_slice()),
            RunContent::Slot(_) => None,
        })
        .flatten()
        .copied()
        .collect()
}

impl super::HudHost {
    /// OURS: to the own guild hall, for a Python script; `false` from a world
    /// without the way.
    pub(in crate::world_ui) fn travel_to_hall(&mut self) -> bool {
        let can = self.guild.can_travel_hall();
        self.travel.maps.guild_hall |= can;
        can
    }
}

impl WorldUi {
    /// `CmdTP` — an alias, a map id or a district
    /// (`travel::tp`), or a user destination (`/tp fav<n>`,
    /// `TravelFavorite`); queued here, and the client's `CtoS 177` goes at
    /// the next frame (only on this typed line).
    pub(in crate::world_ui) fn qol_tp_command(&mut self, args: &[String]) {
        let now =
            eden_client::daily_quests::unix_of_filetime(eden_client::player_stats::filetime_now());
        self.qol_tp_command_at(args, now);
    }

    /// The outposts, aliases and favourites `/tp` takes, for the chat's
    /// suggestions, and whether they are still on their way. The next
    /// [`Self::travel_frame`] looks them up again.
    pub(in crate::world_ui) fn suggested_outposts(
        &mut self,
    ) -> (Vec<eden_client::qol::command_list::Value>, bool) {
        let host = &mut self.hud.travel;
        host.wanted = true;
        (
            host.offered.clone().unwrap_or_default(),
            host.offered.is_none(),
        )
    }

    /// `/tp stop` and `/tp gh` since the last call, for
    /// the maps (`MapsHud::stop_travel_retry`, `MapsHud::tp_guild_hall`).
    pub fn take_tp_maps(&mut self) -> TpMaps {
        std::mem::take(&mut self.hud.travel.maps)
    }

    /// [`Self::qol_tp_command`] at `now` (Unix seconds, Nicholas's week).
    fn qol_tp_command_at(&mut self, args: &[String], now: i64) {
        use travel::{Near, TpOrder};
        let lists = self.options.lists();
        let aliases = travel::aliases(lists.get(ListId::TravelAliases));
        let destinations = travel::destinations(lists.get(ListId::TravelDestinations));
        let current = self.alcohol.mission().unwrap_or(0);
        match travel::tp(args, current, &aliases) {
            TpOrder::Travel {
                map,
                district,
                number,
            } => self.hud.travel.queue(map, district, number),
            TpOrder::Favourite(i) => {
                let Some(d) = destinations.get(i) else {
                    tracing::info!(index = i, "/tp fav: no such destination");
                    self.travel_error(EdenText::TravelNoFavourite, "");
                    return;
                };
                let (window, number) = self.hud.travel.window_district();
                let (district, number) = d.effective(window, number);
                self.hud.travel.queue(d.map, district, number);
            }
            TpOrder::Search {
                query,
                typed,
                district,
                number,
                pick,
            } => self.hud.travel.searches.push(Search {
                query,
                typed,
                district,
                number,
                pick,
            }),
            // Not from pre-Searing (the guild-hall travel test).
            TpOrder::GuildHall => {
                if self.hud.guild.can_travel_hall() {
                    self.hud.travel.maps.guild_hall = true;
                } else {
                    tracing::info!("/tp gh: no guild hall travel from this world");
                }
            }
            // `/tp stop` (413–416): the retry ends.
            TpOrder::Stop => self.hud.travel.maps.stop = true,
            TpOrder::Nearest(Near::Player) => self.hud.travel.nearest.push(None),
            TpOrder::Nearest(Near::Nicholas) => {
                let map = eden_client::daily_quests::Kind::Nicholas.quest(now).map;
                self.hud.travel.nearest.push(Some(map));
            }
            // `quest && quest->map_to != None` (451–457).
            TpOrder::Nearest(Near::Quest) => {
                if let Some(map) = self.hud.quests.active_map_to() {
                    self.hud.travel.nearest.push(Some(map));
                } else {
                    tracing::info!("/tp quest: no active quest map");
                }
            }
            // `/zv travel` and its kin (`TpOrder::Daily`).
            // With today's quest in the log, `TravelNearest(map_to)`,
            // Embark Beach swapped for the Great Temple (`Update` 1826–1829);
            // else the giver.
            TpOrder::Daily(kind) => match self.hud.quests.daily_map_to(kind, kind.quest(now)) {
                Some(map_to) => {
                    if let Some(map) = eden_client::daily_quests::log_travel_map(map_to) {
                        self.hud.travel.nearest.push(Some(map));
                    } else {
                        tracing::info!(?kind, "/tp: the quest in the log has no map");
                    }
                }
                None => self.hud.travel.dailies.push(kind),
            },
            TpOrder::Refused(text) => {
                tracing::info!("/tp: nothing sent");
                self.travel_error(text, "");
            }
        }
    }

    /// One frame of the Travel window: open or closed by its switch (its
    /// close box turns the switch off), the search answered, and the clicks
    /// since the last frame checked and turned into `CtoS 177` orders.
    /// `here` and `unlocked` are the maps'.
    pub fn travel_frame(
        &mut self,
        tree: &mut Tree,
        res: &mut Resources,
        service: &mut StringService,
        (here, player): (Option<Here>, Option<[f32; 2]>),
        unlocked: &dyn Fn(u32) -> bool,
    ) -> Vec<ItemOrder> {
        let tables = eden_maps::maps_hud::map_tables();
        self.travel_frame_in(tree, res, service, (here, unlocked, player), tables)
    }

    /// [`Self::travel_frame`] on `tables`; `player` is the player on the
    /// world map (`MapsHud::travel_player_location`).
    #[allow(
        clippy::too_many_lines,
        clippy::single_match_else,
        reason = "one window frame, step by step; a found map or its refusal"
    )]
    fn travel_frame_in(
        &mut self,
        tree: &mut Tree,
        res: &mut Resources,
        service: &mut StringService,
        (here, unlocked, player): (Option<Here>, Unlocked<'_>, Option<[f32; 2]>),
        tables: &MapTables,
    ) -> Vec<ItemOrder> {
        // A Zaishen button is GWToolbox's `/tp zb` (and kin).
        for word in std::mem::take(&mut self.hud.travel.zaishen_words) {
            self.qol_tp_command(&[word.to_owned()]);
        }
        let on = |ui: &Self, p: EdenPref| ui.options.prefs().get(PrefId::Eden(p)) != 0;
        let shown = on(self, EdenPref::TravelWindow);
        let search_english = on(self, EdenPref::TravelSearchEnglish);
        let zaishen = on(self, EdenPref::TravelZaishenButtons);
        let close_on_travel = on(self, EdenPref::TravelCloseOnTravel);
        // `collapse_on_travel` (`Travel` 1011-1013).
        let collapse_on_travel = on(self, EdenPref::TravelCollapseOnTravel);
        // The user destinations, read live.
        let dests = travel::destinations(self.options.lists().get(ListId::TravelDestinations));
        let wanted = self.hud.travel.wanted;
        let aliases = if wanted {
            travel::aliases(self.options.lists().get(ListId::TravelAliases))
        } else {
            Vec::new()
        };
        let outposts = Outposts {
            tables,
            unlocked,
            adjacency: Adjacency::builtin(),
        };
        let language = service.language();
        let host = &mut self.hud.travel;
        // `/tp zv` / `zm` / `zb` — `Travel(GetQuestGiverOutpost)`
        // (`DailyQuestsWindow.cpp` 1823), the default district.
        let gtob = unlocked(eden_client::daily_quests::map::GREAT_TEMPLE_OF_BALTHAZAR);
        for kind in std::mem::take(&mut host.dailies) {
            if let Some(giver) = kind.giver(gtob) {
                host.orders.push((giver, District::Current, 0));
            } else {
                tracing::info!(?kind, "/tp: no quest giver");
            }
        }
        // `TravelNearest` (991–999) — the nearest unlocked
        // outpost to the map (`GetNearestOutpost`), or to the player's spot
        // (`GetNearestOutpostToLocation(current, pos)`, 819–826).
        for near in std::mem::take(&mut host.nearest) {
            let outpost = match near {
                Some(map) => outposts.nearest(map),
                None => here
                    .zip(player)
                    .and_then(|(h, p)| outposts.nearest_to_location(h.mission, p)),
            };
            if let Some(o) = outpost {
                host.orders.push((o, District::Current, 0));
            } else {
                tracing::info!(?near, "/tp: no unlocked outpost near");
                // For the player's spot: near the map they are in.
                if let Some(map) = near.or(here.map(|h| h.mission)) {
                    let refusal = travel::Refusal::NoOutpost;
                    refused_line(&mut self.chat, &mut host.missions, language, refusal, map);
                }
            }
        }
        // `/tp <name>` (`ParseOutpost` 297–378), once the
        // names it searches have landed; the chat's suggestions read the same.
        if !host.searches.is_empty() || wanted {
            let missions = host
                .missions
                .get_or_insert_with(|| eden_base::game_tables::exe_tables().0);
            if host.areas.keys.is_none() {
                host.areas.keys = Some(SearchLists::build(&outposts, missions));
            }
            let pre = eden_client::daily_quests::is_pre_searing(
                here.and_then(|h| u16::try_from(h.mission).ok())
                    .and_then(|m| missions.region(m)),
            );
            // GWToolbox's `search_in_english` (on; its switch).
            let english = search_english
                && match host.areas.keys.as_ref() {
                    Some(keys) => host.areas.english.feed(keys, service),
                    None => false,
                };
            if host.areas.ready_english != Some(english) {
                host.areas.ready = [None, None];
                host.areas.ready_english = Some(english);
            }
            if let Some((areas, shown)) = host.areas.names(res, pre, english) {
                if std::mem::take(&mut host.wanted) {
                    let values = travel::values(shown, areas, &aliases, &dests, unlocked);
                    host.offered = Some(values);
                }
                for s in std::mem::take(&mut host.searches) {
                    match travel::find_matching_map(&s.query, areas) {
                        Some(m) => {
                            host.orders.push((
                                travel::pick_variant(m, s.pick),
                                s.district,
                                s.number,
                            ));
                        }
                        None => {
                            tracing::info!(query = %s.query, "/tp: did not recognize the outpost");
                            let text = EdenText::TravelNoOutpost;
                            let line = arg_line(language, text, &s.typed);
                            error_line(&mut self.chat, literal_body(&line));
                        }
                    }
                }
            }
        }
        // `/tp`'s orders go whether the window is shown or not.
        let mut out: Vec<ItemOrder> = std::mem::take(&mut host.orders)
            .into_iter()
            .filter_map(|(map, district, number)| {
                order(
                    travel::travel_to(here, &outposts, map, district, number),
                    map,
                    "/tp",
                )
                .map_err(|r| {
                    refused_line(&mut self.chat, &mut host.missions, language, r, map);
                })
                .ok()
            })
            .collect();
        if !shown {
            if let Some(w) = host.window.take() {
                w.close(tree);
            }
            host.clicks.clear();
            host.district = None;
            return out;
        }
        let missions = host
            .missions
            .get_or_insert_with(|| eden_base::game_tables::exe_tables().0);
        let names = host
            .outposts
            .get_or_insert_with(|| outpost_names(&outposts, missions));
        if host.window.is_some() && (host.destinations != dests || host.zaishen != zaishen) {
            // The list changed: the window again, with the new buttons.
            if let Some(w) = host.window.take() {
                w.close(tree);
            }
            host.clicks.clear();
        }
        if host.window.is_none() {
            host.window = Some(open_window(
                tree,
                missions,
                service.language(),
                (&dests, zaishen),
            ));
            host.destinations = dests;
            host.zaishen = zaishen;
            host.searched = None;
        }
        let Some(window) = host.window.as_mut() else {
            return out;
        };
        window.relayout(tree);
        if window.take_closed(tree) {
            if let Some(w) = host.window.take() {
                w.close(tree);
            }
            host.clicks.clear();
            self.options
                .set_pref(PrefId::Eden(EdenPref::TravelWindow), 0);
            return out;
        }
        // The search, answered when it changed, and again each frame until
        // every name it reads has landed.
        let typed = window.search(tree);
        let settled = host
            .searched
            .as_ref()
            .is_some_and(|(word, complete)| *word == typed && *complete);
        if !settled {
            let word: Vec<char> = char::decode_utf16(typed.iter().copied())
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect();
            let texts: Vec<(u32, Vec<char>)> = names
                .iter()
                .filter_map(|&(m, key)| text_of(res, key).map(|t| (m, t)))
                .collect();
            let complete = word.is_empty() || texts.len() == names.len();
            let found = travel::prefix_matches(
                texts.iter().map(|(m, t)| (*m, t.as_slice())),
                &word,
                RESULT_ROWS,
            );
            let shown: Vec<(u32, StringKey)> = found
                .iter()
                .map(|&m| (m, mission_key(missions, m)))
                .collect();
            window.set_results(tree, &shown);
            host.searched = Some((typed, complete));
        }
        let district = DISTRICTS
            .get(window.district(tree))
            .copied()
            .unwrap_or(District::Current);
        let number = district.tuple((0, 0)).2;
        host.district = Some((district, number));
        let clicks = std::mem::take(&mut host.clicks);
        for (map, dest) in clicks {
            // A user destination's own district wins (`Draw` 728–731).
            let (d, n) = dest
                .and_then(|i| host.destinations.get(i))
                .map_or((district, number), |d| d.effective(district, number));
            let t = travel::travel_to(here, &outposts, map, d, n);
            match order(t, map, "travel window") {
                Ok(o) => out.push(o),
                Err(r) => refused_line(&mut self.chat, &mut host.missions, language, r, map),
            }
        }
        // `close_on_travel` (`Travel` 1033: any travel that goes).
        if close_on_travel && !out.is_empty() {
            self.options
                .set_pref(PrefId::Eden(EdenPref::TravelWindow), 0);
        }
        // `collapse_on_travel` (`to_minimize`): the
        // window collapses to its title bar.
        if collapse_on_travel
            && !out.is_empty()
            && let Some(w) = self.hud.travel.window.as_ref()
        {
            tree.set_collapsed(w.window, true);
        }
        out
    }
}

impl WorldUi {
    /// `Travel(GetNearestOutpost(map), District::Current)` on the next frame,
    /// as `/tp`'s.
    pub(in crate::world_ui) fn travel_near(&mut self, map: u32) {
        self.hud.travel.nearest.push(Some(map));
    }

    /// The chat lines of travels refused elsewhere: the quest menu's and the
    /// quest log's (`MapsHud::take_travel_refusals`), the Daily Quests
    /// window's. Each with the map asked for.
    pub fn travels_refused(&mut self, refused: Vec<(travel::Refusal, u32)>) {
        let language = self.chat_language();
        for (refusal, map) in refused {
            let missions = &mut self.hud.travel.missions;
            refused_line(&mut self.chat, missions, language, refusal, map);
        }
    }

    /// One of `/tp`'s own errors as a chat line, `arg` in its `{}`.
    fn travel_error(&mut self, text: EdenText, arg: &str) {
        let line = arg_line(self.chat_language(), text, arg);
        error_line(&mut self.chat, literal_body(&line));
    }
}

/// A travel's error in the chat, on GWToolbox's own channel.
fn error_line(chat: &mut ChatHost, units: Option<Vec<u16>>) {
    if let Some(units) = units {
        chat.system_line(CommType::Type4.wire(), units);
    }
}

/// The chat line of a travel to `map` refused for `refusal` (none while
/// loading): `/tp`, the window's clicks, [`WorldUi::travel_near`] and
/// [`WorldUi::travels_refused`] all end here.
fn refused_line(
    chat: &mut ChatHost,
    missions: &mut Option<MissionNames>,
    language: Language,
    refusal: travel::Refusal,
    map: u32,
) {
    let missions = missions.get_or_insert_with(|| eden_base::game_tables::exe_tables().0);
    let name = u16::try_from(map).ok().and_then(|m| missions.name_id(m));
    error_line(chat, refusal.line(name, language));
}

/// A travel's `CtoS 177 TravelMission`, or its refusal, logged. `from`: who
/// asked.
fn order(
    t: Result<travel::Travel, travel::Refusal>,
    map: u32,
    from: &str,
) -> Result<ItemOrder, travel::Refusal> {
    match t {
        Ok(t) => {
            tracing::info!(
                from,
                mission = t.mission,
                territory = t.territory,
                language = t.language,
                district = t.district,
                "travel: CtoS 177 queued"
            );
            Ok(ItemOrder::Game(GameOrder::TravelMission {
                mission: u16::try_from(t.mission).unwrap_or(u16::MAX),
                // The low byte: international (−2) is `0xfe`.
                territory: t.territory.to_le_bytes()[0],
                district: u16::try_from(t.district).unwrap_or(u16::MAX),
                language: u8::try_from(t.language).unwrap_or(u8::MAX),
                flag: TRAVEL_FLAG,
            }))
        }
        Err(refusal) => {
            tracing::info!(from, map, ?refusal, "travel: nothing sent");
            Err(refusal)
        }
    }
}

/// `m`'s name key from the exe's mission names (`0`'s when unknown).
fn mission_key(missions: &MissionNames, m: u32) -> StringKey {
    u16::try_from(m)
        .ok()
        .and_then(|m| missions.name_id(m))
        .map_or(StringKey::Id(0), StringKey::Id)
}

/// The window as the switch opens it: the title and the search hint in
/// `language`, the district list in the client's words (Current District
/// an Eden row), the user destinations (the Options
/// list; GWToolbox's defaults until edited).
fn open_window(
    tree: &mut Tree,
    missions: &MissionNames,
    language: Language,
    (dests, zaishen): (&[Destination], bool),
) -> TravelWindow {
    let header = |text: EdenText| resolve(text, None, language);
    let districts = DISTRICTS
        .iter()
        .map(|d| {
            let key = d.label().unwrap_or(StringKey::Eden {
                text: EdenText::TravelCurrentDistrict,
                num: None,
            });
            LabelText::Client(TextSlot::new(key))
        })
        .collect();
    let destinations: Vec<(u32, StringKey)> = dests
        .iter()
        .map(|d| (d.map, mission_key(missions, d.map)))
        .collect();
    TravelWindow::open(
        tree,
        &header(EdenText::TravelTitle),
        StringKey::Eden {
            text: EdenText::TravelSearchHint,
            num: None,
        },
        districts,
        (
            &destinations,
            zaishen.then(|| {
                [
                    EdenText::DailyZaishenBounty,
                    EdenText::DailyZaishenMission,
                    EdenText::DailyZaishenVanquish,
                    EdenText::DailyZaishenCombat,
                ]
                .map(|text| StringKey::Eden { text, num: None })
            }),
        ),
    )
}

/// The `hud_travel` shot page: the window (English title and hint) with an
/// invented search, "Kam", answered with Kamadan (449).
pub(crate) fn shot_window(tree: &mut Tree) -> TravelWindow {
    /// Kamadan.
    const KAMADAN: u32 = 449;
    let missions = eden_base::game_tables::exe_tables().0;
    let dests = travel::destinations(&eden_client::qol::lists::defaults(
        ListId::TravelDestinations,
    ));
    let mut w = open_window(tree, &missions, Language::ENGLISH, (&dests, true));
    let typed: Vec<u16> = "Kam".encode_utf16().collect();
    w.set_search(tree, &typed);
    w.set_results(tree, &[(KAMADAN, mission_key(&missions, KAMADAN))]);
    w
}

/// Every valid outpost with its name key, in map order.
fn outpost_names(outposts: &Outposts<'_>, names: &MissionNames) -> Vec<(u32, StringKey)> {
    (0..u32::try_from(outposts.tables.zones.len()).unwrap_or(0))
        .filter(|&m| outposts.is_valid(m))
        .filter_map(|m| {
            let id = names.name_id(u16::try_from(m).ok()?)?;
            Some((m, StringKey::Id(id)))
        })
        .collect()
}

#[cfg(test)]
mod tests;
