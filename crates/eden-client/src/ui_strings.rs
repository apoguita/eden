//! Client strings for the game-layer UI, resolved off the UI thread.
//!
//! The client resolves a string asynchronously: a decode task loads the leaf ids
//! one text file at a time, then they are decrypted, substituted and fixed up,
//! and a callback fires with the text. [`StringService`] is that pipeline: one
//! worker thread owns the per-language [`TextTable`]s, loading a 1024-string file
//! on its first miss, and results come back through [`StringService::poll`],
//! which never blocks.
//!
//! # Authored keys, and the one key that carries wire text
//!
//! `Id`, `Numbered`, `Nested` and `Clock` keys resolve **authored** text: a
//! client-shipped table template plus Eden's own integers for
//! `%num1%`..`%num6%` and other table strings for a [`StringKey::Nested`]
//! key's `%strN%` (and a [`StringKey::Clock`]'s zero-padded digits and one
//! space). A `%strN%` no key fills (a character name in `0x1d5`, the delete
//! prompt) becomes `RunContent::Slot(N - 1)`: `eden-ui` fills it at the draw
//! call, and the runtime value never enters this module. A slot nothing fills draws
//! nothing.
//!
//! [`StringKey::Wire`] is a coded string from the wire (a chat line), handed in
//! as a sealed [`WireText`] by [`StringService::submit_wire`] and kept until
//! [`StringService::release`]. Its template units are authored (markup
//! honoured); **every unit that came from the wire is an
//! [`Origin::Coded`] run and becomes a [`ParamText`] in a slot**, drawn
//! literally by `eden-ui`, so no wire text reaches the
//! markup parser but the digits that a tag of the template asks for
//! (`<a=%num1%>`). `ParamText`'s one reader is `as_str_for_glyph`, called only
//! under `crates/eden-ui/`.
//!
//! [`StringKey::Description`] is a skill description: the key carries the inputs and the worker
//! builds the tree with `crate::skill`'s one assembler. Its parameters are the client's own
//! literals (`<c=#8fff8f>`, `</c>`) and Eden's digits — client-authored, so
//! they join the table text and their markup is honoured (the green numbers).
//! Player text never reaches this path : nothing in the key is text.
//!
//! [`StringKey::Eden`] is one of Eden's own strings (`crate::eden_text`, a
//! table per language with an English fallback): resolved in
//! [`StringService::request`] itself, with no file and no worker.
//!
//! **This module never logs.** A source-grep test enforces it. A failure
//! travels as a [`StringError`], which is a kind and never a value from the
//! string, and the composition root logs it with the id (never for a `Wire`
//! key).
//!
//! # Failure is visible
//!
//! No text means the id drawn as
//! digits, never an English fallback. This module reports *why* there is no
//! text; `eden-ui` draws the digits.
//!
//! The pipeline is the client's encoded-string decode over the text table. The file-id
//! table is located through `eden-exedata` and never by address.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use eden_exedata::idiom::{self, FindOptions};
use eden_exedata::pe::PeImage;
use eden_locale::{Lookup, TextTable};
use eden_store::LegacyArchiveSource;
use eden_text::{Coded, CodedString, Origin, Param, Piece, Resolved, SubstituteError, substitute};

use crate::ui_art::{Break, RichText, Template, TextRun};

#[cfg(test)]
mod tests;

/// A language slot, `0..18`. Only the twelve slots the file-id table populates
/// have text; the others resolve to [`StringError::NoTable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Language(pub u8);

impl Language {
    /// Language 0, English.
    pub const ENGLISH: Self = Self(0);

    /// The file-id table's row count: the text filenames take languages up to `0x11`.
    pub const SLOTS: u8 = 18;
}

/// `%num1%`.`%num6%`: the numeric placeholders.
pub const MAX_NUMS: usize = 6;

/// `%str1%`..`%str3%`: the string placeholders, logical slots 7–9.
/// A [`StringKey::Nested`] fills at most this many.
pub const MAX_NESTED: usize = 3;

/// The first `%strN%` slot's logical number (`Param::Literal`'s `slot`).
const FIRST_STR_SLOT: u8 = 7;

/// `%str2%`'s logical slot.
const SECOND_STR_SLOT: u8 = 8;

/// The error tags round a [`StringKey::Warned`] inner string.
const ERROR_TAG_OPEN: &str = "<c=@Warning>";
/// See [`ERROR_TAG_OPEN`].
const ERROR_TAG_CLOSE: &str = "</c>";

/// The timer's template, `%str1%:%str2%`.
const CLOCK_ID: u32 = 0x46a;

/// Stands in for an unfilled `%strN%` (`N` = 1 + the offset from this unit)
/// between substitution and [`finish`], which turns it into
/// `RunContent::Slot(N - 1)`. U+FDD0..U+FDD2 are noncharacters, and only an
/// [`Origin::Coded`] unit is read as one, so table text never forges a slot.
/// A wire literal is Coded too, so in a `Wire` string no unit is read as a
/// marker ([`finish`]).
const STR_SLOT_MARK: u16 = 0xFDD0;

/// The "no string" id: an id no string table holds, so text keyed by it
/// resolves to nothing.
pub const NO_STRING: u32 = u32::MAX;

/// Names a [`WireText`] the service keeps until [`StringService::release`].
/// Issued by [`StringService::submit_wire`]; never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WireHandle(pub u64);

/// What a control shows. Holds no text.
///
/// `#[non_exhaustive]`: a `match` outside this crate needs a `_` arm, which
/// draws nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StringKey {
    /// A coded string from the wire, by handle. The text
    /// stays inside the service; a failed `Wire` key draws nothing.
    Wire(WireHandle),
    /// A parameterless string: a label, a skill or item name, a tip.
    Id(u32),
    /// A parameterless string drawn as a plain text control draws it, with no markup: a
    /// `<` is a character. The client's buttons do (`0x1b` "< Back" shows its
    /// `<`, where the markup text skips an unclosed tag to the end). Resolved as
    /// `<quote>` + the text through the one parser
    /// (`<quote>` makes the rest of the string literal).
    Plain(u32),
    /// A string whose `%num1%`..`%num{count}%` are Eden or game integers.
    /// Build it with [`StringKey::numbered`], which zeroes the unused tail so
    /// two equal requests are one key.
    Numbered {
        /// The string id.
        id: u32,
        /// The values, `nums[0]` for `%num1%`.
        nums: [u32; MAX_NUMS],
        /// How many of `nums` are used.
        count: u8,
    },
    /// A clock: template `0x46a` (`%str1%:%str2%`) with the minutes and seconds
    /// of `seconds` as `%02i`, so `"MM:SS"` (wider minutes print in full). With
    /// a `label`, the label's text, one space, then the clock: The hide-UI
    /// control concatenates `0xc551`, `" "` and the timer. The caller floors
    /// the time and takes its magnitude, as the client does. Build it with
    /// [`StringKey::clock`].
    Clock {
        /// The label string id, if any.
        label: Option<u32>,
        /// Whole seconds.
        seconds: u32,
    },
    /// A string whose `%str1%`..`%str{count}%` are other table strings, as
    /// the client builds `encode(id, 10, encode(a), 11,
    /// encode(b))` (`0x1c7`, `0x2ff`). Table
    /// ids only, one level deep: an inner string's own placeholders stay
    /// empty. Build it with [`StringKey::nested`]; a `count` above
    /// [`MAX_NESTED`] resolves [`StringError::Malformed`].
    Nested {
        /// The outer string id.
        id: u32,
        /// The inner string ids, `strs[0]` for `%str1%`.
        strs: [u32; MAX_NESTED],
        /// How many of `strs` are used.
        count: u8,
    },
    /// A [`StringKey::Nested`] key with some of its inner strings in the
    /// error tags, `<c=@Warning>` and `</c>`: the template preview's refused
    /// professions. The tags are the client's own literals, so their markup is
    /// honoured. Without `id` the first inner string alone.
    Warned {
        /// The outer string id, if any.
        id: Option<u32>,
        /// `%str1%`, `%str2%`: table string ids.
        strs: [u32; 2],
        /// Which of `strs` are in the tags.
        warned: [bool; 2],
    },
    /// A [`StringKey::Nested`] key whose `%num1%` is a number too:
    /// The encoding `(id, 10, (a), 11, (b), 1, n)`, the profession tag "W/A20"
    /// (`0x33a` / `0x339` with the abbreviations and the level). Build it with
    /// [`StringKey::nested_numbered`].
    NestedNumbered {
        /// The outer string id.
        id: u32,
        /// The inner string ids, `strs[0]` for `%str1%`.
        strs: [u32; MAX_NESTED],
        /// How many of `strs` are used.
        count: u8,
        /// `%num1%`.
        num: u32,
    },
    /// A skill description: the service builds the
    /// tree with `crate::skill`'s one assembler over the tables given to
    /// [`StringService::set_skills`]. Every unit is client-authored — table
    /// templates, Eden's digits, and the client's own colour literals
    /// (the encoding `(8, 7, L"<c=#8fff8f>")`) — so its markup is honoured; no
    /// runtime text can enter, because the key holds inputs, not text.
    Description(crate::skill::DescriptionKey),
    /// An amount of gold as the client codes its name: under 1000 [`gold::GOLD`] with
    /// the amount; else [`gold::PLATINUM`] with the thousands when nothing is left
    /// over, or [`gold::PLAT_GOLD`] / [`gold::PLAT_GOLD_SHORT`] (`platinum` false)
    /// with both. With `outer`, that string with the amount as its `%str1%` (the
    /// encoding `(outer, 10, coded)`: "Max (…)").
    Gold {
        /// The template taking the amount as `%str1%`, if any.
        outer: Option<u32>,
        /// The gold.
        amount: u32,
        /// Picks the form with both amounts.
        platinum: bool,
    },
    /// Parameterless table strings one after another, as the client builds the
    /// encoding `(a)` then `b` and `c` concatenated (the map info: `0x2b5`,
    /// `7`, the location's description). Build it with [`StringKey::joined`].
    Joined {
        /// The ids, in order.
        ids: [u32; MAX_NESTED],
        /// How many of `ids` are used.
        count: u8,
    },
    /// `encode(id, 10, encode(inner, 10, encode(a), 11,
    /// encode(b)), 11, encode(tail))`: a string whose `%str1%` is a
    /// nested key itself — the district list's entry, the region and
    /// language pair then the district.
    NestedPair {
        /// The outer string id.
        id: u32,
        /// `%str1%`'s template.
        inner: u32,
        /// That template's `%str1%`, `%str2%`.
        inner_strs: [u32; 2],
        /// `%str2%`.
        tail: u32,
    },
    /// A hero picker entry: the encoding `(id, 10, <tag>, 11, encode(name))`,
    /// `<tag>` = the profession tag `encode(tag, 10, abbr₁, 11, abbr₂, 1,
    /// level)` over the first `abbr_count` abbreviations.
    HeroPick {
        /// The outer template (`0x4c6`).
        id: u32,
        /// The tag's template (`0x33a` / `0x339` / `0x2c1`).
        tag: u32,
        /// The professions' abbreviations.
        abbrs: [u32; 2],
        /// How many of `abbrs` the tag takes.
        abbr_count: u8,
        /// The tag's `%num1%`: the hero's level.
        level: u32,
        /// The hero's name id.
        name: u32,
    },
    /// One of Eden's own strings (`crate::eden_text`) in the current
    /// language, `%num1%` = `num`: resolved at once, never from a file.
    Eden {
        /// The string.
        text: crate::eden_text::EdenText,
        /// `%num1%`, if the template has one.
        num: Option<u32>,
    },
    /// One of Eden's own strings with `%num1%` = `value` over ten to the
    /// `digits`, as [`crate::eden_text::decimal`] writes it. Resolved at once
    /// as [`StringKey::Eden`].
    EdenDecimal {
        /// The template.
        text: crate::eden_text::EdenText,
        /// The number, in steps of its last decimal.
        value: i64,
        /// How many decimals it has.
        digits: u8,
        /// Zeros at its end are left out.
        trim: bool,
    },
    /// One of Eden's own strings with `%num1%`..`%num3%` =
    /// `nums` and `%str1%` / `%str2%` = other Eden strings (`None`: empty),
    /// resolved at once as [`StringKey::Eden`]
    /// (`crate::eden_text::resolve_args`).
    EdenArgs {
        /// The template.
        text: crate::eden_text::EdenText,
        /// `%num1%`..`%num3%`.
        nums: [u32; 3],
        /// `%str1%`, `%str2%`.
        strs: [Option<crate::eden_text::EdenText>; 2],
    },
    /// One of Eden's own strings with `%num1%`..`%num5%` = `nums` and
    /// `%str1%` / `%str2%` = client table strings by id (`None`, or one
    /// that fails: empty), as GWToolbox puts a decoded client string into
    /// its own sentence (`Resources::GetCampaignName`).
    EdenIds {
        /// The template.
        text: crate::eden_text::EdenText,
        /// `%num1%`..`%num5%`.
        nums: [u32; 5],
        /// `%str1%`, `%str2%`: client string ids.
        ids: [Option<u32>; 2],
    },
    /// The district list's entry: the encoding `(id, 10, first, 11, second)`,
    /// `first` the region alone (the encoding `(region)`) or, with `pair =
    /// [template, language]`, `encode(template, 10, encode(region), 11,
    /// encode(language))`; `second` the encoding `(tail)`, with `num` the
    /// encoding `(tail, 1, num)` ("District n", `0x10a3d`).
    DistrictEntry {
        /// The outer template.
        id: u32,
        /// The region string.
        region: u32,
        /// The pair template and the language name, if any.
        pair: Option<[u32; 2]>,
        /// `%str2%`'s template.
        tail: u32,
        /// Its `%num1%`, if any.
        num: Option<u32>,
    },
}

