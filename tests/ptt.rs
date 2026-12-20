use std::time::{Duration, Instant};

use niceterminal_voice::ptt::{Action, KeyEvent, PushToTalk};

const MIN_HOLD: Duration = Duration::from_millis(250);

/// Feeds `(event, milliseconds since start)` pairs and returns the actions.
fn run(events: &[(KeyEvent, u64)]) -> Vec<Action> {
    let start = Instant::now();
    let mut ptt = PushToTalk::new(MIN_HOLD);
    events
        .iter()
        .map(|&(event, ms)| ptt.on(event, start + Duration::from_millis(ms)))
        .collect()
}

use Action::*;
use KeyEvent::*;

#[test]
fn hold_and_release_records_and_finishes() {
    assert_eq!(run(&[(TriggerDown, 0), (TriggerUp, 1000)]), [Start, Finish]);
}

#[test]
fn key_repeat_while_holding_is_ignored() {
    assert_eq!(
        run(&[
            (TriggerDown, 0),
            (TriggerDown, 500),
            (TriggerDown, 530),
            (TriggerUp, 1000)
        ]),
        [Start, Ignore, Ignore, Finish]
    );
}

#[test]
fn other_key_while_holding_cancels_and_release_is_ignored() {
    assert_eq!(
        run(&[(TriggerDown, 0), (OtherDown, 400), (TriggerUp, 600)]),
        [Start, Cancel, Ignore]
    );
}

#[test]
fn short_tap_cancels() {
    assert_eq!(run(&[(TriggerDown, 0), (TriggerUp, 100)]), [Start, Cancel]);
}

#[test]
fn other_keys_while_idle_are_ignored() {
    assert_eq!(run(&[(OtherDown, 0), (TriggerUp, 10)]), [Ignore, Ignore]);
}

#[test]
fn works_again_after_a_cancel() {
    assert_eq!(
        run(&[
            (TriggerDown, 0),
            (OtherDown, 50),
            (TriggerUp, 80),
            (TriggerDown, 2000),
            (TriggerUp, 3000)
        ]),
        [Start, Cancel, Ignore, Start, Finish]
    );
}
