//! The retail command-line argument surface: `-email`, `-password`,
//! `-character`, `-image`.
//!
//! # Why this is in `eden-client` and not in `eden-cli`
//!
//! `eden-cli` owns argument parsing, and its library exposes only the entry
//! functions by design: if
//! something in it deserves a unit test, it is in the wrong crate. A grammar with hostile inputs
//! deserves unit tests, so the grammar and its types live here and `eden-cli`
//! keeps what only a binary can own: reading `argv`, installing the subscriber,
//! and choosing the process exit code. The types also have to be here or lower
//! anyway — [`Args`] is *consumed* by `eden-client`, and a type declared in
//! `eden-cli` could never travel downward.
//!
//! # The retail command line
//!
//! The four this module implements: `-character` (a string), `-email` (a string), `-image` (a
//! flag) and `-password` (a string).
//!
//! # The grammar, and where Eden deliberately differs
//!
//! Implemented here:
//!
//! - A token is a switch when its first character is `-` or `/`. Retail accepts `/email` exactly
//!   as it accepts `-email`, so Eden does too.
//! - **`--email` also works**, as in retail: the whole leading run of `-` and `/` is stripped.
//!   This is **not** GNU semantics — `-email` and `--email` are the same option, and there is no
//!   separate short form.
//! - Names are matched **case-insensitively, ASCII-only** — only `A..Z` is folded. `-EMAIL`
//!   works; a Turkish dotless `ı` does not become `i`.
//! - A value may be attached in the same token after `=` or `:`, otherwise it is the **next
//!   token, taken verbatim**. `-password -image` sets the password to the literal `-image`; that
//!   is retail's behaviour and it is preserved.
//! - A flag may carry a `+` or `-` suffix: bare `-image` and `-image+` turn it on, `-image-`
//!   turns it off.
//!
//! **Deliberately not implemented**, because the four arguments in scope cannot
//! reach it: retail also packs several switches into one token and expands
//! `@file` response files (which must begin with a UTF-16 BOM). Eden has one
//! flag, so packing has nothing to pack; response files are a separate feature,
//! not part of these four.
//!
//! **Deliberate divergences.** Each is a case where retail is silent, and
//! `eden-cli` is a program whose failures a user has to be able to act on:
//!
//! | Case | Retail | Eden |
//! |---|---|---|
//! | Unknown switch | ignored, and the **rest of the command line is dropped** | [`ArgsError::UnknownArgument`] |
//! | Repeated option | last occurrence wins, silently | [`ArgsError::RepeatedArgument`] |
//! | Missing value for a string option | nothing is stored | [`ArgsError::MissingValue`] |
//! | Empty value | stored as an empty string | [`ArgsError::EmptyValue`] |
//! | Value longer than 259 characters | truncated | accepted whole |
//! | Value that is not valid Unicode | accepted, retail is UTF-16 throughout | [`ArgsError::NotUnicode`] — [`eden_core::Password`] wraps a `String` |
//! | Bare positional token | parse aborts silently | [`ArgsError::UnexpectedPositional`] |
//!
//! # The three questions every parser here answers
//!
//! - **Minimum valid input:** the empty slice. No argument is required;
//!   `parse(&[])` yields [`Mode::Session`] with no auto-login.
//! - **Unknown or malformed argument:** an error, never a silent drop. See the
//!   table above.
//! - **Repeated flag or missing value:** an error. Nothing is overwritten and
//!   nothing is guessed.
//!
//! # Errors never carry a value
//!
//! [`ArgsError`] names the *option* and never the *text the user supplied*.
//! This is not tidiness. `-emial hunter2` misspells the flag, so `hunter2`
//! arrives as a bare positional token — an error message that echoed it would
//! print a password to the terminal and into whatever log the subscriber is
//! writing. So [`ArgsError::UnexpectedPositional`] carries nothing at all, and
//! [`ArgsError::UnknownArgument`] carries only the switch name, already split
//! from any attached value.
//!
//! # `-password` is visible to other processes, and [`Password`] does not change that
//!
//! Eden moves the parsed password into [`Password`] before it is anything
//! else: the value is never bound to a `String` or an `OsString` of its own,
//! and `Password` has no `Display`, a `Debug` that renders
//! `[redacted password]`, no `len`, and a single wire escape. That protects
//! **Eden's own output** — the password will not appear in a `tracing` line, a
//! panic message, an error string, or a bug report a user pastes.
//!
//! It does not protect `argv`, and nothing Eden can write would. A command-line
//! argument is part of the process's argument vector, which the operating
//! system publishes to other processes: `ps` and `/proc/<pid>/cmdline` on
//! Linux, Task Manager's command-line column and `Win32_Process.CommandLine`
//! on Windows, the parent process that spawned Eden, and the shell history of
//! whoever typed it. Every one of those reads the value before Eden's `main`
//! runs. **A password passed on the command line should be treated as
//! disclosed to every user on the machine.**
//!
//! The retail client offers `-password` and Eden is behaviour-compatible, so
//! Eden offers it. The redaction is worth having for the reason in the previous
//! paragraph; it is not a mitigation for the exposure in this one.
//!
//! # Where the auto-login three go
//!
//! `-email` presets the login screen's account
//! field (`eden-cli` `ui_pregame`), as the client's panel does.
//! `-password` ([`Args::take_password`]) signs the first
//! login screen in with that account. The
//! consumption point is
//! `eden_portal::PortalClient::sign_in(&LoginName, &Password, CreationFlags)`,
//! which is why [`AutoLogin::email`] is a [`LoginName`] and
//! [`AutoLogin::password`] is a [`Password`]: the values are already the exact
//! types that call takes, so wiring it up later is a call, not a conversion.
//! [`AutoLogin::character`] has no consumer until character selection exists.
//!
//! **What the shortcut cannot do, and this is retail's limit rather than
//! Eden's.** `PortalClient::submit_second_factor` takes an
//! `eden_core::OtpCode`, and **there is no command-line argument anywhere in
//! the retail command line that could construct one**. So `-email` plus `-password` is a
//! complete non-interactive sign-in *only for an account with no second
//! factor*; a 2FA account reaches `eden_portal::Blocked::SecondFactor` and
//! waits there for six digits that no flag can supply. Nothing here should be
//! read as promising otherwise.

