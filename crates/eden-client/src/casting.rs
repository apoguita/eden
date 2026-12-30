//! What every agent is casting, and the skill monitor's rows.
//!
//! **The server sends no cast progress.** It sends a warmup (a character notify `0x32` /
//! `0x3C`), an optional cast-time override (`0x3D`), then an execute (`0x2E` / `0x3A`) or a
//! fizzle (`0x31` / `0x3B`); `0x30` is an instant use. In [`CastFeed`] each notify **enqueues
//! an action on its agent**, and each frame's [`CastFeed::advance`] drains the queues in order,
//! raising [`SkillUsage`]s:
//!
//! - [`CastFeed::notify`]: a notify enqueues an action; cancel `0x2D`/`0x39` enqueues
//!   **nothing**.
//! - [`Action::Override`]: the **one global** override slot.
//! - [`Action::SpellWarmup`]: `d = take(slot) ?: activation`; `d < 0.1` raises at once, else
//!   the trigger at `d`.
//! - [`Action::SkillWarmup`]: `d = activation`, the slot untouched.
//! - [`Action::AttackWarmup`]: the trigger at the attack's hit time.
//! - [`Action::AttackFizzle`]: the trigger removed.
//! - [`Action::Execute`]: parked on the pending trigger, which **blocks the queue**; with none
//!   it fires at once.
//! - [`Action::MissileExecute`] (`164 NotifyLaunchPoint`): queued as an execute; when the
//!   trigger fires it raises a [`CastView::Missile`], no [`SkillUsage`].
//! - [`Action::Pickup`] (`0x27`): a [`CastView::Pickup`].
//! - [`Action::Fizzle`]: the override slot reset, `Interrupted` with the current skill, which is
//!   cleared.
//! - The trigger: `Executed` per parked execute, the current skill cleared.
//!
//! So "executed" shows at `max(warmup + cast time, the server's execute)`. One frame takes at
//! most 499 actions per agent.
//!
//! [`SkillMonitors`] is the skill monitor: a history per agent that ever cast, shown for the
//! **manual** target only; warmup keys from `0x2000000`, instant keys from `0x1000000`;
//! `Executed` / `Interrupted` end the row at the **current** warmup key (not by skill id) and a
//! skill of `0` is ignored; each row lives `castTime + 5 s`, then fades over 1 s, after a 0.1 s
//! fade in. A row's range is `round(d × 1000)` ms filled at 1000 per second, skin 3 (green)
//! casting, 2 (orange) executed, 0 (purple) interrupted with the fill frozen; an instant use is
//! a full orange bar.
//!
//! The caster is the notify's `agent`, the skill its value, and every `0x3D` is followed by the
//! same agent's `0x3C`.
//!
//! Eden's divergences: no attack-skill timing for type-14 skills (the skill's activation
//! stands); no later trigger keeping the current skill; the selection cross-fade (0.1 s) is a
//! snap. The caster's animation is raised as a [`CastView`] in the same step and played by
//! `agent_model::cast`; the attacks' (auto-attack `0x04`, attack skills type 14) by
//! `agent_model::attack`. An auto-attack's trigger is its hit time; an attack skill's still
//! stands at its activation (the HUD's timing).
//!
//! Source: GWCA names, as labels only.

use std::collections::{BTreeMap, VecDeque};

use crate::skill::SkillId;
use crate::skillbar::SkillRows;

/// The character notify ids of a cast.
pub mod notify {
    /// Attack execute `(agent)`.
    pub const ATTACK_EXECUTE: u32 = 0x01;
    /// Attack execute post `(agent)` (no state of its own here).
    pub const ATTACK_EXECUTE_POST: u32 = 0x02;
    /// Attack fizzle `(agent)`.
    pub const ATTACK_FIZZLE: u32 = 0x03;
    /// Attack warmup `(agent, src, 0)`.
    pub const ATTACK_WARMUP: u32 = 0x04;
    /// Dual strike `(agent)`: the dual-strike latch (global).
    pub const DUAL_STRIKE: u32 = 0x13;
    /// Skill (attack-skill) cancel: a no-op.
    pub const SKILL_CANCEL: u32 = 0x2D;
    /// Skill execute.
    pub const SKILL_EXECUTE: u32 = 0x2E;
    /// An instant use.
    pub const SKILL_USED: u32 = 0x30;
    /// Skill fizzle.
    pub const SKILL_FIZZLE: u32 = 0x31;
    /// Skill warmup.
    pub const SKILL_WARMUP: u32 = 0x32;
    /// The notifies whose source the agent turns to face
    /// (`World::face_source`): attack, skill and spell warmup.
    pub const FACE_SOURCE: [u32; 3] = [ATTACK_WARMUP, SKILL_WARMUP, SPELL_WARMUP];
    /// Spell cancel: a no-op.
    pub const SPELL_CANCEL: u32 = 0x39;
    /// Spell execute.
    pub const SPELL_EXECUTE: u32 = 0x3A;
    /// Spell fizzle.
    pub const SPELL_FIZZLE: u32 = 0x3B;
    /// Spell warmup.
    pub const SPELL_WARMUP: u32 = 0x3C;
    /// The cast-time override (float, seconds).
    pub const SPELL_OVERRIDE_TIME: u32 = 0x3D;
    /// Pickup `(agent, item)`: the pick-up.
    pub const PICKUP: u32 = 0x27;
    /// Aura `(agent, value, 1)`: an aura comes on.
    pub const AURA_ON: u32 = 0x06;
    /// Aura `(agent, value, 0)`: an aura goes off.
    pub const AURA_OFF: u32 = 0x07;
    /// Effect `(agent, src, value)`: a one-shot effect.
    pub const EFFECT: u32 = 0x14;
    /// Effect `(agent, agent, value)`: the same, from itself.
    pub const EFFECT_SELF: u32 = 0x15;
    /// Fires the latched emote (the plain emote unless a rank, Zaishen or Aion latch is set),
    /// then clears the latches.
    pub const EMOTE: u32 = 0x16;
    /// Latch: the emote's flags word.
    pub const EMOTE_FLAGS: u32 = 0x17;
    /// Latch: the emote's variant.
    pub const EMOTE_VARIANT: u32 = 0x18;
    /// Latch: selects the Aion emote.
    pub const EMOTE_AION: u32 = 0x19;
    /// Latch: selects the rank emote.
    pub const EMOTE_RANK: u32 = 0x1A;
    /// Latch: selects the Zaishen emote.
    pub const EMOTE_ZAISHEN: u32 = 0x1B;
    /// `(agent, value, variant, flags | 0x10)`: the looping emote, then the latches cleared.
    pub const EMOTE_LOOP: u32 = 0x1C;
    /// `(agent, value)`: the boss glow (GWCA's `GetHasBossGlow`).
    pub const GLOW: u32 = 0x1D;
}

/// The flag `0x1C` ORs into the emote's flags word: the looping emote.
pub const EMOTE_FLAG_LOOP: u32 = 0x10;

/// The five emote latches (global, not per agent): `0x17`–`0x1B` set them,
/// `0x16` and `0x1C` consume and clear all five.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct EmoteLatches {
    flags: u32,
    variant: u32,
    aion: u32,
    rank: u32,
    zaishen: u32,
}

/// A spell warmup's instant threshold, seconds.
pub const INSTANT_THRESHOLD: f32 = 0.1;
/// Eden's bound on a cast time that arms the trigger, seconds: far past any skill's
/// activation, so only a broken wire value reaches it.
const MAX_CAST_SECONDS: f32 = 3600.0;
/// The attack interval and modifier before any `53`: `0` and `1.0`.
const NO_INTERVAL: (f32, f32) = (0.0, 1.0);