/// The client string id an Eden key takes in
/// place of its own text (`EdenText::client_id`, the reviewed
/// `text/client_ids.tsv`); only a plain text (no number) is mapped.
const fn client_id_of(key: StringKey) -> Option<u32> {
    match key {
        StringKey::Eden { text, num: None } => text.client_id(),
        _ => None,
    }
}

/// `rich`'s text runs' characters, markup and slots dropped: a client
/// string as a word inside Eden's own sentence ([`StringKey::EdenIds`]).
fn run_text(rich: &RichText) -> String {
    rich.runs
        .iter()
        .filter_map(|run| match &run.content {
            crate::ui_art::RunContent::Text(c) => Some(c.iter().collect::<String>()),
            crate::ui_art::RunContent::Slot(_) => None,
        })
        .collect()
}

/// An Eden key's text in `language` ([`StringKey::Eden`],
/// [`StringKey::EdenDecimal`], [`StringKey::EdenArgs`]); `None` for every
/// other key.
fn eden_resolved(key: StringKey, language: Language) -> Option<String> {
    match key {
        StringKey::Eden { text, num } => Some(crate::eden_text::resolve(text, num, language)),
        StringKey::EdenDecimal {
            text,
            value,
            digits,
            trim,
        } => Some(crate::eden_text::resolve_decimal(
            text, value, digits, trim, language,
        )),
        StringKey::EdenArgs { text, nums, strs } => {
            Some(crate::eden_text::resolve_args(text, nums, strs, language))
        }
        _ => None,
    }
}

impl StringKey {
    /// A [`StringKey::Numbered`] over `nums`; `None` for more than six values.
    pub fn numbered(id: u32, nums: &[u32]) -> Option<Self> {
        let count = u8::try_from(nums.len()).ok()?;
        let mut all = [0; MAX_NUMS];
        all.get_mut(..nums.len())?.copy_from_slice(nums);
        Some(Self::Numbered {
            id,
            nums: all,
            count,
        })
    }

    /// A [`StringKey::Nested`] over the inner ids `strs`; `None` for more
    /// than three.
    pub fn nested(id: u32, strs: &[u32]) -> Option<Self> {
        let count = u8::try_from(strs.len()).ok()?;
        let mut all = [0; MAX_NESTED];
        all.get_mut(..strs.len())?.copy_from_slice(strs);
        Some(Self::Nested {
            id,
            strs: all,
            count,
        })
    }

    /// A [`StringKey::NestedNumbered`] over the inner ids `strs` and
    /// `%num1%` = `num`; `None` for more than three ids.
    pub fn nested_numbered(id: u32, strs: &[u32], num: u32) -> Option<Self> {
        match Self::nested(id, strs)? {
            Self::Nested { id, strs, count } => Some(Self::NestedNumbered {
                id,
                strs,
                count,
                num,
            }),
            _ => None,
        }
    }

    /// A [`StringKey::Joined`] over `ids`; `None` for none or more than three.
    pub fn joined(ids: &[u32]) -> Option<Self> {
        if ids.is_empty() {
            return None;
        }
        let count = u8::try_from(ids.len()).ok()?;
        let mut all = [0; MAX_NESTED];
        all.get_mut(..ids.len())?.copy_from_slice(ids);
        Some(Self::Joined { ids: all, count })
    }

    /// A [`StringKey::Clock`].
    pub const fn clock(label: Option<u32>, seconds: u32) -> Self {
        Self::Clock { label, seconds }
    }

    /// The string id, which a failed key draws as digits. For a
    /// [`StringKey::Nested`] key, the outer id; for a [`StringKey::Clock`],
    /// the label, else the clock template; for a [`StringKey::Description`],
    /// its outer template `0x36c`. `None` for a [`StringKey::Wire`]
    /// key, which has no one id and draws nothing when it fails.
    pub const fn table_id(self) -> Option<u32> {
        match self {
            Self::Id(id)
            | Self::Plain(id)
            | Self::Numbered { id, .. }
            | Self::Nested { id, .. }
            | Self::Warned { id: Some(id), .. }
            | Self::Warned {
                id: None,
                strs: [id, _],
                ..
            }
            | Self::NestedNumbered { id, .. }
            | Self::NestedPair { id, .. }
            | Self::HeroPick { id, .. }
            | Self::DistrictEntry { id, .. }
            | Self::Joined { ids: [id, ..], .. }
            | Self::Gold {
                outer: Some(id), ..
            } => Some(id),
            Self::Gold {
                outer: None,
                amount,
                platinum,
            } => Some(gold::template(amount, platinum)),
            Self::Clock {
                label: Some(label), ..
            } => Some(label),
            Self::Clock { label: None, .. } => Some(CLOCK_ID),
            // The outer template, as for a nested key.
            Self::Description(_) => Some(crate::skill::TYPE_BODY_ATTRIBUTE),
            // Eden's strings never fail; a wire string has no one id.
            Self::Wire(_)
            | Self::Eden { .. }
            | Self::EdenDecimal { .. }
            | Self::EdenArgs { .. }
            | Self::EdenIds { .. } => None,
        }
    }

    /// [`StringKey::table_id`], with `0` for a [`StringKey::Wire`] key.
    pub const fn id(self) -> u32 {
        match self.table_id() {
            Some(id) => id,
            None => 0,
        }
    }
}

/// A coded string from the wire: content or a third party's
/// identity. Sealed: minted only inside this crate
/// (`pub(crate)`), read only by the service's worker, and its `Debug`
/// prints no unit and no length.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WireText(Arc<[u16]>);

