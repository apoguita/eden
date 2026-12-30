//! The Info window's sections Lookup Map, Hovered Skill, Lookup Skill, Hovered
//! Item, Item, Quest and Quoted Item (`InfoWindow.cpp` `Draw` 1160–1166,
//! 1192–1252, `DrawDebugInfo` 799–803; `DrawSkillInfo` 220–253, `DrawItemInfo`
//! 294–335), in GWToolbox's order among the others.
//!
//! | here | GWToolbox |
//! |---|---|
//! | [`skill`] | `DrawSkillInfo(.., force_advanced = true)`: id, name, type, flags, file ids, coded name / description |
//! | [`item`] | `DrawItemInfo`: bag / slot, model id, name, dyes, dye tint; "Advanced": id, type, interaction, model file id, coded names, the mod struct |
//! | [`quest`] | "Quest": the active quest's id, marker, state, coded location and objectives |
//! | the hovered skill / item kept | `last_hovered_skill_id`, `last_hovered_item_id` |
//! | `VendorHost::quoted` | `quoted_item_id` (`StoC QuotedItemPrice`) |
//!
//! Lookup Map is GWToolbox's `MapPicker` (`eden_ui::game::widgets::map_picker`).
//! **OURS:** the "Quoted Item" section shows in
//! every build (GWToolbox's is `_DEBUG` only); "Complete Name Enc" is
//! the item's coded name `(item, 0, 0)` (assumed equal to the client's complete
//! name). Assumed: "`FileIds2`" is the skill's HD icon file; "Interaction" is
//! `ItemData.flags`. "Name Enc no mods" is
//! `eden_client::item_name::wiki_coded_name`; **OURS:** "Name (English)", that
//! name decoded in English (GWToolbox's wiki / market search text). "Dyes" /
//! "Dye tint" are `ItemData`'s colour word and item material byte; GWCA
//! `DyeInfo` calls that byte `dye_tint`. **Not reached:** the item's icon
//! image, "Desc Enc" (the item's info string), the quest's "Quest Entry" group
//! name, the skill's address fields.
//!
//! Source: GWToolbox++ `InfoWindow.cpp`
//! (`upstream/dev`, MIT). The "Mod Struct" line's `(identifier, arg1, arg2)`
//! slicing is GWCA `Item.h` `ItemModifier`'s (`>> 16`, `>> 8 & 0xff`, `&
//! 0xff`), which GWToolbox prints; the client slices a modifier differently.

use eden_client::inventory::Item;
use eden_client::inventory::naming::{ItemTables, NoTables};
use eden_client::item_name;
use eden_client::quest_log::QuestLog;
use eden_client::skill::{SkillData, SkillId};
use eden_client::ui_strings::{StringKey, StringService, WireText};
use eden_ui::game::Resources;

use super::{Items, file_hash, units_text};
use crate::world_ui::hud::travel::text_of;

/// The decoded text of string `id` (empty while it is pending).
fn text(res: &mut Resources, id: u32) -> String {
    text_of(res, StringKey::Id(id)).map_or_default(String::from_iter)
}

/// `DrawSkillInfo(skill, name, true)`.
pub(super) fn skill(out: &mut Items, res: &mut Resources, data: &SkillData, id: u32) {
    let Some(r) = data.get(SkillId(id)) else {
        return;
    };
    out.field("SkillID", id.to_string());
    out.field("Name", text(res, r.name_id));
    out.field("Type", r.skill_type.0.to_string());
    out.field("Flags", format!("{:08x}", r.flags.0));
    let [a, b] = file_hash(r.icon_file_id);
    out.field("FileIds", format!("{:08x} {a:04x} {b:04x}", r.icon_file_id));
    let [a, b] = file_hash(r.icon_file_id_hd);
    out.field("FileIds2", format!("{a:04x} {b:04x}"));
    out.field(
        "Name Enc",
        units_text(&eden_client::npc_dialog::string_units(r.name_id)),
    );
    out.field(
        "Desc Enc",
        units_text(&eden_client::npc_dialog::string_units(r.description_id)),
    );
}