/// The most actions one frame takes from one agent's queue.
pub const BATCH_CAP: usize = 499;

/// What a cast raises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SkillUsage {
    /// A warmup of `duration` seconds.
    Warmup {
        /// The caster.
        agent: u32,
        /// The skill.
        skill: SkillId,
        /// The cast time.
        duration: f32,
    },
    /// Executed (the current skill, possibly 0).
    Executed {
        /// The caster.
        agent: u32,
        /// The skill.
        skill: SkillId,
    },
    /// An instant use.
    Used {
        /// The caster.
        agent: u32,
        /// The skill.
        skill: SkillId,
    },
    /// Interrupted (the current skill, possibly 0).
    Interrupted {
        /// The caster.
        agent: u32,
        /// The skill.
        skill: SkillId,
    },
}

impl SkillUsage {
    /// The caster.
    #[must_use]
    pub const fn agent(&self) -> u32 {
        match *self {
            Self::Warmup { agent, .. }
            | Self::Executed { agent, .. }
            | Self::Used { agent, .. }
            | Self::Interrupted { agent, .. } => agent,
        }
    }
}

/// One queued action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// The override slot := the value.
    Override(f32),
    /// From `0x3C`: the skill and the notify's `sourceAgent`.
    SpellWarmup {
        /// The skill.
        skill: SkillId,
        /// The source (`0`: none).
        source: u32,
    },
    /// From `0x32`, and the dual-strike latch it took.
    SkillWarmup {
        /// The skill.
        skill: SkillId,
        /// The dual-strike latch.
        dual: bool,
    },
    /// From `0x04`: an auto-attack on `src`, with the dual-strike latch it took.
    AttackWarmup {
        /// The dual-strike latch.
        dual: bool,
    },
    /// From `0x03`.
    AttackFizzle,
    /// The execute, by its character action `code` (`crate::footstep_sound::action`).
    Execute {
        /// `0`, `0x11` or `0x16`.
        code: u32,
    },
    /// From `0x02` / `0x2F`: an execute-post, queued only so that effects can link to it (Eden
    /// has no execute-post trigger).
    Post {
        /// The code.
        code: u32,
    },
    /// From `167 NotifyProjectileLand`. The landing itself is not run; queued for the link.
    MissileLand {
        /// The damage type.
        damage: u32,
    },
    /// From `164`: a missile parked as an execute.
    MissileExecute(Missile),
    /// From `0x27`: the pick-up of `item`.
    Pickup {
        /// The item agent.
        item: u32,
    },
    /// From `0x31` / `0x3B`; `spell` for `0x3B`.
    Fizzle {
        /// The Spell family's fizzle.
        spell: bool,
    },
}

impl Action {
    /// Whether this action is of the character action type `wanted`: `Some` of a missile
    /// landing's damage type (else `0`) when it is.
    fn linked(&self, wanted: u32) -> Option<u32> {
        use crate::footstep_sound::action;
        match *self {
            Self::Execute { code } | Self::Post { code } if code == wanted => Some(0),
            Self::MissileExecute(_) if wanted == action::MISSILE_EXECUTE => Some(0),
            Self::MissileLand { damage } if wanted == action::MISSILE_LAND => Some(damage),
            _ => None,
        }
    }
}

/// Character notify `0x10`: the first damage id; `id − 0x10` is the kind
/// (`0`, `1`, `2`).
const DAMAGE_KIND_BASE: u32 = 0x10;

/// What the agent's model does with a processed action (`agent_model::cast`): the half of a
/// warmup or a fizzle that animates the caster, raised in the same step as the [`SkillUsage`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CastView {
    /// A spell warmup was processed.
    SpellWarmup {
        /// The caster.
        agent: u32,
        /// The skill.
        skill: SkillId,
        /// The warmup's duration `d` (the override if armed, else
        /// the skill's activation).
        duration: f32,
        /// A source that is not `0` and not the caster: the second row of the
        /// animation tables.
        foreign_target: bool,
        /// The skill's type.
        kind: u32,
        /// The skill's flags.
        flags: u32,
        /// The skill's two animations.
        animations: [u32; 2],
        /// The skill's cast effect.
        cast_effect: u32,
    },
    /// A skill warmup was processed: the same effects a spell warmup puts on the caster
    /// (`agent_model::cast::chant_effect`, then `warmup_effects`), for any caster. Its
    /// animation is [`CastView::Attack`]'s for an attack skill; any other type plays none.
    SkillWarmup {
        /// The caster.
        agent: u32,
        /// The skill.
        skill: SkillId,
        /// `d`: the skill's activation.
        duration: f32,
        /// The skill's type.
        kind: u32,
        /// The skill's cast effect.
        cast_effect: u32,
    },
    /// Character notify `0x0B` / `0x0C` (`crate::npc_bang`): the agent's overhead
    /// bang is `bang`, or none.
    Bang {
        /// The agent.
        agent: u32,
        /// The NPC bang id; `None` for `0x0C`.
        bang: Option<u32>,
    },
    /// A fizzle was processed.
    Fizzle {
        /// The caster.
        agent: u32,
        /// The Spell family's, else the Skill family's.
        spell: bool,
    },
    /// Character notify `0x06` / `0x07`: the aura's link added / removed.
    Aura {
        /// The agent.
        agent: u32,
        /// An index into the aura table.
        aura: u32,
        /// On (`0x06`) or off (`0x07`).
        on: bool,
    },
    /// Character notify `0x14` / `0x15`: the effect's model queued on the
    /// agent, aimed at `source`.
    Effect {
        /// The agent the effect plays on.
        agent: u32,
        /// `sourceAgent` (the agent itself for `0x15`).
        source: u32,
        /// The effect id.
        effect: u32,
    },
    /// `161 NotifyEffectPoint`: the effect's model as a ghost at the point on the ground, not
    /// following anything (at once when no action links it).
    EffectPoint {
        /// The agent the message names (not where it plays).
        agent: u32,
        /// The point.
        at: [f32; 2],
        /// Its plane.
        plane: u16,
        /// The effect id.
        effect: u32,
        /// The ghost's duration in seconds, `0` its sequence once.
        duration: u8,
    },
    /// An attack warmup was processed (an auto-attack's, or an attack skill's, type 14):
    /// `agent_model::attack`.
    Attack {
        /// The attacker.
        agent: u32,
        /// `d`, seconds.
        duration: f32,
        /// The dual-strike latch.
        dual: bool,
        /// An attack skill's two animations; `None` for an auto-attack.
        skill: Option<[u32; 2]>,
    },
    /// An attack fizzled: the attack's pad end goes, the default animation comes back.
    AttackFizzle {
        /// The attacker.
        agent: u32,
    },
    /// A pick-up: its animation ([`crate::agent_model::AgentAnimator::pickup`]).
    Pickup {
        /// The agent picking up.
        agent: u32,
        /// The item agent.
        item: u32,
    },
    /// A knockdown (`0x3F`): the fall and the get-up
    /// ([`crate::agent_model::AgentAnimator::stun`]).
    Stun {
        /// The agent knocked down.
        agent: u32,
        /// How long it stays down, seconds.
        duration: f32,
    },
    /// A missile's execute fired: the projectile flies (`agent_model::projectile`).
    Missile {
        /// The launcher.
        agent: u32,
        /// What `164` carried.
        missile: Missile,
    },
    /// `240 StatusInit` / `241 StatusUpdate`: the agent's status word; its death bit drives
    /// death and resurrection (`agent_model::death`).
    Status {
        /// The agent.
        agent: u32,
        /// The status word.
        status: u32,
    },
    /// Character notify `0x10..=0x12` (float, src), kind `id − 0x10`: the
    /// victim's pain sound (`footstep_sound::pain_intrinsic`) and, linked to an
    /// attacker's action, its contact hit (`footstep_sound::contact_source`).
    Damage {
        /// The victim.
        agent: u32,
        /// `sourceAgent`.
        source: u32,
        /// The health change, a fraction of the bar (negative for a hit).
        fraction: f32,
        /// `id − 0x10`: bit 1 critical.
        kind: u32,
        /// The action the effect linked to; `None`: no contact hit.
        contact: Option<crate::footstep_sound::ContactLink>,
    },
    /// 0.1 s before an attack's hit: the contact hit (the sound, the blow, the flinch) of a
    /// damage already linked to the attack, ahead of the rest of that damage, which no longer
    /// carries it.
    Contact {
        /// The victim.
        agent: u32,
        /// The damage's kind ([`Self::Damage`]'s).
        kind: u32,
        /// The attacker's action.
        contact: crate::footstep_sound::ContactLink,
    },
    /// Character notify `0x26` `(agent, src, miss kind)`: linked to an
    /// attacker's action as a hit is ([`Self::Damage`]), the miss sound and,
    /// for miss kind 0, the blow.
    Miss {
        /// The agent missed.
        agent: u32,
        /// The miss kind.
        kind: u32,
        /// The attacker's action the effect linked; `None`: no sound.
        contact: Option<crate::footstep_sound::ContactLink>,
    },
    /// Character notify `0x16` / `0x1C`: the emote
    /// (`agent_model::sequences::AgentAnimator::emote`).
    Emote {
        /// The agent.
        agent: u32,
        /// The model sequence id to play.
        emote: u32,
        /// `0`: a random variant; `n`: variant `(n − 1) % count`.
        variant: u32,
        /// The flags word ([`EMOTE_FLAG_LOOP`] for `0x1C`).
        flags: u32,
    },
    /// A cinematic's statements 50-53.
    CinematicSequence {
        /// The agent.
        agent: u32,
        /// The animation id (a model sequence id).
        anim: u32,
        /// 51 / 53: loop.
        looped: bool,
        /// 52 / 53: the variant (`0`: a roll).
        offset: u32,
    },
    /// Statement 54.
    CinematicSequenceStop {
        /// The agent.
        agent: u32,
    },
    /// Statement 44: `hide` unequips slots 0 and 1, else re-equips them from
    /// the agent's equipped items.
    WeaponsHide {
        /// The agent.
        agent: u32,
        /// Hide (non-zero byte) or show.
        hide: bool,
    },
    /// Statement 37: the agent's opacity moves to `target` over `ms`
    /// (`crate::cinematic::fade::CharFade`).
    FadeTarget {
        /// The agent.
        agent: u32,
        /// `pct / 100`.
        target: f32,
        /// The ramp, ms (0: at once).
        ms: u32,
    },
    /// A model deformer on the agent's model (`agent_model::deformer`): the
    /// cinematic's 55-58 and a speaker's lip sync.
    Deformer {
        /// The agent.
        agent: u32,
        /// The deformer sequence's id.
        id: u32,
        /// What to do.
        op: DeformerOp,
    },
}