/// The coded-string grammar's argument-segment opener and segment end
/// (`eden_text`'s), for the crates that build coded units without naming
/// `eden_text`.
pub use eden_text::{PARAM_SEGMENT_FIRST, TERM_INTERMEDIATE};

impl WireText {
    /// The session's packet path (the chat model, `crate::chat`) mints one
    /// from coded units it has already validated.
    pub(crate) fn from_wire(units: Vec<u16>) -> Self {
        Self(Arc::from(units))
    }

    /// The units, for the worker and this crate's tests.
    pub(crate) fn units(&self) -> &[u16] {
        &self.0
    }

    /// OURS: the units, for a Python script in this process
    /// (`eden-cli`'s `python`), which decodes them itself. Never logged.
    #[must_use]
    pub fn script_units(&self) -> &[u16] {
        &self.0
    }

    /// The units as an Agent Appearance rule
    /// compares them ([`crate::qol::agent_appearance::enc_name_hash`]); the
    /// units stay sealed.
    #[must_use]
    pub fn enc_name_hash(&self) -> u64 {
        crate::qol::agent_appearance::enc_name_hash(&self.0)
    }

    /// The units as the item census log writes them, every literal
    /// run (a player name) as `<name>` (`crate::inventory::census`).
    #[must_use]
    pub fn redacted_words(&self) -> String {
        crate::inventory::census::redacted_words(&self.0)
    }
}

impl std::fmt::Debug for WireText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WireText { .. }")
    }
}

/// One wire run of a resolved [`StringKey::Wire`] string: a sender's name, a
/// chat body. Drawn literally into its slot.
#[derive(Clone, PartialEq, Eq)]
pub struct ParamText(String);

impl ParamText {
    /// The text, for the glyph pass only. Called only under `crates/eden-ui/`, as the
    /// argument of `SlotValue::Glyphs` (`eden_ui::game::strings::slot_values`),
    /// and for the desktop notification's body
    /// (`eden_ui::game::strings::plain_text`), which also makes
    /// `/quest`'s party-chat bodies (`eden_ui::game::quest_ping`).
    #[must_use]
    pub fn as_str_for_glyph(&self) -> &str {
        &self.0
    }

    /// An expected value for a test's `assert_eq!`: a constructor, not a
    /// reader, so tests outside `eden-ui` never call the glyph reader.
    #[cfg(test)]
    pub(crate) fn expected(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl std::fmt::Debug for ParamText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ParamText([redacted])")
    }
}

/// Why a key has no text. A kind only: never a value, a length or a unit from
/// the string, so its `{}` and `{:?}` are safe to log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum StringError {
    /// The language has no file-id row, the archive is absent, or the
    /// id's text file is missing or will not parse.
    #[error("no text table for this language")]
    NoTable,
    /// The id's text file is there but could not be fetched now (a lost
    /// connection, a failed read): worth asking for again
    /// ([`FETCH_RETRY`]).
    #[error("the text file was not served")]
    NotServed,
    /// The id is past the language's id space. The client asserts;
    /// Eden refuses.
    #[error("string id out of range")]
    OutOfRange,
    /// The record is absent (`size == 6`).
    #[error("string id has no entry")]
    Absent,
    /// The record is bit-packed, which in retail is exactly the RC4-encrypted
    /// set, and the coded string carried no security
    /// field to decrypt it with (a keyed one is decrypted:
    /// `eden_locale::TextTable::template_secured`).
    #[error("string is encrypted")]
    Encrypted,
    /// Substitution refused the string. `eden_text`'s error is mapped here by
    /// kind and never leaves this module.
    #[error("malformed coded string")]
    Malformed,
    /// The post-decode rule blanked it: a unit below `0x20` other than `\n`.
    #[error("blanked by the post-decode rule")]
    Blanked,
    /// The worker thread is gone. Every key pending when it died, and every
    /// key asked for after, fails with this once.
    #[error("string service stopped")]
    ServiceStopped,
    /// A [`StringKey::Description`] the skill tables cannot describe: no
    /// tables, an unknown skill, or a row the client would assert on
    /// (`crate::skill::DescribeError`).
    #[error("no skill description")]
    NoSkill,
}

/// A resolved string: authored runs, markup honoured.
///
/// Its text runs are all table template, Eden's digits or inner table
/// strings; an unfilled `%strN%` is a `RunContent::Slot(N - 1)` run for
/// `eden-ui` to fill (module docs). A [`StringKey::Wire`] string's wire runs
/// are [`UiText::params`], `RunContent::Slot(i)` ↔ `params[i]`.
#[derive(Clone, PartialEq, Eq)]
pub struct UiText {
    rich: RichText,
    params: Vec<ParamText>,
}

impl UiText {
    /// Authored runs as a resolved string, for a test or a synthetic source.
    /// `RichText` is authored by construction, so this admits no
    /// runtime text.
    pub fn from_rich(rich: RichText) -> Self {
        Self {
            rich,
            params: Vec::new(),
        }
    }

    /// The runs to lay out.
    pub fn rich(&self) -> &RichText {
        &self.rich
    }

    /// A `Wire` string's wire runs, slot by slot; empty for every other key.
    pub fn params(&self) -> &[ParamText] {
        &self.params
    }

    /// Each `<a>` of the text in order: its id, and what stands inside it as
    /// a text of its own without the link. Its parameters keep their slots
    /// and values. A break before the link does not come along.
    #[must_use]
    pub fn anchor_texts(&self) -> Vec<(Option<u32>, Self)> {
        (0u16..)
            .zip(&self.rich.anchors)
            .map(|(i, a)| {
                let inside = self.rich.runs.iter();
                let mut runs: Vec<TextRun> = inside
                    .filter(|r| r.style.anchor == Some(i))
                    .cloned()
                    .collect();
                for r in &mut runs {
                    r.style.anchor = None;
                }
                if let Some(first) = runs.first_mut() {
                    first.break_before = Break::None;
                }
                let rich = RichText {
                    runs,
                    anchors: Vec::new(),
                };
                let params = self.params.clone();
                (a.id, Self { rich, params })
            })
            .collect()
    }
}

impl std::fmt::Debug for UiText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UiText { .. }")
    }
}

/// Resolved text-table units, the only input [`Template::from_table`] takes.
///
/// **Sealed.** The field is private and the one constructor is a private
/// function of this module, called on units that came out of an
/// `eden-locale` table lookup (plus `%num%` digits). So no other
/// code, in this crate or outside it, can turn runtime units (a wire string,
/// a typed name) into a markup-parsed template.
///
/// ```compile_fail
/// let t = eden_client::ui_strings::TableText(std::sync::Arc::from([0x41u16].as_slice));
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct TableText(Arc<[u16]>);

impl TableText {
    /// Mints one. Called only in [`finish`]; a source-grep test holds that.
    fn from_lookup(units: Vec<u16>) -> Self {
        Self(Arc::from(units))
    }

    /// The units, for `ui_art::rich_text`.
    pub(crate) fn units(&self) -> &[u16] {
        &self.0
    }
}

impl std::fmt::Debug for TableText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TableText { .. }")
    }
}

/// One result, tagged with the language epoch it was resolved under.
#[derive(Clone, Debug)]
pub struct Landed {
    /// What was asked for.
    pub key: StringKey,
    /// [`StringService::epoch`] when it was asked for.
    pub epoch: u32,
    /// The text, or why there is none.
    pub result: Result<Arc<UiText>, StringError>,
}

/// Why [`StringService::open`] could not start.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StringServiceError {
    /// The game executable would not read or parse.
    #[error("Gw.exe: {0}")]
    Exe(String),
    /// The file-id table was not located by its anchor, or is not shaped like it.
    #[error("Gw.exe: s_fileId not found by anchor, or not shaped like it")]
    BadFileIdTable,
    /// The archive would not open. The message is Eden's.
    #[error("Gw.dat: {0}")]
    Archive(String),
    /// The worker thread would not start.
    #[error("the string worker would not start: {0}")]
    Thread(String),
}

/// Results the worker keeps, per `(language, key)`, before the oldest go.
/// A bound, not a measured working set: a screen shows a few hundred strings.
/// A `Wire` result is never cached (no resolved wire text is kept
/// after it is sent).
pub const CACHE_CAP: usize = 4096;

/// [`WireText`]s the service keeps before the oldest is released for its
/// owner: eight chat logs' worth (`CHAT_LOG_SIZE` `0x200`).
/// A bound on the retention, not a working set; owners release first.
pub const MAX_WIRES: usize = 0x1000;

/// The async resolver. See the module docs.
pub struct StringService {
    jobs: Option<Sender<Job>>,
    replies: Option<Receiver<Reply>>,
    mode: Mode,
    language: Language,
    epoch: u32,
    /// Shared with the worker so it skips jobs a language switch superseded.
    current: Arc<AtomicU32>,
    languages: Vec<Language>,
    in_flight: HashSet<StringKey>,
    ready: VecDeque<Landed>,
    /// Wire strings from `submit_wire` to `release` (the retention line).
    wires: HashMap<WireHandle, WireText>,
    /// `wires`' handles, oldest first, for [`MAX_WIRES`].
    wire_order: VecDeque<WireHandle>,
    next_wire: u64,
    /// The skill tables [`StringKey::Description`] keys are built from.
    skills: crate::skill::SkillData,
    /// GWToolbox's Obfuscator swaps, applied to a wire string
    /// as it is asked for (`crate::qol::hide_names`).
    name_rewrite: Option<Arc<crate::qol::hide_names::Rewrite>>,
    /// The `@Name` colours every job parses with
    /// ([`StringService::set_palette`]).
    palette: eden_text::markup::Palette,
    /// Keys asked for in a named language
    /// ([`StringService::request_in`]) and not yet landed, and those landed
    /// for [`StringService::poll_in`].
    pinned_in_flight: HashSet<(Language, StringKey)>,
    pinned_ready: VecDeque<(Language, Landed)>,
}