/// What [`item`] shows of one item.
pub(super) struct ItemView<'a> {
    pub(super) id: u32,
    pub(super) item: &'a Item,
    /// `bag->index + 1`, `slot + 1`.
    pub(super) slot: Option<(u8, u8)>,
    pub(super) name: String,
    /// The English wiki name (empty while pending).
    pub(super) name_en: String,
    /// `GetItemEncNameWithoutMods`.
    pub(super) wiki: Option<WireText>,
    /// The item's coded name `(item, 0, 0)`.
    pub(super) complete: Option<WireText>,
}

/// `DrawItemInfo`; its "Advanced" under `advanced`, or open with
/// `force_advanced`.
pub(super) fn item(
    out: &mut Items,
    open: &std::collections::BTreeSet<&'static str>,
    advanced: Option<&'static str>,
    v: &ItemView<'_>,
) {
    let slot = v
        .slot
        .map_or_else(|| "-".to_owned(), |(b, s)| format!("{b}/{s}"));
    out.field("Bag/Slot", slot);
    let high = v.item.high.as_ref();
    out.field("ModelID", high.map_or(0, |h| h.model_id).to_string());
    out.field("Name", v.name.clone());
    out.field("Name (English)", v.name_en.clone());
    // GWToolbox 2fb3d6afa: the colour word's four nibbles, low first, and
    // the byte before it (the client's item material; GWToolbox's
    // `dye_tint`).
    let color = v.item.data.color;
    out.field(
        "Dyes",
        format!(
            "{} {} {} {}",
            color & 0xf,
            (color >> 4) & 0xf,
            (color >> 8) & 0xf,
            color >> 12
        ),
    );
    out.field("Dye tint", v.item.data.material.to_string());
    if let Some(key) = advanced
        && !out.header(open, key, "Advanced")
    {
        return;
    }
    out.field("Id", v.id.to_string());
    out.field("Type", v.item.data.item_type.to_string());
    out.field("Interaction", format!("0x{:X}", v.item.data.flags));
    out.field("model_file_id", format!("0x{:X}", v.item.data.file_id));
    let redacted = |t: Option<&WireText>| t.map_or_default(WireText::redacted_words);
    out.field("Name Enc", redacted(high.and_then(|h| h.name.as_ref())));
    out.field("Name Enc no mods", redacted(v.wiki.as_ref()));
    out.field("Complete Name Enc", redacted(v.complete.as_ref()));
    let codes = high.map_or_default(|h| h.codes.as_slice());
    if !codes.is_empty() {
        out.text("Mod Struct (identifier, arg1, arg2)");
        for (i, &m) in codes.iter().enumerate() {
            out.field(
                &format!("Mod Struct {}", i.saturating_add(1)),
                format!("0x{m:X} ({} {} {})", m >> 16, (m >> 8) & 0xff, m & 0xff),
            );
        }
    }
}

/// "Quest": the active quest (`GetActiveQuest`).
pub(super) fn quest(out: &mut Items, log: &QuestLog) {
    let Some(q) = log.get(log.active) else {
        return;
    };
    out.text(format!("ID: 0x{:X}", q.id));
    out.text(format!("Marker: ({:.0}, {:.0})", q.marker[0], q.marker[1]));
    out.text(format!("State: 0x{:08x}", q.log_state));
    out.field("Location:", units_text(&q.location));
    // `GetQuestEntryGroupName`.
    out.field(
        "Quest Entry:",
        units_text(&entry_group(q.log_state, &q.location)),
    );
    out.field("Objectives:", units_text(&q.objectives));
}