/// The `SpellAdjust` notify ids (`agent_stats`:
/// energy `0x34`/`0x35`, health `0x37`/`0x38`).
const SPELL_ADJUST: [u32; 4] = [0x34, 0x35, 0x37, 0x38];

/// A [`CastView::Deformer`]'s order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DeformerOp {
    /// Adds a deformer `(model, id, weight, flags)`.
    Add {
        /// The weight (the double animation's).
        weight: f32,
        /// The sequence instance's flags.
        flags: u32,
    },
    /// Removes it `(model, id)`.
    Remove,
    /// Sets its offset `(model, id, f)`.
    Offset(f32),
}

/// A projectile's launch (`164 NotifyLaunchPoint`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missile {
    /// The target point.
    pub at: [f32; 2],
    /// Its plane.
    pub plane: u16,
    /// The flight time, seconds.
    pub flight: f32,
    /// The effect that flies.
    pub effect: u32,
    /// The word (the land trigger's parameter).
    pub word: u32,
}

/// One queued action and the effects linked to it: they play when the action is processed at
/// its trigger.
#[derive(Clone, Debug, PartialEq)]
struct Queued {
    action: Action,
    effects: Vec<EffectRef>,
}

/// An effect linked to an action: where it waits in its agent's effect
/// queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EffectRef {
    /// The agent whose effect queue holds it (`0` the global one).
    owner: u32,
    /// Its id in that queue.
    id: u64,
}

/// One effect in an agent's effect queue. The queue plays from its head while the head is not
/// linked to an action; a linked one waits until its action is processed, and everything behind
/// it waits with it.
#[derive(Clone, Debug, PartialEq)]
struct Pending {
    id: u64,
    /// Linked to an action.
    linked: bool,
    /// A stun, or a status update to dead: a damage of the same action does
    /// not flinch.
    stuns: bool,
    view: CastView,
}

/// One agent's queue and cast state.
#[derive(Clone, Debug, Default, PartialEq)]
struct AgentCast {
    queue: VecDeque<Queued>,
    /// The parked actions' linked effects, played when the trigger fires.
    parked_effects: Vec<EffectRef>,
    /// The parked actions themselves: effects still link to them until the trigger fires.
    parked_actions: Vec<Action>,
    /// The skill being cast.
    current: Option<SkillId>,
    /// The trigger's time, seconds on the feed's clock.
    trigger_at: Option<f64>,
    /// 0.1 s before an attack's hit: the contact hit of the last damage linked to the parked
    /// actions plays then.
    pre_at: Option<f64>,
    /// Executes parked on the trigger.
    parked: u32,
    /// The missiles among them, in order.
    missiles: Vec<Missile>,
    /// The attack interval and modifier (`53 AttackInterval`); `None` until one
    /// came (then `0`, `1.0`).
    interval: Option<(f32, f32)>,
    /// Since when the oldest action waits for the agent to get up.
    waits_since: Option<f64>,
}

/// The cast actions of every agent, and the global slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CastFeed {
    agents: BTreeMap<u32, AgentCast>,
    /// `None` = `+INF`.
    override_slot: Option<f32>,
    /// Raised and not yet taken.
    out: Vec<SkillUsage>,
    /// The caster animations raised and not yet taken
    /// ([`CastFeed::take_views`]).
    views: Vec<CastView>,
    /// The agents alerted by a cause no view carries: an execute, an execute-post, a spell
    /// adjust and the trigger (Assumed) ([`CastFeed::take_alerts`]).
    alerts: Vec<u32>,
    /// The emote latches.
    emote: EmoteLatches,
    /// The dual strike latch (global): the next attack or skill warmup takes it and clears it.
    dual_strike: bool,
    /// What a damage effect links through (`footstep_sound::ActionContext`).
    contact: crate::footstep_sound::ActionContext,
    /// Every agent's effect queue that waits on a linked effect (`0` the
    /// global agent's).
    effects: BTreeMap<u32, VecDeque<Pending>>,
    /// The next effect id.
    next_effect: u64,
    /// The agents whose actions wait until they are up again.
    down: BTreeMap<u32, Down>,
}

/// How long an agent is down.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Down {
    /// The seconds of a knockdown the clock has not seen yet.
    For(f32),
    /// The time it is up again, seconds on the feed's clock.
    Until(f64),
}