/// What the worker sends back: the result, its job's language, and whether
/// the job named that language ([`StringService::request_in`]).
type Reply = (Landed, Language, bool);

impl std::fmt::Debug for StringService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StringService")
            .field("mode", &self.mode)
            .field("language", &self.language)
            .field("epoch", &self.epoch)
            .field("in_flight", &self.in_flight.len())
            .field("wires", &self.wires.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Running,
    Unavailable,
    Stopped,
}

impl StringService {
    /// Locates the file-id table in `game_exe` by anchor, opens `game_dat` and starts the
    /// worker.
    ///
    /// # Errors
    ///
    /// See [`StringServiceError`]. A caller that gets one runs
    /// [`StringService::unavailable`] instead, so the screen shows digits.
    pub fn open(
        game_dat: &Path,
        game_exe: &Path,
        language: Language,
    ) -> Result<Self, StringServiceError> {
        let source = LegacyArchiveSource::open(game_dat)
            .map_err(|e| StringServiceError::Archive(e.to_string()))?;
        Self::open_source(Arc::new(source), game_exe, language)
    }

    /// [`Self::open`] over any game-data source (Eden's
    /// container, then the archive: `crate::setup::profile::game_source`).
    ///
    /// # Errors
    ///
    /// As [`Self::open`], minus the archive's open.
    pub fn open_source(
        source: Arc<dyn eden_store::AssetSource>,
        game_exe: &Path,
        language: Language,
    ) -> Result<Self, StringServiceError> {
        let FileIdTable { rows, columns } = file_id_rows_of(game_exe)?;
        let languages = rows
            .iter()
            .zip(0u8..)
            .filter(|(row, _)| row.is_some())
            .map(|(_, l)| Language(l))
            .collect();
        let files = ArchiveFiles { source, rows };
        let strings_per_file = files.strings_per_file(language)?;
        Self::spawn(files, strings_per_file, columns, language, languages)
    }

    /// No archive: every request fails with [`StringError::NoTable`], once
    /// (the visible diagnostic: the id's digits).
    pub fn unavailable() -> Self {
        Self::idle(Mode::Unavailable, Language::ENGLISH)
    }

    fn idle(mode: Mode, language: Language) -> Self {
        Self {
            jobs: None,
            replies: None,
            mode,
            language,
            epoch: 0,
            current: Arc::new(AtomicU32::new(0)),
            languages: Vec::new(),
            in_flight: HashSet::new(),
            ready: VecDeque::new(),
            wires: HashMap::new(),
            wire_order: VecDeque::new(),
            next_wire: 0,
            skills: crate::skill::SkillData::empty(),
            name_rewrite: None,
            palette: eden_text::markup::Palette::CLIENT,
            pinned_in_flight: HashSet::new(),
            pinned_ready: VecDeque::new(),
        }
    }