/// `GetQuestEntryGroupName`'s coded name by `log_state & 0xf0`: `0x20` text
/// `0x564`; `0x40` `0x8102 0x1978` with the location as argument; `0` text
/// `0x565` with it; anything else (or no location) none.
fn entry_group(log_state: u32, location: &[u16]) -> Vec<u16> {
    let with = |head: &[u16]| {
        if location.is_empty() {
            return Vec::new();
        }
        let mut out = head.to_vec();
        out.push(eden_client::ui_strings::PARAM_SEGMENT_FIRST);
        out.extend_from_slice(location);
        out.push(eden_client::ui_strings::TERM_INTERMEDIATE);
        out
    };
    match log_state & 0xf0 {
        0x20 => vec![QUEST_ENTRY_PRIMARY],
        0x40 => with(&QUEST_ENTRY_AREA),
        0 => with(&[QUEST_ENTRY_AT]),
        _ => Vec::new(),
    }
}

/// [`entry_group`]'s string for `log_state & 0xf0 == 0x20`.
const QUEST_ENTRY_PRIMARY: u16 = 0x564;
/// ... `0`, with the location as argument.
const QUEST_ENTRY_AT: u16 = 0x565;
/// ... `0x40` (a two-word id), with the location as argument.
const QUEST_ENTRY_AREA: [u16; 2] = [0x8102, 0x1978];

impl crate::world_ui::WorldUi {
    /// The skill the mouse is on: the skill bar's, else a capture or tome
    /// row's.
    pub fn hovered_skill_id(&self, tree: &mut eden_ui::game::Tree) -> Option<u32> {
        self.skill_host
            .hovered_tip(tree, false)
            .map(|(s, _, _)| s.0)
            .or_else(|| self.hud.skill_capture.hovered_skill(tree).map(|(s, _)| s.0))
            .or_else(|| self.hud.skill_tome.hovered_skill(tree).map(|(s, _)| s.0))
    }

    /// `item`'s [`item`] section, `advanced` keying its "Advanced" node
    /// (`None`: shown open, `force_advanced`).
    pub(super) fn info_item(
        &mut self,
        (res, service): (&mut Resources, &mut StringService),
        open: &std::collections::BTreeSet<&'static str>,
        out: &mut Items,
        id: u32,
        advanced: Option<&'static str>,
    ) {
        let tables = self.skill_host.data();
        let tables: &dyn ItemTables = match &tables {
            Some(t) => t,
            None => &NoTables,
        };
        let inv = &self.inventory_host;
        let Some(it) = inv.item(id) else {
            return;
        };
        // The English name and the wiki coded name.
        let en_names = &mut self.hud.info_window.en_names;
        en_names.poll(service);
        en_names.request(service, id, it, tables);
        let name_en = en_names.get(id).map_or_default(|n| n.name_en);
        let wiki = item_name::wiki_coded_name(it, tables);
        let slot = it.at.and_then(|(_, bag, s)| {
            let b = inv
                .player_inventory()?
                .bags
                .iter()
                .find(|b| b.id == bag)?
                .slot?;
            Some((b.0.saturating_add(1), s.saturating_add(1)))
        });
        let complete = inv.item_name(id, 0);
        // The name through the string service (a coded name is sealed):
        // one wire per item shown, released with the window.
        let names = &mut self.hud.info_window.item_names;
        let name = complete
            .clone()
            .map(|w| super::shown_text(names, service, id, w))
            .and_then(|h| text_of(res, StringKey::Wire(h)))
            .map_or_default(String::from_iter);
        let v = ItemView {
            id,
            item: it,
            slot,
            name,
            name_en,
            wiki,
            complete,
        };
        item(out, open, advanced, &v);
    }