impl Down {
    /// The time it is up again, `now` being the clock.
    fn until(self, now: f64) -> f64 {
        match self {
            Self::For(seconds) => now + f64::from(seconds),
            Self::Until(until) => until,
        }
    }
}

/// The longest an action waits for its agent to get up, seconds.
const MAX_DOWN_WAIT: f64 = 6.0;

/// The most actions one agent's queue holds. **Eden's bound**: past it the
/// oldest goes (a feed that never advances cannot grow without bound).
pub const MAX_QUEUED: usize = 64;

/// The most effects linked to one action, or waiting on one agent's
/// trigger. **Eden's bound**: past it an effect plays at once (a `161`
/// stream cannot grow them without bound).
pub const MAX_LINKED_EFFECTS: usize = 64;

/// The global agent: the owner of the effect points' queue.
const GLOBAL_AGENT: u32 = 0;

/// The most effects one agent's effect queue holds. **Eden's bound**: past
/// it the queue plays through its head.
pub const MAX_WAITING_EFFECTS: usize = 256;

impl CastFeed {
    /// One dword or float notify for `agent` (the caster): `value` the dword,
    /// or the float's bits when `float`. Returns whether it was a cast id.
    pub fn notify(&mut self, id: u32, agent: u32, value: u32, float: bool) -> bool {
        self.notify_src(id, agent, 0, value, float)
    }

