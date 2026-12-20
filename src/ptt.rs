//! Push-to-talk state machine, independent of the OS keyboard hook.
//!
//! Rules:
//! - Pressing the trigger starts recording; OS key-repeat while held is ignored.
//! - Any other key pressed while the trigger is held cancels (it was a shortcut like Ctrl+C).
//! - Releasing the trigger finishes, unless it was held for less than `min_hold` (a tap).

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyEvent {
    TriggerDown,
    TriggerUp,
    OtherDown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Start,
    Cancel,
    Finish,
    Ignore,
}

enum State {
    Idle,
    Recording(Instant),
    /// Trigger still held after a cancel; wait for its release.
    Cancelled,
}

pub struct PushToTalk {
    min_hold: Duration,
    state: State,
}

impl PushToTalk {
    pub fn new(min_hold: Duration) -> Self {
        Self {
            min_hold,
            state: State::Idle,
        }
    }

    pub fn on(&mut self, event: KeyEvent, now: Instant) -> Action {
        use {Action::*, KeyEvent::*, State::*};
        let (next, action) = match (&self.state, event) {
            (Idle, TriggerDown) => (Recording(now), Start),
            (Recording(_), OtherDown) => (Cancelled, Cancel),
            (Recording(since), TriggerUp) if now - *since < self.min_hold => (Idle, Cancel),
            (Recording(_), TriggerUp) => (Idle, Finish),
            (Cancelled, TriggerUp) => (Idle, Ignore),
            _ => return Ignore,
        };
        self.state = next;
        action
    }
}
