//! OURS: what agents do, as the server tells it, for a Python script
//! (`eden-python`): the messages Py4GW's own capture records.

use eden_link::game::{ItemMessage, SkillMessage};

/// The most kept; the oldest go first.
const CAPACITY: usize = 1000;

/// One message about an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptEvent {
    /// `n` a whole number, `f` a float; `s` a skill ordered, `r` its recharge
    /// begun, `d` its recharge done.
    pub feed: char,
    /// The notify's kind; of a skill, the skill.
    pub id: u32,
    /// The agent.
    pub agent: u32,
    /// The other agent, 0 for none.
    pub other: u32,
    /// The value, or a float's bits.
    pub value: u32,
}

/// The messages since the last frame. Nothing is kept until a script asks.
#[derive(Debug, Default)]
pub(super) struct ScriptEvents {
    pub(super) on: bool,
    kept: std::collections::VecDeque<ScriptEvent>,
}

impl ScriptEvents {
    fn keep(&mut self, event: ScriptEvent) {
        if self.on {
            if self.kept.len() >= CAPACITY {
                self.kept.pop_front();
            }
            self.kept.push_back(event);
        }
    }

    pub(super) fn item(&mut self, message: &ItemMessage) {
        if let ItemMessage::AgentNotify {
            id,
            agent,
            src,
            value,
            float,
        } = *message
        {
            self.keep(ScriptEvent {
                feed: if float { 'f' } else { 'n' },
                id,
                agent,
                other: src,
                value,
            });
        }
    }

    pub(super) fn skill(&mut self, message: &SkillMessage) {
        let (feed, agent, key, value) = match message {
            SkillMessage::OrderIssue { agent, key } => ('s', agent, key, 0),
            SkillMessage::Recharge {
                agent,
                key,
                seconds,
            } => ('r', agent, key, *seconds),
            SkillMessage::RechargeComplete { agent, key } => ('d', agent, key, 0),
            _ => return,
        };
        self.keep(ScriptEvent {
            feed,
            id: key.skill.0,
            agent: agent.0,
            other: 0,
            value,
        });
    }
}

impl super::WorldUi {
    /// The messages since the last call, in the order they came.
    pub fn take_script_events(&mut self) -> Vec<ScriptEvent> {
        self.script_events.kept.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use eden_link::game::ItemMessage;

    #[test]
    fn events_are_kept_only_for_a_script_that_asked() {
        let mut ui = super::super::WorldUi::default();
        let hit = |value| ItemMessage::AgentNotify {
            id: 16,
            agent: 7,
            src: 8,
            value,
            float: true,
        };
        ui.script_events.item(&hit(1));
        assert_eq!(ui.take_script_events().len(), 0);
        ui.script_events.on = true;
        for value in 0..1005 {
            ui.script_events.item(&hit(value));
        }
        let kept = ui.take_script_events();
        assert_eq!((kept.len(), kept[0].value, kept[0].feed), (1000, 5, 'f'));
        assert_eq!(ui.take_script_events().len(), 0);
    }
}