    /// [`CastFeed::notify`] with the `Src` messages' `sourceAgent` (`160` /
    /// `163`; `0` from `159` / `162`).
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per notify id, as the client's notify switch"
    )]
    pub fn notify_src(
        &mut self,
        id: u32,
        agent: u32,
        source: u32,
        value: u32,
        float: bool,
    ) -> bool {
        use crate::agent_model::stun;
        use crate::footstep_sound::{action as code, context_notify};
        let skill = SkillId(value);
        if !float {
            self.contact.notify(id, agent);
        }
        // A spell adjust raises the combat alert (Assumed: at once; the effect
        // may wait on a linked action). The stats keep their own arm
        // (`agent_stats`).
        if float && SPELL_ADJUST.contains(&id) {
            self.alerts.push(agent);
        }
        let action = match (id, float) {
            (notify::SPELL_OVERRIDE_TIME, true) => Action::Override(f32::from_bits(value)),
            (notify::SPELL_WARMUP, false) => Action::SpellWarmup { skill, source },
            (notify::SKILL_WARMUP, false) => Action::SkillWarmup {
                skill,
                dual: std::mem::take(&mut self.dual_strike),
            },
            (notify::ATTACK_WARMUP, false) => Action::AttackWarmup {
                dual: std::mem::take(&mut self.dual_strike),
            },
            (notify::ATTACK_FIZZLE, false) => Action::AttackFizzle,
            (notify::PICKUP, false) => Action::Pickup { item: value },
            (notify::DUAL_STRIKE, false) => {
                self.dual_strike = true;
                return true;
            }
            (notify::ATTACK_EXECUTE, false) => Action::Execute {
                code: code::ATTACK_EXECUTE,
            },
            (notify::SKILL_EXECUTE, false) => Action::Execute {
                code: code::SKILL_EXECUTE,
            },
            (notify::SPELL_EXECUTE, false) => Action::Execute {
                code: code::SPELL_EXECUTE,
            },
            (notify::ATTACK_EXECUTE_POST, false) => Action::Post {
                code: code::ATTACK_EXECUTE_POST,
            },
            (context_notify::SKILL_EXECUTE_POST, false) => Action::Post {
                code: code::SKILL_EXECUTE_POST,
            },
            (notify::SKILL_FIZZLE, false) => Action::Fizzle { spell: false },
            (notify::SPELL_FIZZLE, false) => Action::Fizzle { spell: true },
            (notify::SKILL_USED, false) => {
                self.out.push(SkillUsage::Used { agent, skill });
                return true;
            }
            (notify::SKILL_CANCEL | notify::SPELL_CANCEL, false) => {
                return true;
            }
            // Goes on the effect queue: no action.
            (notify::AURA_ON | notify::AURA_OFF, false) => {
                self.aura(agent, value, id == notify::AURA_ON);
                return true;
            }
            // The knockdown, and the interrupt, which is a short one: on the effect queue, no
            // action (`agent_model::stun`).
            (stun::NOTIFY_STUN, true) | (stun::NOTIFY_INTERRUPT, false) => {
                let duration = if float {
                    f32::from_bits(value)
                } else {
                    stun::INTERRUPT_SECONDS
                };
                self.push_linked(agent, CastView::Stun { agent, duration }, true);
                return true;
            }
            // The challenge bang on / off: no action, at once.
            (crate::npc_bang::notify::AVAILABLE | crate::npc_bang::notify::UNAVAILABLE, false) => {
                self.views.push(CastView::Bang {
                    agent,
                    bang: (id == crate::npc_bang::notify::AVAILABLE).then_some(value),
                });
                return true;
            }
            (id, true) if crate::floaters::notify::DAMAGE.contains(&id) => {
                // Links to the first queued action of the damaging agent's type; the parked
                // actions are the oldest.
                let contact = self.link_contact();
                let view = CastView::Damage {
                    agent,
                    source,
                    fraction: f32::from_bits(value),
                    kind: id.saturating_sub(DAMAGE_KIND_BASE),
                    contact,
                };
                self.push_linked(agent, view, false);
                return true;
            }
            // A miss, linked as a hit is.
            (crate::floaters::notify::MISS, false) => {
                let contact = self.link_contact();
                let view = CastView::Miss {
                    agent,
                    kind: value,
                    contact,
                };
                self.push_linked(agent, view, false);
                return true;
            }
            (notify::EFFECT | notify::EFFECT_SELF, false) => {
                let source = if id == notify::EFFECT_SELF {
                    agent
                } else {
                    source
                };
                let view = CastView::Effect {
                    agent,
                    source,
                    effect: value,
                };
                self.push_linked(agent, view, false);
                return true;
            }
            (notify::EMOTE_FLAGS..=notify::EMOTE_ZAISHEN, false) => {
                let latches = &mut self.emote;
                let latch = match id {
                    notify::EMOTE_FLAGS => &mut latches.flags,
                    notify::EMOTE_VARIANT => &mut latches.variant,
                    notify::EMOTE_AION => &mut latches.aion,
                    notify::EMOTE_RANK => &mut latches.rank,
                    _ => &mut latches.zaishen,
                };
                *latch = value;
                return true;
            }
            (notify::EMOTE | notify::EMOTE_LOOP, false) => {
                let latches = std::mem::take(&mut self.emote);
                // `0x16`: rank, then Zaishen, then Aion, else the plain emote.
                // The three title emotes are not played.
                let plain = id == notify::EMOTE_LOOP
                    || (latches.rank == 0 && latches.zaishen == 0 && latches.aion == 0);
                if plain {
                    let flags = if id == notify::EMOTE_LOOP {
                        latches.flags | EMOTE_FLAG_LOOP
                    } else {
                        latches.flags
                    };
                    self.views.push(CastView::Emote {
                        agent,
                        emote: value,
                        variant: latches.variant,
                        flags,
                    });
                } else {
                    tracing::debug!(agent, "a title emote (rank, Zaishen, Aion) is not played");
                }
                return true;
            }
            _ => return false,
        };
        self.enqueue(agent, action);
        true
    }

    /// Puts `action` behind `agent`'s queue ([`MAX_QUEUED`]).
    fn enqueue(&mut self, agent: u32, action: Action) {
        let a = self.agents.entry(agent).or_default();
        let dropped = if a.queue.len() >= MAX_QUEUED {
            a.queue.pop_front()
        } else {
            None
        };
        a.queue.push_back(Queued {
            action,
            effects: Vec::new(),
        });
        // A dropped action's effects play rather than hold their queues.
        if let Some(dropped) = dropped {
            self.process_effects(dropped.effects);
        }
    }

    /// `53 AttackInterval`: `agent`'s attack interval and modifier. Neither may be zero; a zero
    /// is refused.
    pub fn set_attack_interval(&mut self, agent: u32, interval: f32, modifier: f32) {
        if interval == 0.0 || modifier == 0.0 {
            tracing::debug!(
                agent,
                interval,
                modifier,
                "53 AttackInterval with a zero refused"
            );
            return;
        }
        self.agents.entry(agent).or_default().interval = Some((interval, modifier));
    }

    /// OURS: `agent`'s attack interval and modifier, for scripts; `None` until
    /// `53 AttackInterval`.
    #[must_use]
    pub fn attack_interval(&self, agent: u32) -> Option<(f32, f32)> {
        self.agents.get(&agent)?.interval
    }

    /// `164 NotifyLaunchPoint`: a missile on `agent`'s queue.
    pub fn missile_execute(&mut self, agent: u32, missile: Missile) {
        self.enqueue(agent, Action::MissileExecute(missile));
        self.contact
            .set(agent, crate::footstep_sound::action::MISSILE_EXECUTE);
    }

    /// `167 NotifyProjectileLand`: a landing with the damage type. **Eden's**: a gadget's
    /// landing is not told apart.
    pub fn missile_land(&mut self, agent: u32, damage: u32) {
        self.enqueue(agent, Action::MissileLand { damage });
        self.contact
            .set(agent, crate::footstep_sound::action::MISSILE_LAND);
    }

    /// `161 NotifyEffectPoint`: it links to the first queued action of the linked agent and then
    /// plays when that action is processed at its trigger; with nothing linked it plays at
    /// once. E.g. a catapult's impact (151) after its `167` landing waits for the landing.
    pub fn effect_point(
        &mut self,
        agent: u32,
        at: [f32; 2],
        plane: u16,
        effect: u32,
        duration: u8,
    ) {
        let view = CastView::EffectPoint {
            agent,
            at,
            plane,
            effect,
            duration,
        };
        // The global agent's queue, played at once when not linked.
        self.push_linked(GLOBAL_AGENT, view, false);
    }

    /// The parked or queued action the effect in context links to.
    fn link_contact(&mut self) -> Option<crate::footstep_sound::ContactLink> {
        let agents = &self.agents;
        self.contact.link(|attacker, wanted| {
            let a = agents.get(&attacker)?;
            a.parked_actions
                .iter()
                .chain(a.queue.iter().map(|q| &q.action))
                .find_map(|action| action.linked(wanted))
        })
    }

    /// Puts `view` on `owner`'s effect queue: linked to an action, it waits with that action (a
    /// parked one's until its trigger, a queued one's until it is processed), and `owner`'s
    /// later effects wait behind it. With nothing linked it plays at once, unless `owner`'s
    /// queue already waits. `stuns`: [`Pending::stuns`].
    fn push_linked(&mut self, owner: u32, view: CastView, stuns: bool) {
        let agents = &self.agents;
        let mut linked = None;
        let _ = self.contact.link(|attacker, wanted| {
            let a = agents.get(&attacker)?;
            // A parked action's effects wait for its trigger (`fire`).
            let at = if a.parked_actions.iter().any(|p| p.linked(wanted).is_some()) {
                None
            } else {
                Some(
                    a.queue
                        .iter()
                        .position(|q| q.action.linked(wanted).is_some())?,
                )
            };
            linked = Some((attacker, at));
            Some(0)
        });
        let id = self.next_effect;
        let effects = linked.and_then(|(attacker, at)| {
            let a = self.agents.get_mut(&attacker)?;
            match at {
                None => Some(&mut a.parked_effects),
                Some(at) => a.queue.get_mut(at).map(|q| &mut q.effects),
            }
        });
        let linked = match effects {
            Some(effects) if effects.len() < MAX_LINKED_EFFECTS => {
                effects.push(EffectRef { owner, id });
                true
            }
            _ => false,
        };
        // The global agent's unlinked effect is processed at once.
        let waiting = owner != GLOBAL_AGENT && self.effects.contains_key(&owner);
        if !linked && !waiting {
            self.play(view);
            return;
        }
        self.next_effect = self.next_effect.wrapping_add(1);
        if self
            .effects
            .get(&owner)
            .is_some_and(|q| q.len() >= MAX_WAITING_EFFECTS)
            && let Some(head) = self.effects.get(&owner).and_then(VecDeque::front)
        {
            let head = head.id;
            self.process_until(owner, head);
        }
        self.effects.entry(owner).or_default().push_back(Pending {
            id,
            linked,
            stuns,
            view,
        });
        // A full queue just played through may have nothing left to wait on.
        self.process_until(owner, u64::MAX);
    }

    /// Processes `owner`'s effect queue through the effect `id` (the earlier
    /// ones first, linked or not), then on while its head is not linked.
    /// A damage before `id` does not flinch when a stun or a death before
    /// `id` came with it.
    fn process_until(&mut self, owner: u32, id: u64) {
        let Some(queue) = self.effects.get_mut(&owner) else {
            return;
        };
        let mut played = Vec::new();
        if let Some(at) = queue.iter().position(|p| p.id == id) {
            if queue.iter().take(at).any(|p| p.stuns)
                && let Some(CastView::Damage { kind, .. }) = queue
                    .iter_mut()
                    .take(at)
                    .rev()
                    .map(|p| &mut p.view)
                    .find(|v| matches!(v, CastView::Damage { .. }))
            {
                *kind |= crate::footstep_sound::DAMAGE_FLAG_NO_FLINCH;
            }
            played.extend(queue.drain(..=at));
        }
        while queue.front().is_some_and(|p| !p.linked) {
            played.extend(queue.pop_front());
        }
        if queue.is_empty() {
            self.effects.remove(&owner);
        }
        for p in played {
            self.play(p.view);
        }
    }

    /// An effect plays: its view goes out, and a knockdown holds its agent's actions.
    fn play(&mut self, view: CastView) {
        if let CastView::Stun { agent, duration } = view {
            self.down.insert(agent, Down::For(duration));
        }
        self.views.push(view);
    }

    /// Whether `agent` is down at `now`.
    fn is_down(&mut self, agent: u32, now: f64) -> bool {
        let Some(down) = self.down.get_mut(&agent) else {
            return false;
        };
        let until = down.until(now);
        *down = Down::Until(until);
        now < until
    }

    /// An action's linked effects, in order, each through its queue.
    fn process_effects(&mut self, effects: Vec<EffectRef>) {
        for r in effects {
            self.process_until(r.owner, r.id);
        }
    }

    /// `240` / `241`: `agent`'s status word, for its model (on its effect
    /// queue; `init` for `240`).
    pub fn status(&mut self, agent: u32, status: u32, init: bool) {
        let dies = !init && status & crate::agent_model::death::STATUS_DEAD != 0;
        self.push_linked(agent, CastView::Status { agent, status }, dies);
    }

    /// An aura on or off, from the notify or from a change of worn costume
    /// (`crate::agent_model::dress::costume_aura_changes`); on the agent's effect queue as
    /// `0x06` / `0x07` are.
    pub fn aura(&mut self, agent: u32, aura: u32, on: bool) {
        self.push_linked(agent, CastView::Aura { agent, aura, on }, false);
    }

    /// An agent left: its state goes. The effects its actions held play; its
    /// own waiting effects go.
    pub fn remove(&mut self, agent: u32) {
        if let Some(a) = self.agents.remove(&agent) {
            self.process_effects(a.parked_effects);
            for q in a.queue {
                self.process_effects(q.effects);
            }
        }
        self.effects.remove(&agent);
        self.down.remove(&agent);
    }

    /// Keeps only the agents `keep` admits (the rest left).
    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        let gone: Vec<u32> = self
            .agents
            .keys()
            .chain(self.effects.keys())
            .chain(self.down.keys())
            .copied()
            .filter(|&a| a != GLOBAL_AGENT && !keep(a))
            .collect();
        for agent in gone {
            self.remove(agent);
        }
    }

    /// Forgets everything (a map change).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The caster animations raised since the last call, in order (each
    /// with the [`SkillUsage`] of the same step; [`CastFeed::advance`]).
    pub fn take_views(&mut self) -> Vec<CastView> {
        std::mem::take(&mut self.views)
    }

    /// The alerted agents since the last call (the
    /// combat state, `qol::agent_appearance`), oldest first.
    pub fn take_alerts(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.alerts)
    }

    /// The skill `agent` is casting, if any.
    #[must_use]
    pub fn current(&self, agent: u32) -> Option<SkillId> {
        self.agents.get(&agent).and_then(|a| a.current)
    }

    /// Processes every queue at `now` (seconds): due triggers fire, then
    /// actions run until a parked execute blocks. Returns the messages
    /// raised since the last call, in order.
    pub fn advance(&mut self, now: f64, rows: &dyn SkillRows) -> Vec<SkillUsage> {
        // Every knockdown counts from here, also that of an agent without an action.
        self.down.retain(|_, down| {
            let until = down.until(now);
            *down = Down::Until(until);
            now < until
        });
        let ids: Vec<u32> = self.agents.keys().copied().collect();
        for agent in ids {
            self.run(agent, now, rows);
        }
        std::mem::take(&mut self.out)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one agent's action queue run, step by step as the client's"
    )]
    fn run(&mut self, agent: u32, now: f64, rows: &dyn SkillRows) {
        let Some(mut a) = self.agents.remove(&agent) else {
            return;
        };
        let was_down = self.is_down(agent, now);
        for _ in 0..BATCH_CAP {
            if a.pre_at.is_some_and(|t| t <= now) {
                a.pre_at = None;
                self.execute_pre(agent, &a);
                continue;
            }
            if a.trigger_at.is_some_and(|t| t <= now) {
                a.trigger_at = None;
                self.fire(agent, &mut a);
                continue;
            }
            if a.parked > 0 || !a.missiles.is_empty() {
                break;
            }
            let Some(next) = a.queue.front() else {
                break;
            };
            // An agent that is down starts nothing until it is up again. An execute right behind
            // the action that brought it down still comes.
            let executes = matches!(
                next.action,
                Action::Execute { .. } | Action::MissileExecute(_) | Action::Post { .. }
            );
            if (was_down || !executes) && self.is_down(agent, now) {
                if now - *a.waits_since.get_or_insert(now) <= MAX_DOWN_WAIT {
                    break;
                }
                self.down.remove(&agent);
            }
            a.waits_since = None;
            let Some(Queued { action, effects }) = a.queue.pop_front() else {
                break;
            };
            // A parked action's linked effects wait for its trigger (`fire`);
            // any other's play as it is processed.
            let (parked_effects, now_effects) =
                if matches!(action, Action::Execute { .. } | Action::MissileExecute(_)) {
                    if a.parked_actions.len() < MAX_QUEUED {
                        a.parked_actions.push(action);
                    }
                    (effects, Vec::new())
                } else {
                    (Vec::new(), effects)
                };
            let room = MAX_LINKED_EFFECTS.saturating_sub(a.parked_effects.len());
            let mut parked_effects = parked_effects;
            if parked_effects.len() > room {
                let over = parked_effects.split_off(room);
                self.process_effects(over);
            }
            a.parked_effects.extend(parked_effects);
            match action {
                Action::Override(v) => self.override_slot = Some(v),
                Action::SpellWarmup { skill, source } => {
                    let row = rows.row(skill).unwrap_or_default();
                    let d = self.override_slot.take().unwrap_or(row.activation);
                    self.warmup(agent, &mut a, skill, d, now);
                    self.views.push(CastView::SpellWarmup {
                        agent,
                        skill,
                        duration: d,
                        foreign_target: source != 0 && source != agent,
                        kind: row.kind,
                        flags: row.flags,
                        animations: row.animations,
                        cast_effect: row.cast_effect,
                    });
                }
                Action::SkillWarmup { skill, dual } => {
                    let d = activation(rows, skill);
                    self.warmup(agent, &mut a, skill, d, now);
                    let row = rows.row(skill).unwrap_or_default();
                    self.views.push(CastView::SkillWarmup {
                        agent,
                        skill,
                        duration: d,
                        kind: row.kind,
                        cast_effect: row.cast_effect,
                    });
                    if row.kind == crate::agent_model::cast::SKILL_TYPE_ATTACK {
                        let (interval, modifier) = a.interval.unwrap_or(NO_INTERVAL);
                        let d = crate::agent_model::attack::skill_duration(
                            row.activation,
                            interval,
                            modifier,
                            dual,
                        );
                        // Triggers as an auto-attack's: the execute at the swing's hit, the
                        // contact 0.1 s before it.
                        let hit = crate::agent_model::attack::hit_time(d, dual);
                        let pre = crate::agent_model::attack::execute_pre_time(d, dual);
                        a.trigger_at = Some(now + f64::from(hit));
                        a.pre_at = Some(now + f64::from(pre));
                        tracing::debug!(agent, ?skill, d, hit, pre, "attack skill swing");
                        self.views.push(CastView::Attack {
                            agent,
                            duration: d,
                            dual,
                            skill: Some(row.animations),
                        });
                    }
                }
                Action::AttackWarmup { dual } => {
                    // No interval yet: no swing.
                    if let Some((interval, modifier)) = a.interval {
                        let d =
                            crate::agent_model::attack::attack_duration(interval, modifier, dual);
                        let hit = crate::agent_model::attack::hit_time(d, dual);
                        a.trigger_at = Some(now + f64::from(hit));
                        let pre = crate::agent_model::attack::execute_pre_time(d, dual);
                        a.pre_at = Some(now + f64::from(pre));
                        tracing::debug!(agent, interval, modifier, d, hit, pre, "attack swing");
                        self.views.push(CastView::Attack {
                            agent,
                            duration: d,
                            dual,
                            skill: None,
                        });
                    } else {
                        tracing::debug!(agent, "attack warmup before 53 AttackInterval");
                    }
                }
                Action::AttackFizzle => {
                    a.trigger_at = None;
                    a.pre_at = None;
                    self.views.push(CastView::AttackFizzle { agent });
                }
                // An execute-post alerts.
                Action::Post { .. } => self.alerts.push(agent),
                Action::MissileLand { .. } => {}
                Action::Execute { .. } => {
                    // An execute alerts.
                    self.alerts.push(agent);
                    a.parked = a.parked.saturating_add(1);
                    if a.trigger_at.is_none() {
                        self.fire(agent, &mut a);
                    }
                }
                Action::Pickup { item } => {
                    self.views.push(CastView::Pickup { agent, item });
                }
                Action::MissileExecute(missile) => {
                    a.missiles.push(missile);
                    if a.trigger_at.is_none() {
                        self.fire(agent, &mut a);
                    }
                }
                Action::Fizzle { spell } => {
                    self.override_slot = None;
                    a.trigger_at = None;
                    if !spell {
                        a.pre_at = None;
                    }
                    let skill = a.current.take().unwrap_or(SkillId::NONE);
                    self.out.push(SkillUsage::Interrupted { agent, skill });
                    self.views.push(CastView::Fizzle { agent, spell });
                }
            }
            self.process_effects(now_effects);
        }
        self.agents.insert(agent, a);
    }

    fn warmup(&mut self, agent: u32, a: &mut AgentCast, skill: SkillId, d: f32, now: f64) {
        a.current = Some(skill);
        // A wire override that is no time a cast can take (infinite, NaN or
        // past an hour) arms no trigger: the execute fires when it comes
        // instead of parking the agent's queue for good.
        a.trigger_at = (INSTANT_THRESHOLD..=MAX_CAST_SECONDS)
            .contains(&d)
            .then(|| now + f64::from(d));
        self.out.push(SkillUsage::Warmup {
            agent,
            skill,
            duration: d,
        });
    }

    /// 0.1 s before the hit: the last damage linked to the parked actions plays its contact hit
    /// now (the sound, the blow, the flinch) and keeps the rest for the trigger; its own
    /// contact hit is then not played again. A stun or a death linked to the same actions keeps
    /// the hit from flinching.
    fn execute_pre(&mut self, agent: u32, a: &AgentCast) {
        let mut last = None;
        let mut stuns = false;
        for r in &a.parked_effects {
            let Some(p) = self
                .effects
                .get(&r.owner)
                .and_then(|q| q.iter().find(|p| p.id == r.id))
            else {
                continue;
            };
            stuns |= p.stuns;
            if matches!(p.view, CastView::Damage { .. }) {
                last = Some(*r);
            }
        }
        let Some(r) = last else {
            return;
        };
        let Some(CastView::Damage {
            agent: victim,
            kind,
            contact,
            ..
        }) = self
            .effects
            .get_mut(&r.owner)
            .and_then(|q| q.iter_mut().find(|p| p.id == r.id))
            .map(|p| &mut p.view)
        else {
            return;
        };
        if stuns {
            *kind |= crate::footstep_sound::DAMAGE_FLAG_NO_FLINCH;
        }
        if let Some(link) = contact.take() {
            let (victim, kind) = (*victim, *kind);
            tracing::debug!(
                attacker = agent,
                victim,
                kind,
                "contact hit at the execute-pre"
            );
            self.views.push(CastView::Contact {
                agent: victim,
                kind,
                contact: link,
            });
        }
    }

    /// The trigger: one `Executed` per parked execute; the current skill cleared. With nothing
    /// parked the skill stays, so a late execute still names it (one that arrives late is shown
    /// at once; Assumed).
    fn fire(&mut self, agent: u32, a: &mut AgentCast) {
        // The trigger alerts.
        self.alerts.push(agent);
        // Parked missiles launch.
        for missile in a.missiles.drain(..) {
            self.views.push(CastView::Missile { agent, missile });
        }
        // The parked actions' effects play, then the actions go.
        let effects = std::mem::take(&mut a.parked_effects);
        self.process_effects(effects);
        a.parked_actions.clear();
        if a.parked == 0 {
            return;
        }
        let skill = a.current.take().unwrap_or(SkillId::NONE);
        for _ in 0..a.parked {
            self.out.push(SkillUsage::Executed { agent, skill });
        }
        a.parked = 0;
    }
}