use std::ffi::OsString;

use eden_core::{Password, redacted_newtype};
use eden_portal::LoginName;

// The fix-up is private to `matches_typed`.
#[path = "name_fixup.rs"]
mod name_fixup;

/// Retail's switch prefixes.
const PREFIXES: [char; 2] = ['-', '/'];

/// Retail's attached-value separators.
const VALUE_SEPARATORS: [char; 2] = ['=', ':'];

/// Retail's flag suffixes.
const FLAG_SUFFIXES: [char; 2] = ['+', '-'];

redacted_newtype!(
    /// A character name, as supplied to `-character`.
    ///
    /// **Personal data, not a credential**, and the distinction changes what
    /// the type is for. Character names must be rendered to the user who is
    /// choosing among them and must never be logged, never be a fixture and
    /// never be put in an error string — the one case where the user-facing rule and the
    /// logging rule deliberately disagree. A redacting newtype is what makes
    /// the logging half true by construction rather than by review.
    ///
    /// A character name had no Eden type. This is that type. It is declared
    /// here because this is where the CLI value lands; if the account layer
    /// grows one of its own for `AtoC 7`'s `wstr[20]`, the two should be
    /// reconciled into a single declaration rather than left as a pair.
    ///
    /// There is deliberately no accessor. `AccountAlias` sets the precedent:
    /// *"Add it when something needs it, not before."* Character selection does
    /// not exist yet, so a reader would be a capability with no consumer.
    pub struct CharacterName(String) as "character name"
);