    /// Step b's sections between Dialog and Enemy count: Hovered Skill,
    /// Lookup Skill, Hovered Item, Item (`show_item`), Quest (`show_quest`).
    pub(super) fn info_window_b(
        &mut self,
        tree: &mut eden_ui::game::Tree,
        (res, service): (&mut Resources, &mut StringService),
        open: &std::collections::BTreeSet<&'static str>,
        out: &mut Items,
        [show_item, show_quest]: [bool; 2],
    ) {
        // `GetHoveredSkill()`: the skill bar's, else a capture or tome
        // row's; the last one kept.
        let hovered = self.hovered_skill_id(tree);
        if let Some(s) = hovered {
            self.hud.info_window.last_skill = s;
        }
        let data = self.skill_host.data();
        if out.header(open, "hovered_skill", "Hovered Skill")
            && let Some(d) = &data
        {
            skill(out, res, d, self.hud.info_window.last_skill);
        }
        if out.header(open, "lookup_skill", "Lookup Skill") {
            out.input("Skill ID");
            if let (Some(d), Some(id)) = (&data, self.hud.info_window.typed(tree, "Skill ID")) {
                skill(out, res, d, id);
            }
        }
        if !show_item {
            if show_quest && out.header(open, "quest", "Quest") {
                quest(out, self.hud.quests.log());
            }
            return;
        }
        // `GetHoveredItem()`: an inventory / storage slot's, else a HUD
        // window's tip item; the last one kept.
        let hovered = self
            .inventory_host
            .hovered_item(tree)
            .map(|(i, _)| i)
            .or_else(|| {
                self.hud.item_tip_owner(tree).map(|(t, _)| match t {
                    eden_feeds::inventory_feed::TipItems::One(i)
                    | eden_feeds::inventory_feed::TipItems::Dual(i, _) => i,
                })
            });
        if let Some(i) = hovered {
            self.hud.info_window.last_item = i;
        }
        if out.header(open, "hovered_item", "Hovered Item") {
            let last = self.hud.info_window.last_item;
            self.info_item((res, service), open, out, last, None);
        }
        if out.header(open, "item", "Item") {
            out.text("First item in inventory");
            if let Some(first) = self.inventory_host.bag_slot_item(0, 0) {
                self.info_item((res, service), open, out, first, Some("item_advanced"));
            }
        }
        if show_quest && out.header(open, "quest", "Quest") {
            quest(out, self.hud.quests.log());
        }
    }
}

#[cfg(test)]
mod dye_tests {
    use std::collections::BTreeSet;

    use eden_client::inventory::{Item, ItemData};
    use eden_ui::game::info_window::InfoItem;

    use super::{ItemView, item};
    use crate::world_ui::hud::info_window::Items;

    /// GWToolbox 2fb3d6afa: "Dyes" prints the colour word's nibbles low first
    /// and "Dye tint" the material byte, after the names and above "Advanced".
    /// Catches nibbles printed high first or the rows dropped.
    #[test]
    fn dyes_and_dye_tint_follow_the_names() {
        let it = Item {
            data: ItemData {
                color: 0x4321,
                material: 7,
                ..ItemData::default()
            },
            quantity: 1,
            formula: 0,
            salvageable: 0,
            high: None,
            at: None,
            profession: 0,
            customized: false,
        };
        let v = ItemView {
            id: 1,
            item: &it,
            slot: None,
            name: String::new(),
            name_en: String::new(),
            wiki: None,
            complete: None,
        };
        let mut out = Items::default();
        item(&mut out, &BTreeSet::new(), Some("item_advanced"), &v);
        let rows: Vec<(String, String)> = out
            .items
            .into_iter()
            .map(|i| match i {
                InfoItem::Field { label, value } => (label, value),
                InfoItem::Header { title, .. } => (title, String::new()),
                _ => (String::new(), String::new()),
            })
            .collect();
        let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Bag/Slot",
                "ModelID",
                "Name",
                "Name (English)",
                "Dyes",
                "Dye tint",
                "Advanced"
            ]
        );
        let value = |l: &str| rows.iter().find(|(r, _)| r == l).map(|(_, v)| v.as_str());
        assert_eq!(value("Dyes"), Some("1 2 3 4"));
        assert_eq!(value("Dye tint"), Some("7"));
    }
}