/// The skill's activation, 0 for an unknown skill.
fn activation(rows: &dyn SkillRows, skill: SkillId) -> f32 {
    rows.row(skill).map_or(0.0, |r| r.activation)
}

/// The progress's action skins a row draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntrySkin {
    /// Skin 0, purple (205419).
    Interrupted = 0,
    /// Skin 2, orange (205421).
    Executed = 2,
    /// Skin 3, green (205422).
    Casting = 3,
}

/// The first warmup key.
pub const WARMUP_KEY_FIRST: u32 = 0x200_0000;
/// The first instant key.
pub const INSTANT_KEY_FIRST: u32 = 0x100_0000;
/// A row lives its cast time plus this, seconds.
pub const ROW_LINGER: f32 = 5.0;
/// Then fades out over this.
pub const ROW_FADE_OUT: f32 = 1.0;
/// It fades in over this.
pub const ROW_FADE_IN: f32 = 0.1;
/// The entry's fill rate, range units (ms) per second.
pub const FILL_RATE: f32 = 1000.0;

/// One skill progress row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UsageEntry {
    /// The skill.
    pub skill: SkillId,
    /// The range, ms (`round(d × 1000)`; 1 for an instant use).
    pub range_ms: u32,
    /// The position when [`Self::since`] was set, range units.
    pos: f32,
    /// Fill rate, range units per second (0 frozen).
    pub rate: f32,
    /// The skin.
    pub skin: EntrySkin,
    /// When `pos` held, seconds.
    since: f64,
    /// Created at, seconds.
    created: f64,
    /// The timer's end (`created + d + 5`), seconds.
    expires: f64,
    /// A row in the instant band (keys from `0x1000000`): it is placed at
    /// `(s/2, −s/2)`, `s = min(w, h)`; a warmup row (`0x2000000` band) at the
    /// origin. Both take the frame's whole size.
    pub boost_row: bool,
    /// When the row flashed (executed, instant use or interrupted), seconds; `None`: never.
    flashed: Option<f64>,
}