    /// Starts a worker over `files`.
    pub(crate) fn spawn<F: TextFiles>(
        files: F,
        strings_per_file: u32,
        files_per_language: u32,
        language: Language,
        languages: Vec<Language>,
    ) -> Result<Self, StringServiceError> {
        let mut service = Self::idle(Mode::Running, language);
        service.languages = languages;
        let (jobs, job_rx) = channel::<Job>();
        let (reply_tx, replies) = channel::<Reply>();
        let current = Arc::clone(&service.current);
        std::thread::Builder::new()
            .name("ui-strings".into())
            .spawn(move || {
                let mut resolver = Resolver::new(files, strings_per_file, files_per_language);
                while let Ok(job) = job_rx.recv() {
                    // Superseding is dropping (`map_load.rs`): a job from an
                    // older epoch is skipped, not resolved.
                    if job.epoch != current.load(Ordering::Acquire) {
                        continue;
                    }
                    // A new epoch clears the result cache (`set_language`).
                    if resolver.epoch != Some(job.epoch) {
                        resolver.epoch = Some(job.epoch);
                        resolver.cache.clear();
                        resolver.order.clear();
                    }
                    if let Some(skills) = &job.skills {
                        resolver.skills = skills.clone();
                    }
                    if resolver.palette != job.palette {
                        resolver.palette = job.palette;
                        resolver.cache.clear();
                        resolver.order.clear();
                    }
                    let result = match &job.wire {
                        Some(wire) => resolver.resolve_wire(job.language, wire).map(Arc::new),
                        None => resolver.resolve(job.language, job.key),
                    };
                    let landed = Landed {
                        key: job.key,
                        epoch: job.epoch,
                        result,
                    };
                    if reply_tx.send((landed, job.language, job.pinned)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| StringServiceError::Thread(e.to_string()))?;
        service.jobs = Some(jobs);
        service.replies = Some(replies);
        Ok(service)
    }

    /// Queues `key` under the current language. A key already in flight is
    /// not queued twice. A [`StringKey::Wire`] key resolves the text kept
    /// under its handle; a released (or never issued) handle is ignored.
    pub fn request(&mut self, key: StringKey) {
        // A key mapped to a client string goes to the worker (its file).
        let mapped = self.mode == Mode::Running && client_id_of(key).is_some();
        if !mapped && let Some(resolved) = eden_resolved(key, self.language) {
            if self.in_flight.insert(key) {
                self.ready
                    .push_back(self.landed(key, Ok(plain_text(&resolved))));
            }
            return;
        }
        let Ok(wire) = self.wire_of(key) else {
            return;
        };
        let skills = matches!(key, StringKey::Description(_)).then(|| self.skills.clone());
        if !self.in_flight.insert(key) {
            return;
        }
        let failure = match self.mode {
            Mode::Unavailable => Some(StringError::NoTable),
            Mode::Stopped => Some(StringError::ServiceStopped),
            Mode::Running => {
                let job = Job {
                    key,
                    language: self.language,
                    epoch: self.epoch,
                    wire,
                    skills,
                    palette: self.palette,
                    pinned: false,
                };
                let sent = self.jobs.as_ref().is_some_and(|j| j.send(job).is_ok());
                (!sent).then_some(StringError::ServiceStopped)
            }
        };
        if let Some(error) = failure {
            self.ready.push_back(self.landed(key, Err(error)));
        }
    }

    /// The text a [`StringKey::Wire`] key resolves, rewritten; `None`
    /// for every other key, an error for a handle that is not kept.
    fn wire_of(&self, key: StringKey) -> Result<Option<WireText>, ()> {
        match key {
            StringKey::Wire(handle) => self
                .wires
                .get(&handle)
                .map(|text| Some(self.rewritten(text)))
                .ok_or(()),
            _ => Ok(None),
        }
    }

    /// `key`'s result under the current epoch.
    fn landed(&self, key: StringKey, result: Result<Arc<UiText>, StringError>) -> Landed {
        Landed {
            key,
            epoch: self.epoch,
            result,
        }
    }

    /// Queues `key` in `language` whatever the current
    /// one (GWToolbox's `EncString::language(English)`); its result comes
    /// from [`StringService::poll_in`], never from [`StringService::poll`],
    /// so the current-language path is unchanged. The worker caches it per
    /// `(language, key)` and drops it at a new epoch, as every result.
    /// `false`, and nothing queued, when the file-id table has no row for
    /// `language` (or no service runs): the caller falls back to the
    /// current language. A key already in flight in that
    /// language is not queued twice. A [`StringKey::Wire`] key
    /// resolves the text kept under its handle in `language` too (the String
    /// Decoder's "Decode as language"); a released handle is refused.
    pub fn request_in(&mut self, key: StringKey, language: Language) -> bool {
        if self.mode != Mode::Running || !self.languages.contains(&language) {
            return false;
        }
        let Ok(wire) = self.wire_of(key) else {
            return false;
        };
        if !self.pinned_in_flight.insert((language, key)) {
            return true;
        }
        if client_id_of(key).is_none()
            && let Some(resolved) = eden_resolved(key, language)
        {
            self.pinned_in_flight.remove(&(language, key));
            let landed = self.landed(key, Ok(plain_text(&resolved)));
            self.pinned_ready.push_back((language, landed));
            return true;
        }
        let skills = matches!(key, StringKey::Description(_)).then(|| self.skills.clone());
        let job = Job {
            key,
            language,
            epoch: self.epoch,
            wire,
            skills,
            palette: self.palette,
            pinned: true,
        };
        if self.jobs.as_ref().is_none_or(|j| j.send(job).is_err()) {
            self.pinned_in_flight.remove(&(language, key));
            let landed = self.landed(key, Err(StringError::ServiceStopped));
            self.pinned_ready.push_back((language, landed));
        }
        true
    }

    /// The [`StringService::request_in`] results [`StringService::poll`]
    /// has taken off the worker that `wanted` takes (its language and key),
    /// each with its language (current epoch only); the rest stay for their
    /// own asker (`/tp`'s names and `/pref`'s labels share it).
    pub fn poll_in(
        &mut self,
        wanted: impl Fn(Language, StringKey) -> bool,
    ) -> Vec<(Language, Landed)> {
        let (taken, kept): (VecDeque<_>, VecDeque<_>) = self
            .pinned_ready
            .drain(..)
            .partition(|(language, landed)| wanted(*language, landed.key));
        self.pinned_ready = kept;
        taken.into_iter().collect()
    }

    /// Keeps `text` under a new handle until [`StringService::release`].
    /// Nothing resolves until the handle is asked for
    /// ([`StringService::request`] with [`StringKey::Wire`]), so a line no
    /// control shows costs no decode. Past [`MAX_WIRES`] the oldest kept text
    /// is dropped, as a release would.
    pub fn submit_wire(&mut self, text: WireText) -> WireHandle {
        let handle = WireHandle(self.next_wire);
        self.next_wire = self.next_wire.wrapping_add(1);
        if self.wires.len() >= MAX_WIRES
            && let Some(oldest) = self.wire_order.pop_front()
        {
            self.forget(oldest);
        }
        self.wires.insert(handle, text);
        self.wire_order.push_back(handle);
        handle
    }

    /// The owner dropped the row: the text and any result in flight for it
    /// go (the retention line ends here).
    pub fn release(&mut self, handle: WireHandle) {
        self.wire_order.retain(|&h| h != handle);
        self.forget(handle);
    }

    /// Wire strings kept: from `submit_wire` to `release`.
    pub fn wires(&self) -> usize {
        self.wires.len()
    }

    fn forget(&mut self, handle: WireHandle) {
        self.wires.remove(&handle);
        let key = StringKey::Wire(handle);
        self.in_flight.remove(&key);
        self.ready.retain(|l| l.key != key);
    }

    /// Changes the language: the epoch moves on, and results in flight under
    /// the old one are dropped. Every key must be asked for again
    /// (`eden-ui`'s `Strings::invalidate_all`).
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.next_epoch();
    }

    /// The `@Name` colours (GWToolbox's `chat_token_colors`,
    /// `crate::qol::chat_colours`) every string asked for from now on parses
    /// with; a string already landed keeps its colours until asked again
    /// (as GWToolbox's hook, which runs at decode). The worker drops its
    /// cache on a new palette.
    pub fn set_palette(&mut self, palette: eden_text::markup::Palette) {
        self.palette = palette;
    }

    /// The palette jobs parse with.
    #[must_use]
    pub const fn palette(&self) -> eden_text::markup::Palette {
        self.palette
    }

    /// The skill tables [`StringKey::Description`] keys describe from
    /// (`crate::skill::SkillData::from_exe`, the same exe as the file-id table).
    /// Like a language switch: the epoch moves on and every key must be asked
    /// for again. Until called, every description is [`StringError::NoSkill`].
    pub fn set_skills(&mut self, skills: crate::skill::SkillData) {
        // The same exe's tables name the items (runes,
        // inscriptions) wherever a name is composed.
        crate::inventory::naming::set_tables(skills.clone());
        self.skills = skills;
        self.next_epoch();
    }

    /// The Obfuscator's swaps for every wire string asked for
    /// from now on (`None`: off). A string already resolved keeps its
    /// text until [`Self::refetch`].
    pub fn set_name_rewrite(&mut self, rewrite: Option<Arc<crate::qol::hide_names::Rewrite>>) {
        self.name_rewrite = rewrite;
    }

    /// `text` through the swaps, if any apply.
    fn rewritten(&self, text: &WireText) -> WireText {
        self.name_rewrite
            .as_ref()
            .and_then(|r| r.apply(text.units()))
            .map_or_else(|| text.clone(), WireText::from_wire)
    }

    /// Every key must be asked for again, as at a language switch (pair it
    /// with `eden-ui`'s `Strings::invalidate_all` at the new epoch).
    pub fn refetch(&mut self) {
        self.next_epoch();
    }

    /// Supersedes every result in flight and the worker's cache.
    fn next_epoch(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.current.store(self.epoch, Ordering::Release);
        self.in_flight.clear();
        self.ready.clear();
        self.pinned_in_flight.clear();
        self.pinned_ready.clear();
    }

    /// The current language.
    pub fn language(&self) -> Language {
        self.language
    }

    /// The language epoch every [`Landed`] is tagged with.
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Keys asked for under the current epoch that have not come back from
    /// [`StringService::poll`] yet. `0` means nothing is outstanding.
    pub fn in_flight(&self) -> usize {
        self.in_flight.len()
    }

    /// The languages the file-id table populates, in slot order; empty when
    /// [`StringService::unavailable`].
    pub fn languages(&self) -> &[Language] {
        &self.languages
    }

    /// The next populated language after the current one, wrapping; the
    /// current one when fewer than two are populated. For a dev key.
    pub fn next_language(&self) -> Language {
        let at = self.languages.iter().position(|&l| l == self.language);
        let next = at.map_or(0, |i| i.saturating_add(1));
        self.languages
            .get(next)
            .or_else(|| self.languages.first())
            .copied()
            .unwrap_or(self.language)
    }

    /// Every result that has arrived, without waiting. Results from an older
    /// epoch are dropped here. If the worker died, every key still in flight
    /// comes back [`StringError::ServiceStopped`], once, and later requests fail the
    /// same way.
    pub fn poll(&mut self) -> Vec<Landed> {
        let mut out: Vec<Landed> = self.ready.drain(..).collect();
        let mut lost = false;
        if let Some(replies) = &self.replies {
            loop {
                match replies.try_recv() {
                    // A named-language result waits for
                    // `poll_in`.
                    Ok((landed, language, true)) => {
                        if landed.epoch == self.epoch
                            && self.pinned_in_flight.remove(&(language, landed.key))
                        {
                            self.pinned_ready.push_back((language, landed));
                        }
                    }
                    Ok((landed, _, false)) => {
                        if landed.epoch == self.epoch && self.in_flight.contains(&landed.key) {
                            out.push(landed);
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        lost = true;
                        break;
                    }
                }
            }
        }
        if lost {
            self.mode = Mode::Stopped;
            self.jobs = None;
            self.replies = None;
            let answered: HashSet<StringKey> = out.iter().map(|l| l.key).collect();
            let epoch = self.epoch;
            for (language, key) in std::mem::take(&mut self.pinned_in_flight) {
                self.pinned_ready.push_back((
                    language,
                    Landed {
                        key,
                        epoch,
                        result: Err(StringError::ServiceStopped),
                    },
                ));
            }
            out.extend(
                self.in_flight
                    .iter()
                    .filter(|k| !answered.contains(k))
                    .map(|&key| Landed {
                        key,
                        epoch,
                        result: Err(StringError::ServiceStopped),
                    }),
            );
        }
        for landed in &out {
            self.in_flight.remove(&landed.key);
        }
        out
    }
}

/// `text` as a resolved string of one authored run.
fn plain_text(text: &str) -> Arc<UiText> {
    Arc::new(UiText::from_rich(RichText::from_text(text)))
}

/// One request to the worker.
#[derive(Clone, Debug)]
struct Job {
    key: StringKey,
    language: Language,
    epoch: u32,
    /// A [`StringKey::Wire`] key's text.
    wire: Option<WireText>,
    /// A [`StringKey::Description`] key's tables (an `Arc`, not a copy).
    skills: Option<crate::skill::SkillData>,
    /// The `@Name` colours its markup parses with.
    palette: eden_text::markup::Palette,
    /// Asked in a named language
    /// ([`StringService::request_in`]): its result goes to
    /// [`StringService::poll_in`].
    pinned: bool,
}

/// How long a text file whose fetch failed is left alone before the next
/// try, which can hold the worker for as long as the source keeps trying.
/// Eden's number.
pub const FETCH_RETRY: std::time::Duration = std::time::Duration::from_secs(10);

/// A text file the source has but could not hand over now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NotServed;

/// Where the worker gets one decompressed text file. `Ok(None)`: there is
/// none (a NULL file-id row, or no such file).
pub(crate) trait TextFiles: Send + 'static {
    fn file(&self, language: Language, file_index: u32) -> Result<Option<Vec<u8>>, NotServed>;
}

/// The retail source: the file-id table's rows over the archive.
pub(crate) struct ArchiveFiles {
    source: Arc<dyn eden_store::AssetSource>,
    /// Per language slot, the row's file ids (`FileIdTable::columns` of them),
    /// or `None` for a NULL row.
    rows: Vec<Option<Vec<u32>>>,
}

impl ArchiveFiles {
    pub(crate) const fn new(
        source: Arc<dyn eden_store::AssetSource>,
        rows: Vec<Option<Vec<u32>>>,
    ) -> Self {
        Self { source, rows }
    }

    /// The strings-per-file count, read from the archive: the record count the
    /// first text file walks to (`language`'s, else the first populated
    /// row's). The format carries no count and Eden keeps none.
    pub(crate) fn strings_per_file(&self, language: Language) -> Result<u32, StringServiceError> {
        let first_populated = self
            .rows
            .iter()
            .zip(0u8..)
            .find(|(row, _)| row.is_some())
            .map(|(_, l)| Language(l));
        [Some(language), first_populated]
            .into_iter()
            .flatten()
            .find_map(|l| self.file(l, 0).ok().flatten())
            .and_then(|bytes| eden_locale::TextFile::count_records(&bytes))
            .filter(|&n| n > 0)
            .ok_or_else(|| {
                StringServiceError::Archive("text file 0 does not walk to a record count".into())
            })
    }
}

impl TextFiles for ArchiveFiles {
    fn file(&self, language: Language, file_index: u32) -> Result<Option<Vec<u8>>, NotServed> {
        let row = self.rows.get(usize::from(language.0));
        let file_id = usize::try_from(file_index)
            .ok()
            .and_then(|at| row?.as_ref()?.get(at).copied());
        let Some(file_id) = file_id else {
            return Ok(None);
        };
        match crate::geometry::fetch(&*self.source, file_id) {
            Ok(bytes) => Ok(Some(bytes.to_vec())),
            Err(eden_store::StoreError::NotFound { .. }) => Ok(None),
            Err(_) => Err(NotServed),
        }
    }
}

/// The table's name, as `eden-exedata` looks it up.
const FILE_ID_SEARCH_NAME: &str = "s_fileId";
/// Rows: the language slots.
const FILE_ID_TABLE_ROWS: usize = Language::SLOTS as usize;
/// The most files a language can have: a text file's trailer carries its
/// index in one byte, so a wider row could not be
/// addressed by the files it names.
const MAX_FILES_PER_LANGUAGE: usize = 256;
/// One `wchar_t const*` in the executable's table.
const POINTER_BYTES: usize = 4;
/// What each pointer targets: a `wchar_t[4]` path, `{w0, w1, 0, 0}`.
const PATH_BYTES: u32 = 8;

/// The file-id table's populated rows, and the files per language its stride says.
///
/// **The column count is read, not assumed.** It is the row stride in pointers,
/// which differs between builds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct FileIdTable {
    /// Per language slot: the row's file ids, or `None` for a NULL row.
    pub(crate) rows: Vec<Option<Vec<u32>>>,
    /// Pointers per row: the language's file count, and so its id space is
    /// `columns * strings_per_file`.
    pub(crate) columns: u32,
}

/// The file-id table located by anchor plus shape (count 18, a stride of whole
/// pointers), each row's pointers read as the two-unit file-id paths they name.
/// See [`file_id_table`] for the shape rules.
pub(crate) fn file_id_rows_of(game_exe: &Path) -> Result<FileIdTable, StringServiceError> {
    let program = eden_exedata::program::open(game_exe)
        .map_err(|e| StringServiceError::Exe(e.to_string()))?;
    let found = program.find_with(FILE_ID_SEARCH_NAME, FILE_ID_FIND);
    file_id_rows(program.image(), found)
}

/// Pointers per row are followed: one relocation each.
const FILE_ID_FIND: FindOptions = FindOptions {
    allow_relocations: true,
};

/// [`file_id_rows_of`] over the program's image and the table's locate.
fn file_id_rows(
    image: &PeImage<'_>,
    found: Result<idiom::ConstTable<'_>, idiom::IdiomError>,
) -> Result<FileIdTable, StringServiceError> {
    let found = found.map_err(|_| StringServiceError::BadFileIdTable)?;
    file_id_table(found.count, found.stride, found.bytes, |p| {
        image.read_va(u64::from(p), PATH_BYTES).ok()
    })
}

/// The shape check and the row walk over an already-located file-id table.
///
/// `path_at` reads the 8 bytes a pointer targets. Refused as
/// [`StringServiceError::BadFileIdTable`]: a count other than 18; a stride that is
/// zero, not whole pointers, or wider than [`MAX_FILES_PER_LANGUAGE`]; bytes
/// that are not `count * stride`; a row partly NULL or naming something that
/// is not a path; and a table with no populated row.
pub(crate) fn file_id_table<'a>(
    count: u32,
    stride: u32,
    bytes: &[u8],
    path_at: impl Fn(u32) -> Option<&'a [u8]>,
) -> Result<FileIdTable, StringServiceError> {
    let stride = usize::try_from(stride).map_err(|_| StringServiceError::BadFileIdTable)?;
    let columns = stride.checked_div(POINTER_BYTES).unwrap_or(0);
    if usize::try_from(count).ok() != Some(FILE_ID_TABLE_ROWS)
        || !stride.is_multiple_of(POINTER_BYTES)
        || !(1..=MAX_FILES_PER_LANGUAGE).contains(&columns)
        || Some(bytes.len()) != FILE_ID_TABLE_ROWS.checked_mul(stride)
    {
        return Err(StringServiceError::BadFileIdTable);
    }
    let mut rows = Vec::with_capacity(FILE_ID_TABLE_ROWS);
    for row in bytes.chunks_exact(stride) {
        let pointers: Vec<u32> = row
            .as_chunks::<POINTER_BYTES>()
            .0
            .iter()
            .filter_map(|p| p.first_chunk::<4>().map(|b| u32::from_le_bytes(*b)))
            .collect();
        if pointers.iter().all(|&p| p == 0) {
            rows.push(None);
            continue;
        }
        let ids = pointers
            .iter()
            .map(|&p| path_file_id(path_at(p)?))
            .collect::<Option<Vec<u32>>>()
            .ok_or(StringServiceError::BadFileIdTable)?;
        rows.push(Some(ids));
    }
    if rows.iter().all(Option::is_none) {
        return Err(StringServiceError::BadFileIdTable);
    }
    let columns = u32::try_from(columns).map_err(|_| StringServiceError::BadFileIdTable)?;
    Ok(FileIdTable { rows, columns })
}