impl CharacterName {
    /// The single glyph escape. Named for the grep, not the reader.
    ///
    /// Six conditions govern this one accessor; the three below are not about
    /// this file:
    ///
    /// 1. **It is the only display reader on the type** (the one wire
    ///    read-out is `as_str_for_login_message`). Not a
    ///    wire-escape reader — `eden-core`'s residue tier is
    ///    expected in single digits, at or one call from a wire write, and a
    ///    call site in a rendering module is wrong whatever it renders. Not
    ///    an `AsRef<str>`, `Deref`,
    ///    `Display`, `Into<String>` or `Serialize` impl — each of those is an
    ///    accessor no grep for this name would find, which is why
    ///    they are listed by name.
    /// 2. **It is callable from `eden-ui` and nowhere else** — the only
    ///    crate that draws, and one that does not name `tracing`, so the `&str`
    ///    this returns lands somewhere with no log sink to reach. That ban is
    ///    the mechanical half; this signature is only its other half.
    /// 3. **The `&str` goes straight into the widget call and is never
    ///    bound.** `ui.label(card.name.…)` — this reader called directly as
    ///    the argument — is the shape; `let n = …`, `format!`, `write!`,
    ///    `push_str`, `to_owned` and a `Vec<String>` built for sorting are
    ///    not, because *the redaction survives `{}` on the newtype and dies
    ///    on `{}` on this function's output*.
    ///
    /// **The suffix is *glyph* and not *display*, and the difference is not
    /// taste:** `Display` is the trait `redacted_newtype!` overrides to print
    /// `[redacted]`, so a reader suffixed for display reads as *the* display
    /// path and invites exactly the confusion the redaction exists to
    /// prevent. Nothing else on the type changes — `Debug` stays at
    /// `[redacted character name]` and `Display` at `[redacted]`, so
    /// `?name` and `%name` in a log macro remain safe by construction. The
    /// one hole this opens is `%` applied to **this reader's output**, which
    /// is a plain `&str`, which *is* `tracing::field::Value`; (2) closes it.
    ///
    /// **The name is spelled out exactly once in this crate — in the
    /// signature below — and that is deliberate.** The check is
    /// *the name outside `eden-ui` → zero*, and a declaration has to live
    /// somewhere; one irreducible hit is a check with an exemption stated in
    /// a line. Doc prose repeating the name would add hits that
    /// look identical to the grep and make the exemption a judgement call
    /// instead. Prose defeats a source grep in both directions, so this
    /// comment describes the reader by role rather than by spelling.
    ///
    /// Sorting, filtering and matching a `-character` argument are **not**
    /// display. They need a comparison returning `bool`,
    /// living here, with no `&str` leaving the type — a different capability
    /// with a different signature, not this one reused.
    #[must_use]
    pub fn as_str_for_glyph(&self) -> &str {
        &self.0
    }

    /// The name's text for `CtoA 56 AccountLoginPortal`'s character field
    /// alone: the one wire read-out (`-character`, as the client does). Called
    /// at the encode in `session::login_message` and nowhere else; never a log
    /// line, an error message or a fixture. An escape, audited by grep on this
    /// name.
    #[must_use]
    pub fn as_str_for_login_message(&self) -> &str {
        &self.0
    }

    /// OURS: the name's UTF-16 units for the account holder's own Python
    /// scripts, which run inside Eden (`eden-cli`'s `python::answers` alone).
    /// Units and not text, as the other names a script asks for; never a log
    /// line or an error message.
    #[must_use]
    pub fn units_for_script(&self) -> Vec<u16> {
        self.0.encode_utf16().collect()
    }

    /// The name as a value the chat's suggestions offer for `/reroll`. The
    /// text moves from one redacted value to another, whose `Debug` holds
    /// none of it; crate-private, for `qol::reroll::values` alone.
    pub(crate) fn suggested(&self) -> crate::qol::command_list::Value {
        crate::qol::command_list::Value::new(self.0.clone())
    }

    /// A second, equal name: for [`crate::PregameCharacters::with_created`]
    /// and `without`, which rebuild a shared roster with one more card (the
    /// offline creation demo) or one fewer. The text moves from one redacted
    /// value to another and is never read; crate-private so it is no new
    /// capability outside.
    pub(crate) fn duplicate(&self) -> Self {
        Self::new(self.0.clone())
    }

    /// Whether the player's typed UTF-16 units, after the client's name fix-up, equal this name
    /// exactly: the character-delete dialog's guard. One of the two functions in this crate that
    /// take typed runtime text (with [`Self::equals_units`]): it returns a `bool` and nothing
    /// else, logs nothing, and its working copy is a local dropped on return.
    #[must_use]
    pub fn matches_typed(&self, typed: &[u16]) -> bool {
        let mut fixed = typed.to_vec();
        let _status = name_fixup::fix_up_name(&mut fixed);
        fixed.iter().copied().eq(self.0.encode_utf16())
    }

    /// Whether `units` equal this name exactly, no fix-up: the account-name
    /// page's string compares (the typed name against the chosen one, the
    /// chosen one against the account's name). Returns a `bool` and
    /// nothing else, logs nothing.
    #[must_use]
    pub fn equals_units(&self, units: &[u16]) -> bool {
        units.iter().copied().eq(self.0.encode_utf16())
    }