/// The flash's fade in, to [`FLASH_PEAK`].
pub const FLASH_IN: f32 = 0.2;
/// The flash's peak alpha (`0.8`).
pub const FLASH_PEAK: f32 = 0.8;
/// The flash's fade out after the peak (`1.1`).
pub const FLASH_OUT: f32 = 1.1;

impl UsageEntry {
    /// The fill, `0..=1`, at `now`.
    #[must_use]
    pub fn fraction(&self, now: f64) -> f32 {
        if self.range_ms == 0 {
            return 1.0;
        }
        #[allow(clippy::cast_possible_truncation, reason = "a frame's seconds")]
        let dt = (now - self.since).max(0.0) as f32;
        #[allow(clippy::cast_precision_loss, reason = "a cast's milliseconds")]
        let range = self.range_ms as f32;
        ((self.pos + self.rate * dt) / range).clamp(0.0, 1.0)
    }

    /// The row's opacity at `now` (fade in, then out after the timer).
    #[must_use]
    pub fn alpha(&self, now: f64) -> f32 {
        #[allow(clippy::cast_possible_truncation, reason = "a frame's seconds")]
        let since = (now - self.created) as f32;
        #[allow(clippy::cast_possible_truncation, reason = "a frame's seconds")]
        let past = (now - self.expires) as f32;
        if past > 0.0 {
            (1.0 - past / ROW_FADE_OUT).clamp(0.0, 1.0)
        } else {
            (since / ROW_FADE_IN).clamp(0.0, 1.0)
        }
    }

    /// The flash's alpha at `now` (a fade `0 → 0.8` over
    /// 0.2 s, then on its timer `→ 0` over 1.1 s); `0` without one.
    #[must_use]
    pub fn flash(&self, now: f64) -> f32 {
        let Some(at) = self.flashed else {
            return 0.0;
        };
        #[allow(clippy::cast_possible_truncation, reason = "a frame's seconds")]
        let t = (now - at) as f32;
        if t < 0.0 {
            0.0
        } else if t < FLASH_IN {
            FLASH_PEAK * t / FLASH_IN
        } else {
            (FLASH_PEAK * (1.0 - (t - FLASH_IN) / FLASH_OUT)).max(0.0)
        }
    }