/// `fileId = (w0 - 0x100) + (w1 - 0x100) * 0xFF00 + 1` over `{w0, w1, 0, 0}`.
fn path_file_id(path: &[u8]) -> Option<u32> {
    let unit = |at: usize| -> Option<u32> {
        let b = path.get(at..at.checked_add(2)?)?.first_chunk::<2>()?;
        Some(u32::from(u16::from_le_bytes(*b)))
    };
    let (w0, w1, w2, w3) = (unit(0)?, unit(2)?, unit(4)?, unit(6)?);
    if w2 != 0 || w3 != 0 {
        return None;
    }
    w0.checked_sub(0x100)?
        .checked_add(w1.checked_sub(0x100)?.checked_mul(0xFF00)?)?
        .checked_add(1)
}

/// The worker's state: loaded tables and the bounded result cache.
struct Resolver<F> {
    files: F,
    strings_per_file: u32,
    files_per_language: u32,
    tables: HashMap<Language, TextTable>,
    /// Files that are missing or do not parse; not retried (as the client
    /// does).
    dead: HashSet<(Language, u32)>,
    /// When each file whose fetch failed was last tried ([`FETCH_RETRY`]).
    not_served: HashMap<(Language, u32), std::time::Instant>,
    cache: HashMap<(Language, StringKey), Arc<UiText>>,
    order: VecDeque<(Language, StringKey)>,
    /// The epoch the cache belongs to; a new one clears it.
    epoch: Option<u32>,
    /// The tables the last description job carried.
    skills: crate::skill::SkillData,
    /// The `@Name` colours the last job carried; a new one
    /// clears the cache, so text parsed from then on takes it.
    palette: eden_text::markup::Palette,
}

impl<F: TextFiles> Resolver<F> {
    fn new(files: F, strings_per_file: u32, files_per_language: u32) -> Self {
        Self {
            files,
            strings_per_file,
            files_per_language,
            tables: HashMap::new(),
            dead: HashSet::new(),
            not_served: HashMap::new(),
            cache: HashMap::new(),
            order: VecDeque::new(),
            epoch: None,
            skills: crate::skill::SkillData::empty(),
            palette: eden_text::markup::Palette::CLIENT,
        }
    }

    fn resolve(&mut self, language: Language, key: StringKey) -> Result<Arc<UiText>, StringError> {
        if let Some(hit) = self.cache.get(&(language, key)) {
            return Ok(Arc::clone(hit));
        }
        let text = Arc::new(self.resolve_uncached(language, key)?);
        if self.order.len() >= CACHE_CAP
            && let Some(oldest) = self.order.pop_front()
        {
            self.cache.remove(&oldest);
        }
        self.order.push_back((language, key));
        self.cache.insert((language, key), Arc::clone(&text));
        Ok(text)
    }