    /// Whether this name sorts at or before `other` in the character-select screen's name order:
    /// an ordinal compare of UTF-16 code units, case-sensitive, with a prefix first. The
    /// comparison capability: it returns a `bool` and nothing else, logs nothing, and no text
    /// leaves the type.
    #[must_use]
    pub fn sorts_at_or_before(&self, other: &Self) -> bool {
        self.0.encode_utf16().le(other.0.encode_utf16())
    }

    /// A comparison key of this name for
    /// GWToolbox's per-hotkey character filter ([`typed_name_key`] of a
    /// typed name equals it when the typed name, fixed up, is this one). A
    /// digest, never logged or stored; no text leaves the type.
    #[must_use]
    pub fn name_key(&self) -> u64 {
        fnv1a(self.0.encode_utf16())
    }

    /// A comparison key of this name lowercased with its punctuation
    /// removed (GWToolbox's `LowerCaseRemovePunct`, the Reroll window's
    /// excluded names); [`folded_name_key`] of a typed name equals it when
    /// they fold alike. A digest, never logged or stored.
    #[must_use]
    pub fn folded_key(&self) -> u64 {
        folded_key_of(&self.0)
    }

    /// `/reroll`'s name search (`CmdReroll`): `None` when this name,
    /// lowercased, does not contain `needle` (already lowercased), else
    /// whether it equals it. A comparison: no text leaves the type.
    #[must_use]
    pub fn search_lowercase(&self, needle: &str) -> Option<bool> {
        let lower = self.0.to_lowercase();
        lower.contains(needle).then(|| lower == needle)
    }
}

/// `LowerCaseRemovePunct`'s key of `text`.
fn folded_key_of(text: &str) -> u64 {
    let folded: String = text
        .chars()
        .filter(|c| !c.is_ascii_punctuation())
        .flat_map(char::to_lowercase)
        .collect();
    fnv1a(folded.encode_utf16())
}

/// [`CharacterName::folded_key`] of a typed name. Logs nothing.
#[must_use]
pub fn folded_name_key(typed: &str) -> u64 {
    folded_key_of(typed)
}