    /// A warmup row as the skill monitor makes one (range `round(d × 1000)`, rate 1000, skin
    /// 3), for the cast bar (`crate::skill_warmup`); its own window fades it.
    #[must_use]
    pub fn warmup(skill: SkillId, duration: f32, now: f64) -> Self {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a cast time in ms, clamped"
        )]
        let range_ms = (duration * 1000.0).round().clamp(1.0, 1.0e9) as u32;
        Self {
            skill,
            range_ms,
            pos: 0.0,
            rate: FILL_RATE,
            skin: EntrySkin::Casting,
            since: now,
            created: now,
            expires: now + f64::from(duration + ROW_LINGER),
            boost_row: false,
            flashed: None,
        }
    }

    /// Executed: skin 2 and the flash; the fill runs on.
    pub fn execute(&mut self, now: f64) {
        self.skin = EntrySkin::Executed;
        self.flashed = Some(now);
    }

    /// Interrupted: the fill stops, skin 0, the flashes.
    pub fn interrupt(&mut self, now: f64) {
        self.hold(now, 0.0);
        self.skin = EntrySkin::Interrupted;
        self.flashed = Some(now);
    }

    /// Freezes the fill where it is at `now`, then sets the rate.
    fn hold(&mut self, now: f64, rate: f32) {
        #[allow(clippy::cast_precision_loss, reason = "a cast's milliseconds")]
        let range = self.range_ms as f32;
        self.pos = self.fraction(now) * range;
        self.since = now;
        self.rate = rate;
    }
}

/// One agent's skill monitor: its rows by key.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentSkillMonitor {
    next_warmup: u32,
    next_instant: u32,
    /// The last warmup's key, until an execute or a fizzle ends it.
    pending: Option<u32>,
    /// Rows by key, with their layer (creation order).
    entries: BTreeMap<u32, (u64, UsageEntry)>,
    layer: u64,
}

impl Default for AgentSkillMonitor {
    fn default() -> Self {
        Self {
            next_warmup: WARMUP_KEY_FIRST,
            next_instant: INSTANT_KEY_FIRST,
            pending: None,
            entries: BTreeMap::new(),
            layer: 0,
        }
    }
}

/// The key after `key` in its band (wrapping at the band's top).
const fn next_key(key: u32, first: u32) -> u32 {
    let next = key.wrapping_add(1);
    if next >= first.saturating_mul(2) {
        first
    } else {
        next
    }
}

impl AgentSkillMonitor {
    fn create(&mut self, key: u32, skill: SkillId, duration: f32, now: f64) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a cast time in ms, clamped"
        )]
        let range_ms = (duration * 1000.0).round().clamp(0.0, 1.0e9) as u32;
        let instant = duration == 0.0;
        let entry = UsageEntry {
            skill,
            range_ms: if instant { 1 } else { range_ms },
            pos: if instant { 1.0 } else { 0.0 },
            rate: if instant { 0.0 } else { FILL_RATE },
            skin: if instant {
                EntrySkin::Executed
            } else {
                EntrySkin::Casting
            },
            since: now,
            created: now,
            expires: now + f64::from(duration + ROW_LINGER),
            boost_row: key < WARMUP_KEY_FIRST,
            // An instant use flashes at once.
            flashed: instant.then_some(now),
        };
        self.layer = self.layer.wrapping_add(1);
        self.entries.insert(key, (self.layer, entry));
    }

    /// One message for this agent at `now`.
    fn apply(&mut self, usage: SkillUsage, now: f64) {
        match usage {
            SkillUsage::Warmup {
                skill, duration, ..
            } => {
                let key = self.next_warmup;
                self.next_warmup = next_key(key, WARMUP_KEY_FIRST);
                self.pending = Some(key);
                self.create(key, skill, duration, now);
            }
            SkillUsage::Used { skill, .. } => {
                let key = self.next_instant;
                self.next_instant = next_key(key, INSTANT_KEY_FIRST);
                self.create(key, skill, 0.0, now);
            }
            SkillUsage::Executed { skill, .. } | SkillUsage::Interrupted { skill, .. } => {
                if skill.is_none() {
                    return;
                }
                let Some(key) = self.pending.take() else {
                    return;
                };
                let Some((_, e)) = self.entries.get_mut(&key) else {
                    return;
                };
                if matches!(usage, SkillUsage::Executed { .. }) {
                    // Executed: skin 2 and the flash; the fill runs on.
                    e.skin = EntrySkin::Executed;
                } else {
                    // Interrupted: the fill stops where it is; skin 0 and the two interrupt
                    // flashes.
                    e.hold(now, 0.0);
                    e.skin = EntrySkin::Interrupted;
                }
                e.flashed = Some(now);
            }
        }
    }

    /// Rows whose fade ended go.
    fn expire(&mut self, now: f64) {
        self.entries
            .retain(|_, (_, e)| now < e.expires + f64::from(ROW_FADE_OUT));
    }

    /// The rows, oldest layer first (the newest draws on top).
    #[must_use]
    pub fn rows(&self) -> Vec<UsageEntry> {
        let mut v: Vec<_> = self.entries.values().copied().collect();
        v.sort_by_key(|(layer, _)| *layer);
        v.into_iter().map(|(_, e)| e).collect()
    }

    /// Whether any row is left.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The skill monitors of every agent that cast, one shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkillMonitors {
    /// The manual target.
    pub shown: Option<u32>,
    per_agent: BTreeMap<u32, AgentSkillMonitor>,
}

impl SkillMonitors {
    /// One message at `now`. `Warmup` / `Used` create the agent's monitor;
    /// `Executed` / `Interrupted` reach only an existing one.
    pub fn apply(&mut self, usage: SkillUsage, now: f64) {
        let agent = usage.agent();
        let m = match usage {
            SkillUsage::Warmup { .. } | SkillUsage::Used { .. } => {
                self.per_agent.entry(agent).or_default()
            }
            _ => match self.per_agent.get_mut(&agent) {
                Some(m) => m,
                None => return,
            },
        };
        m.apply(usage, now);
    }

    /// An agent left scope; its monitor goes.
    pub fn remove(&mut self, agent: u32) {
        self.per_agent.remove(&agent);
    }

    /// Keeps only the agents `keep` admits (the rest left scope).
    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        self.per_agent.retain(|&a, _| keep(a));
    }

    /// The shown monitor's rows at `now`, oldest first; expired rows go.
    pub fn shown_rows(&mut self, now: f64) -> Vec<UsageEntry> {
        for m in self.per_agent.values_mut() {
            m.expire(now);
        }
        self.shown
            .and_then(|a| self.per_agent.get(&a))
            .map_or_default(AgentSkillMonitor::rows)
    }

    /// Whether the shown monitor has rows (it keeps animating).
    #[must_use]
    pub fn animating(&self) -> bool {
        self.shown
            .and_then(|a| self.per_agent.get(&a))
            .is_some_and(|m| !m.is_empty())
    }

    /// Forgets everything (a map change).
    pub fn clear(&mut self) {
        self.per_agent.clear();
    }

    /// A left press on the shown monitor's row of `skill`: with the alert
    /// modifier (`alert`), `CtoS 36 OrderAlertSkillUsage {agent, skill}` for
    /// the monitor's agent. Without it the press does nothing: it neither
    /// targets nor selects. `(agent, skill)` to send.
    #[must_use]
    pub fn row_pressed(&self, skill: SkillId, alert: bool) -> Option<(u32, SkillId)> {
        self.shown.filter(|_| alert).map(|agent| (agent, skill))
    }
}

#[cfg(test)]
mod tests;