    #[allow(clippy::too_many_lines, reason = "one arm per string kind")]
    fn resolve_uncached(
        &mut self,
        language: Language,
        key: StringKey,
    ) -> Result<UiText, StringError> {
        let (id, mut params, inner) = match key {
            StringKey::Clock { label, seconds } => {
                return self.resolve_clock(language, label, seconds);
            }
            // Resolved with its text by `resolve_wire`; the key alone has none.
            StringKey::Wire(_) => return Err(StringError::Malformed),
            StringKey::Description(description) => {
                return self.resolve_description(language, description);
            }
            StringKey::Eden { .. } | StringKey::EdenDecimal { .. } | StringKey::EdenArgs { .. } => {
                // The client's own string where one is mapped; Eden's
                // text when the file lacks it (any failure).
                if let Some(id) = client_id_of(key)
                    && let Ok(text) = self.resolve_uncached(language, StringKey::Id(id))
                {
                    return Ok(text);
                }
                let resolved = eden_resolved(key, language).unwrap_or_default();
                return Ok(UiText::from_rich(RichText::from_text(&resolved)));
            }
            StringKey::EdenIds { text, nums, ids } => {
                let mut words = [String::new(), String::new()];
                for (word, id) in words.iter_mut().zip(ids) {
                    if let Some(id) = id
                        && let Ok(inner) = self.resolve_uncached(language, StringKey::Id(id))
                    {
                        *word = run_text(inner.rich());
                    }
                }
                let words = [words[0].as_str(), words[1].as_str()];
                let resolved = crate::eden_text::resolve_words(text, nums, words, language);
                return Ok(UiText::from_rich(RichText::from_text(&resolved)));
            }
            StringKey::Id(id) | StringKey::Plain(id) => (id, Vec::new(), &[][..]),
            StringKey::Joined { ids, count } => {
                let used = ids
                    .get(..usize::from(count))
                    .ok_or(StringError::Malformed)?;
                return self.resolve_joined(language, used);
            }
            StringKey::Warned { id, strs, warned } => {
                return self.resolve_warned(language, id, strs, warned);
            }
            StringKey::NestedPair {
                id,
                inner,
                inner_strs,
                tail,
            } => {
                self.check_all(language, [inner, inner_strs[0], inner_strs[1], tail])?;
                let params = str_pair(
                    lone(inner, nested_params(&inner_strs)),
                    lone(tail, Vec::new()),
                );
                (id, params, &[][..])
            }
            StringKey::HeroPick {
                id,
                tag,
                abbrs,
                abbr_count,
                level,
                name,
            } => {
                let used = abbrs
                    .get(..usize::from(abbr_count))
                    .ok_or(StringError::Malformed)?;
                self.check_all(
                    language,
                    [tag, name].into_iter().chain(used.iter().copied()),
                )?;
                let mut tag_params = nested_params(used);
                tag_params.push(Param::Number {
                    slot: 1,
                    value: level,
                });
                let params = str_pair(lone(tag, tag_params), lone(name, Vec::new()));
                (id, params, &[][..])
            }
            StringKey::DistrictEntry {
                id,
                region,
                pair,
                tail,
                num,
            } => {
                let pair_ids = pair.map_or([None, None], |[t, l]| [Some(t), Some(l)]);
                let used = [Some(region), pair_ids[0], pair_ids[1], Some(tail)];
                self.check_all(language, used.into_iter().flatten())?;
                let first = match pair {
                    Some([template, name]) => lone(template, nested_params(&[region, name])),
                    None => lone(region, Vec::new()),
                };
                let tail_params =
                    num.map_or_else(Vec::new, |value| vec![Param::Number { slot: 1, value }]);
                let params = str_pair(first, lone(tail, tail_params));
                (id, params, &[][..])
            }
            StringKey::Gold {
                outer,
                amount,
                platinum,
            } => {
                let (template, nums) = gold::coded(amount, platinum);
                let params: Vec<Param> = nums
                    .into_iter()
                    .zip(1u8..)
                    .map(|(value, slot)| Param::Number { slot, value })
                    .collect();
                match outer {
                    None => (template, params, &[][..]),
                    Some(outer) => {
                        let inner = Param::Segment {
                            slot: FIRST_STR_SLOT,
                            inner: lone(template, params),
                        };
                        (outer, vec![inner], gold::ids(template))
                    }
                }
            }
            StringKey::Numbered { id, nums, count } => {
                let used = nums
                    .get(..usize::from(count))
                    .ok_or(StringError::Malformed)?;
                let params = used
                    .iter()
                    .zip(1u8..)
                    .map(|(&value, slot)| Param::Number { slot, value })
                    .collect();
                (id, params, &[][..])
            }
            StringKey::Nested {
                id,
                ref strs,
                count,
            } => {
                let used = strs
                    .get(..usize::from(count))
                    .ok_or(StringError::Malformed)?;
                (id, nested_params(used), used)
            }
            StringKey::NestedNumbered {
                id,
                ref strs,
                count,
                num,
            } => {
                let used = strs
                    .get(..usize::from(count))
                    .ok_or(StringError::Malformed)?;
                let mut params = nested_params(used);
                params.push(Param::Number {
                    slot: 1,
                    value: num,
                });
                (id, params, used)
            }
        };
        // Every `%strN%` nothing fills becomes a slot for `eden-ui`:
        // a marker here, `RunContent::Slot` in `finish`.
        for (slot, mark) in (FIRST_STR_SLOT..).zip(STR_SLOT_MARK..).take(MAX_NESTED) {
            if !params.iter().any(|p| param_slot(p) == slot) {
                params.push(Param::Literal {
                    slot,
                    text: vec![mark],
                });
            }
        }
        // The outer id's file and every inner id's, each with its own kind of
        // failure: an inner id fails the whole key.
        self.check_all(language, std::iter::once(id).chain(inner.iter().copied()))?;
        let plain = matches!(key, StringKey::Plain(_));
        self.finished(language, &lone(id, params), false, plain)
    }

    /// A [`StringKey::Description`]: the tree from `crate::skill`'s one
    /// assembler, every id it names loaded and checked, substituted, and
    /// finished as authored text: its coded runs (the client's colour
    /// literals, Eden's digits) join the table text, so their markup is
    /// honoured. Cached like any authored key.
    fn resolve_description(
        &mut self,
        language: Language,
        key: crate::skill::DescriptionKey,
    ) -> Result<UiText, StringError> {
        let string = key.encode(&self.skills).map_err(|_| StringError::NoSkill)?;
        let mut ids = Vec::new();
        coded_ids(&string, &mut ids);
        for (id, security) in ids {
            self.check_secured(language, id, security)?;
        }
        self.finished(language, &string, false, false)
    }

    /// A [`StringKey::Wire`] string: the coded's grammar
    /// (`eden_text::parse`, with its depth cap), every id it names loaded and
    /// checked (an id fails the whole string with its kind), then
    /// substituted, and its wire runs made slots (`finish`). Not cached.
    fn resolve_wire(&mut self, language: Language, wire: &WireText) -> Result<UiText, StringError> {
        let bytes: Vec<u8> = wire.units().iter().flat_map(|u| u.to_le_bytes()).collect();
        let string = eden_text::parse(&bytes).map_err(|_| StringError::Malformed)?;
        let mut ids = Vec::new();
        coded_ids(&string, &mut ids);
        // A server string may name an encrypted id with its key (assumed: NPC
        // names `86`, dialog text `126`/`128`): decrypted in `substitute`.
        for (id, security) in ids {
            self.check_secured(language, id, security)?;
        }
        self.finished(language, &string, true, false)
    }

    /// A [`StringKey::Clock`]: `[label, " "]` then `0x46a` with `%02i`
    /// minutes and seconds (`t / 60`, `t % 60`). Every unit
    /// is a table template or Eden's own; no `%strN%` becomes a slot.
    fn resolve_clock(
        &mut self,
        language: Language,
        label: Option<u32>,
        seconds: u32,
    ) -> Result<UiText, StringError> {
        let digits = |v: u32| format!("{v:02}").encode_utf16().collect::<Vec<u16>>();
        let mut pieces = Vec::new();
        if let Some(label) = label {
            self.check(language, label)?;
            pieces.push(coded(label, Vec::new()));
            pieces.push(Piece::Literal(vec![u16::from(b' ')]));
        }
        self.check(language, CLOCK_ID)?;
        pieces.push(coded(
            CLOCK_ID,
            vec![
                Param::Literal {
                    slot: FIRST_STR_SLOT,
                    text: digits(seconds.checked_div(60).unwrap_or(0)),
                },
                Param::Literal {
                    slot: SECOND_STR_SLOT,
                    text: digits(seconds.checked_rem(60).unwrap_or(0)),
                },
            ],
        ));
        self.finished(language, &CodedString { pieces }, false, false)
    }

    /// A [`StringKey::Warned`]: the inner strings, those `warned` between the
    /// error tags, in the outer string's `%str1%` and `%str2%`.
    fn resolve_warned(
        &mut self,
        language: Language,
        id: Option<u32>,
        strs: [u32; 2],
        warned: [bool; 2],
    ) -> Result<UiText, StringError> {
        let used = if id.is_some() { 2 } else { 1 };
        self.check_all(language, id.into_iter().chain(strs.into_iter().take(used)))?;
        let tag = |t: &str| Piece::Literal(t.encode_utf16().collect());
        let mut inner = strs.into_iter().zip(warned).map(|(id, warned)| {
            let text = coded(id, Vec::new());
            let pieces = if warned {
                vec![tag(ERROR_TAG_OPEN), text, tag(ERROR_TAG_CLOSE)]
            } else {
                vec![text]
            };
            CodedString { pieces }
        });
        let string = match id {
            Some(id) => {
                let params = (FIRST_STR_SLOT..)
                    .zip(inner)
                    .map(|(slot, inner)| Param::Segment { slot, inner })
                    .collect();
                lone(id, params)
            }
            None => inner.next().ok_or(StringError::Malformed)?,
        };
        self.finished(language, &string, false, false)
    }

    /// A [`StringKey::Joined`]: each id's text in turn, every one checked
    /// first (an id fails the whole key). No `%strN%` becomes a slot.
    fn resolve_joined(&mut self, language: Language, ids: &[u32]) -> Result<UiText, StringError> {
        self.check_all(language, ids.iter().copied())?;
        let pieces = ids.iter().map(|&id| coded(id, Vec::new())).collect();
        self.finished(language, &CodedString { pieces }, false, false)
    }

    /// `string` substituted from `language`'s table and finished
    /// ([`finish`]'s `wire` and `plain`).
    fn finished(
        &self,
        language: Language,
        string: &CodedString,
        wire: bool,
        plain: bool,
    ) -> Result<UiText, StringError> {
        let table = self.tables.get(&language).ok_or(StringError::NoTable)?;
        let resolved = substitute(string, table).map_err(|e| match e {
            SubstituteError::MissingTemplate { .. } => StringError::Absent,
            _ => StringError::Malformed,
        })?;
        finish(&resolved, (language, &self.palette), wire, plain)
    }

    /// [`Self::check`] for each of `ids`, the first failure wins.
    fn check_all(
        &mut self,
        language: Language,
        ids: impl IntoIterator<Item = u32>,
    ) -> Result<(), StringError> {
        ids.into_iter().try_for_each(|id| self.check(language, id))
    }

    /// Loads `id`'s file and says whether `id` can be substituted.
    fn check(&mut self, language: Language, id: u32) -> Result<(), StringError> {
        self.check_secured(language, id, None)
    }

    /// [`Self::check`] for a coded piece carrying `security`: a bit-packed
    /// record is ciphertext, which substitution
    /// decrypts with a non-zero field (`eden_locale::TextTable::
    /// template_secured`) and cannot without.
    fn check_secured(
        &mut self,
        language: Language,
        id: u32,
        security: Option<u64>,
    ) -> Result<(), StringError> {
        let keyed = security.is_some_and(|s| s != 0);
        match self.table_for(language, id)?.lookup(id) {
            // Bit-packed is exactly the encrypted set.
            Lookup::Found(record) if !record.is_raw_utf16() && !keyed => {
                Err(StringError::Encrypted)
            }
            Lookup::Found(_) => Ok(()),
            Lookup::Absent => Err(StringError::Absent),
            Lookup::OutOfRange { .. } => Err(StringError::OutOfRange),
            _ => Err(StringError::NoTable),
        }
    }