/// FNV-1a over UTF-16 units (a comparison key, not a security digest).
fn fnv1a(units: impl Iterator<Item = u16>) -> u64 {
    units.fold(0xcbf2_9ce4_8422_2325_u64, |h, u| {
        let h = h ^ u64::from(u & 0xff);
        let h = h.wrapping_mul(0x0100_0000_01b3);
        (h ^ u64::from(u >> 8)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// [`CharacterName::name_key`] of a typed name
/// after the client's name fix-up (as
/// [`CharacterName::matches_typed`]); the hotkeys file's names go through
/// it. Logs nothing.
#[must_use]
pub fn typed_name_key(typed: &str) -> u64 {
    let mut fixed: Vec<u16> = typed.encode_utf16().collect();
    let _status = name_fixup::fix_up_name(&mut fixed);
    fnv1a(fixed.into_iter())
}

/// Which state machine this launch runs.
///
/// The two are not phases of one machine. **Bootstrap** — *do I have the
/// right executable, tables and files?* — runs once and terminates, while the
/// **session** machine (`portal → account link → pregame → game → pregame`) is
/// cyclic, and the only path from the session back into bootstrap is a process
/// restart.
///
/// `-image` is the clean demonstration of that split: it is the bootstrap
/// machine run to completion with **no session machine at all**, which is
/// exactly why retail documents it as *"[The game] will not be able to run with
/// this parameter on."*
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// The ordinary launch: bootstrap, then hand off to the session machine.
    #[default]
    Session,
    /// `-image`: run bootstrap to completion and terminate. See
    /// [`crate::image`].
    Image,
}

/// The auto-login triple, as far as the command line supplies it.
///
/// All three are independent in retail's definition table and each may be
/// absent. Nothing here validates that the combination is *useful* — an
/// `-email` with no `-password` is a well-formed command line that will not log
/// anyone in, and saying so is the session machine's job when it exists, not
/// the parser's.
///
/// The derived `Debug` is safe without any effort here, which is the composition
/// property the design rests on: every field is a type with no
/// unwrapped form.
#[derive(Debug, Default)]
pub struct AutoLogin {
    email: Option<LoginName>,
    password: Option<Password>,
    character: Option<CharacterName>,
}

impl AutoLogin {
    /// The `-email` value, ready for `PortalClient::sign_in`.
    #[must_use]
    pub const fn email(&self) -> Option<&LoginName> {
        self.email.as_ref()
    }

    /// The `-password` value, ready for `PortalClient::sign_in`.
    #[must_use]
    pub const fn password(&self) -> Option<&Password> {
        self.password.as_ref()
    }

    /// The `-character` value.
    #[must_use]
    pub const fn character(&self) -> Option<&CharacterName> {
        self.character.as_ref()
    }

    /// Whether both halves of a sign-in were supplied.
    ///
    /// Presence only. A count or a presence flag may be logged where
    /// the value may not, so this is the one thing about the credentials
    /// that may reach a log line.
    #[must_use]
    pub const fn can_sign_in(&self) -> bool {
        self.email.is_some() && self.password.is_some()
    }
}

/// A parsed command line.
#[derive(Debug, Default)]
pub struct Args {
    mode: Mode,
    auto_login: AutoLogin,
    authsrv: Option<String>,
    portal: Option<String>,
}

impl Args {
    /// Which machine to run.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// The credentials the command line supplied.
    ///
    /// Populated even under [`Mode::Image`], which is retail's behaviour: the four options are
    /// independent and `-image` does not clear the others. They are simply never used, because
    /// an `-image` run terminates before any session exists. Eden does not reject the
    /// combination — a launcher that always passes credentials should not break — and does not
    /// warn about it on every launch either.
    #[must_use]
    pub const fn auto_login(&self) -> &AutoLogin {
        &self.auto_login
    }

    /// The `-authsrv` value, `host[:port]` as typed: the client's switch for a custom auth
    /// server.
    /// `crate::servers::Servers::resolve` checks it; it overrides
    /// `[servers] auth`.
    #[must_use]
    pub fn authsrv(&self) -> Option<&str> {
        self.authsrv.as_deref()
    }

    /// The `-portal` value as typed: the client's switch for a custom portal
    /// host. A set value replaces the portal host `webgate.ncplatform.net` and
    /// turns on the spawned mode (plain HTTP, port 6601, and the
    /// `/Spawned/WebGate` prefix), exactly what `[servers] portal = "host"`
    /// gives (`crate::servers`), which it overrides.
    #[must_use]
    pub fn portal(&self) -> Option<&str> {
        self.portal.as_deref()
    }

    /// The `-character` value, moved out for the pregame's first character
    /// select (GWToolbox `LoginModule`): the name goes to the one place that
    /// compares it, unread and uncopied.
    pub fn take_character(&mut self) -> Option<CharacterName> {
        self.auto_login.character.take()
    }

    /// The `-password` value, moved out for the first login screen's sign-in. Content: never
    /// logged.
    pub fn take_password(&mut self) -> Option<Password> {
        self.auto_login.password.take()
    }

    /// A copy of the `-character` value for `CtoA 56` (`LinkConfig`'s
    /// `login_character`): the client sends it at every login, and character
    /// select still compares [`Self::take_character`]'s. Call it first.
    #[must_use]
    pub fn login_character(&self) -> Option<CharacterName> {
        self.auto_login
            .character
            .as_ref()
            .map(CharacterName::duplicate)
    }
}

/// Why a command line was rejected.
///
/// No variant carries a user-supplied *value*, only an option name. See the
/// module docs, "Errors never carry a value".
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ArgsError {
    /// A switch Eden does not know.
    ///
    /// Carries the name with any attached value already split off, so
    /// `-passwrod=hunter2` reports `passwrod`.
    #[error("invalid argument: {name}")]
    UnknownArgument {
        /// The unrecognised name, without its `-` or `/` prefix.
        name: String,
    },

    /// A token that is not a switch, in a grammar that has no positional
    /// arguments.
    ///
    /// Deliberately carries nothing: the commonest way to reach it is a
    /// misspelt option name, which leaves that option's value stranded as a
    /// positional token.
    #[error("unexpected argument (Eden takes no positional arguments)")]
    UnexpectedPositional,

    /// A string option was the last token, with no value after it.
    #[error("argument -{name} requires a value")]
    MissingValue {
        /// The option that wanted a value.
        name: &'static str,
    },

    /// A string option was given an empty value.
    #[error("argument -{name} was given an empty value")]
    EmptyValue {
        /// The option that was given nothing.
        name: &'static str,
    },

    /// `-image` was given a value; it is a flag.
    #[error("argument -{name} takes no value")]
    UnexpectedValue {
        /// The flag that was given one anyway.
        name: &'static str,
    },

    /// A `+` or `-` suffix on an option that is not a flag.
    #[error("argument -{name} does not take a + or - suffix")]
    UnexpectedSuffix {
        /// The option that was suffixed.
        name: &'static str,
    },

    /// The same option appeared twice.
    #[error("argument -{name} was given more than once")]
    RepeatedArgument {
        /// The option that was repeated.
        name: &'static str,
    },

    /// An argument, or a value, is not valid Unicode.
    ///
    /// Windows arguments are UTF-16 and may contain unpaired surrogates that
    /// have no UTF-8 form. Retail stores `wchar_t` and never notices;
    /// [`Password`], [`LoginName`] and [`CharacterName`] all wrap `String`, so
    /// Eden has to say no rather than lose bytes silently.
    #[error("argument is not valid Unicode")]
    NotUnicode {
        /// The option whose value was bad, or `None` when the switch token
        /// itself was.
        name: Option<&'static str>,
    },
}

/// Parses a retail-shaped command line.
///
/// `args` is the argument vector **without** the program name.
///
/// A pure function over `&[OsString]`: no process, no environment, no clock, so
/// every case in the module docs is reachable from a unit test.
///
/// # Errors
///
/// [`ArgsError`], for every case in the divergence table above. The empty slice
/// is valid and yields [`Mode::Session`] with no credentials.
pub fn parse(args: &[OsString]) -> Result<Args, ArgsError> {
    let mut parsed = Args::default();
    let mut image_seen = false;
    let mut tokens = args.iter();

    while let Some(token) = tokens.next() {
        let token = token.to_str().ok_or(ArgsError::NotUnicode { name: None })?;

        let Some(body) = strip_prefix(token) else {
            return Err(ArgsError::UnexpectedPositional);
        };

        let (name, rest) = split_name(body);

        match Opt::lookup(name) {
            Some(Opt::Image) => {
                if image_seen {
                    return Err(ArgsError::RepeatedArgument { name: Opt::IMAGE });
                }
                image_seen = true;
                parsed.mode = if flag_value(Opt::IMAGE, rest)? {
                    Mode::Image
                } else {
                    Mode::Session
                };
            }
            Some(Opt::Authsrv) => {
                if parsed.authsrv.is_some() {
                    return Err(ArgsError::RepeatedArgument { name: Opt::AUTHSRV });
                }
                let value = string_value(Opt::AUTHSRV, rest, &mut tokens)?;
                parsed.authsrv = Some(value.to_owned());
            }
            Some(Opt::Portal) => {
                if parsed.portal.is_some() {
                    return Err(ArgsError::RepeatedArgument { name: Opt::PORTAL });
                }
                let value = string_value(Opt::PORTAL, rest, &mut tokens)?;
                parsed.portal = Some(value.to_owned());
            }
            Some(opt) => {
                let value = string_value(opt.name(), rest, &mut tokens)?;
                opt.store(&mut parsed.auto_login, value)?;
            }
            None => {
                return Err(ArgsError::UnknownArgument {
                    name: name.to_owned(),
                });
            }
        }
    }

    Ok(parsed)
}

/// Strips the leading run of `-` and `/`, or reports that this is not a switch.
///
/// **The whole run, not one character**, and that is retail's behaviour rather than a
/// convenience: `--email` reaches the same lookup as `-email`, and Eden accepts it for that
/// reason and no other.
fn strip_prefix(token: &str) -> Option<&str> {
    let first = token.chars().next()?;
    if PREFIXES.contains(&first) {
        Some(token.trim_start_matches(PREFIXES))
    } else {
        None
    }
}

/// Splits a prefix-stripped switch into its name and whatever follows it.
///
/// The remainder is empty, or begins with one of `=`, `:`, `+`, `-`.
fn split_name(body: &str) -> (&str, &str) {
    let end = body
        .find(|c| VALUE_SEPARATORS.contains(&c) || FLAG_SUFFIXES.contains(&c))
        .unwrap_or(body.len());
    body.split_at(end)
}

/// Resolves the on/off value of a flag from its suffix.
fn flag_value(name: &'static str, rest: &str) -> Result<bool, ArgsError> {
    match rest {
        "" | "+" => Ok(true),
        "-" => Ok(false),
        _ if starts_with_separator(rest) => Err(ArgsError::UnexpectedValue { name }),
        _ => Err(ArgsError::UnexpectedValue { name }),
    }
}

/// Resolves a string option's value: attached after `=`/`:`, else the next
/// token verbatim.
fn string_value<'a, I>(
    name: &'static str,
    rest: &'a str,
    tokens: &mut I,
) -> Result<&'a str, ArgsError>
where
    I: Iterator<Item = &'a OsString>,
{
    if rest.is_empty() {
        let next = tokens.next().ok_or(ArgsError::MissingValue { name })?;
        let value = next
            .to_str()
            .ok_or(ArgsError::NotUnicode { name: Some(name) })?;
        return non_empty(name, value);
    }

    if starts_with_separator(rest) {
        // One separator char, then the rest of the token. A password may
        // legitimately contain further `=` or `:`, so only the first splits.
        let value = rest.get(1..).unwrap_or_default();
        return non_empty(name, value);
    }

    Err(ArgsError::UnexpectedSuffix { name })
}

/// Whether `rest` begins with an attached-value separator.
fn starts_with_separator(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|c| VALUE_SEPARATORS.contains(&c))
}

/// Rejects an empty value.
fn non_empty<'a>(name: &'static str, value: &'a str) -> Result<&'a str, ArgsError> {
    if value.is_empty() {
        Err(ArgsError::EmptyValue { name })
    } else {
        Ok(value)
    }
}

/// The four options, as retail names them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Opt {
    Authsrv,
    Character,
    Email,
    Image,
    Password,
    Portal,
}