    /// The language's table with `id`'s file loaded, if it can be.
    fn table_for(&mut self, language: Language, id: u32) -> Result<&TextTable, StringError> {
        let table = match self.tables.entry(language) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => v.insert(
                TextTable::new(self.strings_per_file, self.files_per_language)
                    .map_err(|_| StringError::NoTable)?,
            ),
        };
        if let Lookup::FileNotLoaded { file_index } = table.lookup(id) {
            let file = (language, file_index);
            if self.dead.contains(&file) {
                return Err(StringError::NoTable);
            }
            if self
                .not_served
                .get(&file)
                .is_some_and(|tried| tried.elapsed() < FETCH_RETRY)
            {
                return Err(StringError::NotServed);
            }
            let Ok(bytes) = self.files.file(language, file_index) else {
                self.not_served.insert(file, std::time::Instant::now());
                return Err(StringError::NotServed);
            };
            self.not_served.remove(&file);
            if bytes.is_none_or(|bytes| table.insert(file_index, &bytes).is_err()) {
                self.dead.insert(file);
                return Err(StringError::NoTable);
            }
        }
        Ok(table)
    }
}

/// Every string id `string` names with its security field, nested segments
/// included, in wire order.
/// The parser bounds the depth (`eden_text::MAX_NESTING_DEPTH`) and the
/// count (one id per input unit at most).
fn coded_ids(string: &CodedString, out: &mut Vec<(u32, Option<u64>)>) {
    for piece in &string.pieces {
        let Piece::Coded(coded) = piece else {
            continue;
        };
        out.push((coded.id, coded.security));
        for param in &coded.params {
            if let Param::Segment { inner, .. } = param {
                coded_ids(inner, out);
            }
        }
    }
}

/// The templates of a gold amount's name.
pub mod gold {
    /// `%num1%` gold, under a thousand.
    pub const GOLD: u32 = 0x9c2;
    /// `%num1%` platinum, nothing left over.
    pub const PLATINUM: u32 = 0x9c3;
    /// `%num1%` platinum `%num2%` gold (`platinum` true).
    pub const PLAT_GOLD: u32 = 0x9c4;
    /// The same, the other form (`platinum` false).
    pub const PLAT_GOLD_SHORT: u32 = 0x9c5;
    /// Gold to a platinum.
    pub const PER_PLATINUM: u32 = 1000;

    /// Every template, for [`ids`].
    const ALL: [u32; 4] = [GOLD, PLATINUM, PLAT_GOLD, PLAT_GOLD_SHORT];

    /// The template for `amount`.
    #[must_use]
    pub const fn template(amount: u32, platinum: bool) -> u32 {
        coded(amount, platinum).0
    }

    /// The template and its numbers.
    #[must_use]
    pub const fn coded(amount: u32, platinum: bool) -> (u32, NumList) {
        #[allow(
            clippy::integer_division,
            reason = "whole platinum and the gold left; PER_PLATINUM is a non-zero constant"
        )]
        let (plat, rest) = (amount / PER_PLATINUM, amount % PER_PLATINUM);
        if amount < PER_PLATINUM {
            (GOLD, NumList::one(rest))
        } else if rest == 0 {
            (PLATINUM, NumList::one(plat))
        } else if platinum {
            (PLAT_GOLD, NumList::two(plat, rest))
        } else {
            (PLAT_GOLD_SHORT, NumList::two(plat, rest))
        }
    }

    /// `template` as a one-id slice (the inner id a nested key checks).
    #[must_use]
    pub fn ids(template: u32) -> &'static [u32] {
        ALL.iter()
            .position(|&t| t == template)
            .and_then(|i| ALL.get(i..=i))
            .unwrap_or(&[])
    }

    /// One or two numbers.
    #[derive(Clone, Copy, Debug)]
    pub struct NumList {
        nums: [u32; 2],
        count: usize,
    }

    impl NumList {
        const fn one(a: u32) -> Self {
            Self {
                nums: [a, 0],
                count: 1,
            }
        }

        const fn two(a: u32, b: u32) -> Self {
            Self {
                nums: [a, b],
                count: 2,
            }
        }
    }

    impl IntoIterator for NumList {
        type Item = u32;
        type IntoIter = std::iter::Take<std::array::IntoIter<u32, 2>>;

        fn into_iter(self) -> Self::IntoIter {
            self.nums.into_iter().take(self.count)
        }
    }
}

/// String `id` with `params`, as a piece.
fn coded(id: u32, params: Vec<Param>) -> Piece {
    Piece::Coded(Coded {
        id,
        security: None,
        params,
    })
}

/// String `id` with `params`, alone.
fn lone(id: u32, params: Vec<Param>) -> CodedString {
    CodedString {
        pieces: vec![coded(id, params)],
    }
}

/// `first` as `%str1%` and `second` as `%str2%`.
fn str_pair(first: CodedString, second: CodedString) -> Vec<Param> {
    vec![
        Param::Segment {
            slot: FIRST_STR_SLOT,
            inner: first,
        },
        Param::Segment {
            slot: SECOND_STR_SLOT,
            inner: second,
        },
    ]
}

/// The `%str1%`.. segments of a [`StringKey::Nested`]-style key: each inner
/// table id, parameterless.
fn nested_params(inner: &[u32]) -> Vec<Param> {
    inner
        .iter()
        .zip(FIRST_STR_SLOT..)
        .map(|(&id, slot)| Param::Segment {
            slot,
            inner: lone(id, Vec::new()),
        })
        .collect()
}

/// A parameter's logical slot.
fn param_slot(param: &Param) -> u8 {
    match param {
        Param::Number { slot, .. } | Param::Literal { slot, .. } | Param::Segment { slot, .. } => {
            *slot
        }
    }
}

/// The `%strN%` a unit of an [`Origin::Coded`] run stands for, as a
/// zero-based slot: `Some(N - 1)` for a [`STR_SLOT_MARK`] unit.
fn str_slot(unit: u16) -> Option<u8> {
    let offset = unit.checked_sub(STR_SLOT_MARK)?;
    (usize::from(offset) < MAX_NESTED)
        .then(|| u8::try_from(offset).ok())
        .flatten()
}

/// One piece of a finished string: table units, an unfilled `%strN%`, or
/// (a `Wire` key) one wire run.
enum Finished {
    Units(Vec<u16>),
    Slot(u8),
    Param(Vec<u16>),
}

/// The post-substitution stages, in the client's order: the fixup (`eden_text::fixup`,
/// default gender 0), the blanking rule, then authored runs, with every unfilled `%strN%`
/// as `RunContent::Slot(N - 1)` for `eden-ui` to fill.
///
/// `wire`: a [`StringKey::Wire`] string. Every [`Origin::Coded`] run is then
/// a [`ParamText`] in the next slot, and no unit is read as a `%strN%`
/// marker — so a wire literal holding U+FDD0..U+FDD2 stays text. A slot index
/// is a `u8`: a 257th wire run is [`StringError::Malformed`]. Inside a tag of
/// the table text (`<a=%num1%>`) digits are the tag's value; they cannot be
/// markup. Any other wire run there is a slot no one draws.
///
/// `plain` puts the template behind [`QUOTE`], so no unit of the table text
/// is markup ([`StringKey::Plain`]).
#[allow(clippy::fn_params_excessive_bools)] // two independent resolution modes
fn finish(
    resolved: &Resolved,
    (language, palette): (Language, &eden_text::markup::Palette),
    wire: bool,
    plain: bool,
) -> Result<UiText, StringError> {
    let fixed = eden_text::fixup::fixup(resolved, u32::from(language.0), false)
        .map_err(|_| StringError::Malformed)?;
    if fixed
        .runs
        .iter()
        .flat_map(|r| &r.text)
        .any(|&u| u < 0x20 && u != 0x0A)
    {
        return Err(StringError::Blanked);
    }
    let mut pieces = vec![Finished::Units(Vec::new())];
    let mut in_tag = false;
    for run in &fixed.runs {
        if wire && run.origin == Origin::Coded {
            let digits = in_tag && run.text.iter().all(|u| (0x30..=0x39).contains(u));
            pieces.push(if digits {
                Finished::Units(run.text.clone())
            } else {
                Finished::Param(run.text.clone())
            });
            continue;
        }
        for &unit in &run.text {
            in_tag = unit == 0x3c || (in_tag && unit != 0x3e);
            let slot = match run.origin {
                Origin::Coded => str_slot(unit),
                Origin::Template => None,
            };
            match (slot, pieces.last_mut()) {
                (Some(slot), _) => pieces.push(Finished::Slot(slot)),
                (None, Some(Finished::Units(units))) => units.push(unit),
                (None, _) => pieces.push(Finished::Units(vec![unit])),
            }
        }
    }
    // The one place table units become a `TableText` (a source-grep test).
    let table = |units: Vec<u16>| TableText::from_lookup(units);
    let mut pieces = pieces.into_iter();
    let first = match pieces.next() {
        Some(Finished::Units(units)) => units,
        _ => Vec::new(),
    };
    let mut params = Vec::new();
    let mut template = if plain {
        Template::from_static(&QUOTE).then_table(table(first))
    } else {
        Template::from_table(table(first))
    };
    for piece in pieces {
        template = match piece {
            Finished::Units(units) => template.then_table(table(units)),
            Finished::Slot(slot) => template.with_slot(slot),
            Finished::Param(units) => {
                let slot = u8::try_from(params.len()).map_err(|_| StringError::Malformed)?;
                params.push(ParamText(String::from_utf16_lossy(&units)));
                template.with_slot(slot)
            }
        };
    }
    Ok(UiText {
        rich: crate::ui_art::rich_text_with(&template, palette),
        params,
    })
}

/// `<quote>`: the rest of the string is literal ([`StringKey::Plain`]).
const QUOTE: [u16; 7] = [0x3c, 0x71, 0x75, 0x6f, 0x74, 0x65, 0x3e];