impl Opt {
    const AUTHSRV: &'static str = "authsrv";
    const CHARACTER: &'static str = "character";
    const EMAIL: &'static str = "email";
    const IMAGE: &'static str = "image";
    const PASSWORD: &'static str = "password";
    const PORTAL: &'static str = "portal";

    /// Case-insensitive, ASCII-only, as retail.
    fn lookup(name: &str) -> Option<Self> {
        for (text, opt) in [
            (Self::AUTHSRV, Self::Authsrv),
            (Self::CHARACTER, Self::Character),
            (Self::EMAIL, Self::Email),
            (Self::IMAGE, Self::Image),
            (Self::PASSWORD, Self::Password),
            (Self::PORTAL, Self::Portal),
        ] {
            if name.eq_ignore_ascii_case(text) {
                return Some(opt);
            }
        }
        None
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Authsrv => Self::AUTHSRV,
            Self::Character => Self::CHARACTER,
            Self::Email => Self::EMAIL,
            Self::Image => Self::IMAGE,
            Self::Password => Self::PASSWORD,
            Self::Portal => Self::PORTAL,
        }
    }

    /// Moves `value` into its credential type.
    ///
    /// The `to_owned` happens **inside** the newtype's constructor call in
    /// every arm. There is no intermediate binding, so no `String` holding a
    /// password ever exists as a named local that a later edit could log.
    fn store(self, into: &mut AutoLogin, value: &str) -> Result<(), ArgsError> {
        let name = self.name();
        match self {
            Self::Character => {
                if into.character.is_some() {
                    return Err(ArgsError::RepeatedArgument { name });
                }
                into.character = Some(CharacterName::new(value.to_owned()));
            }
            Self::Email => {
                if into.email.is_some() {
                    return Err(ArgsError::RepeatedArgument { name });
                }
                into.email = Some(LoginName::new(value.to_owned()));
            }
            Self::Password => {
                if into.password.is_some() {
                    return Err(ArgsError::RepeatedArgument { name });
                }
                into.password = Some(Password::new(value.to_owned()));
            }
            // `-image` is a flag and never reaches here; `parse` handles it
            // before the string path so its on/off suffix is not mistaken for
            // a missing value.
            // `-authsrv` and `-portal` are not credentials: `parse` stores them.
            Self::Image | Self::Authsrv | Self::Portal => {
                return Err(ArgsError::UnexpectedValue { name });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
