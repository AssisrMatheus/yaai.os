//! Pacing uses supplied timestamps and returns each displaced descriptor.
//! spec: docs/specs/command-runner.spec.md#rules

use std::{num::NonZeroUsize, time::Duration};
use yaai_command_runner::pacing::{Admission, Pacer, Policy};

/// Two retained descriptors per lane.
const TWO: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1);
/// Time before a delayed issue may leave its lane.
const WINDOW: Duration = Duration::from_millis(10);

/// A quiet window restarts on the most recent intent and returns the old value.
#[test]
fn debounce_replaces_and_restarts_the_window() {
    let mut lane = Pacer::new(Policy::Debounce(WINDOW), TWO);
    let mut ready = vec![];
    assert_eq!(lane.issue(Duration::ZERO, 1), Admission::Pending);
    assert_eq!(lane.issue(WINDOW, 2), Admission::Superseded(1));
    lane.release(WINDOW, &mut ready);
    assert_eq!(ready, [0; 0]);
    lane.release(WINDOW.saturating_mul(2), &mut ready);
    assert_eq!(ready, [2]);
    assert_eq!(lane.deadline(), None);
}

/// Rate and throttle reject at the near edge and admit at the far edge of the window.
#[test]
fn rate_and_throttle_release_capacity_at_the_exact_boundary() {
    for (policy, allowed) in [
        (Policy::Throttle(WINDOW), 1),
        (
            Policy::RateLimit {
                count: TWO,
                interval: WINDOW,
            },
            2,
        ),
    ] {
        let mut lane = Pacer::new(policy, TWO);
        let mut ready = vec![];
        for value in 0..allowed {
            assert_eq!(lane.issue(Duration::ZERO, value), Admission::Pending);
            lane.release(Duration::ZERO, &mut ready);
        }
        assert_eq!(
            lane.issue(Duration::from_millis(9), 8),
            Admission::Rejected(8)
        );
        assert_eq!(lane.issue(WINDOW, 9), Admission::Pending);
    }
}

/// FIFO, batch size, batch timeout and owner disposal preserve each descriptor's identity.
#[test]
fn queue_and_batch_bound_and_return_every_item() {
    let mut queue = Pacer::new(Policy::Queue, TWO);
    let mut ready = vec![];
    assert_eq!(queue.issue(Duration::ZERO, 1), Admission::Pending);
    assert_eq!(queue.issue(Duration::ZERO, 2), Admission::Pending);
    assert_eq!(queue.issue(Duration::ZERO, 3), Admission::Rejected(3));
    queue.release(Duration::ZERO, &mut ready);
    assert_eq!(ready, [1]);
    queue.cancel_pending(&mut ready);
    assert_eq!(ready, [1, 2]);
    let mut batch = Pacer::new(
        Policy::Batch {
            size: TWO,
            wait: WINDOW,
        },
        TWO,
    );
    assert_eq!(batch.issue(Duration::ZERO, 3), Admission::Pending);
    batch.release(Duration::ZERO, &mut ready);
    assert_eq!(ready, [1, 2]);
    assert_eq!(batch.issue(Duration::ZERO, 4), Admission::Pending);
    batch.release(Duration::ZERO, &mut ready);
    assert_eq!(ready, [1, 2, 3, 4]);
    assert_eq!(batch.issue(WINDOW, 5), Admission::Pending);
    batch.release(WINDOW.saturating_mul(2), &mut ready);
    assert_eq!(ready, [1, 2, 3, 4, 5]);
}

/// An admission near a window boundary still counts into the next interval.
#[test]
fn rate_limit_expires_individual_admissions() {
    let mut lane = Pacer::new(
        Policy::RateLimit {
            count: TWO,
            interval: WINDOW,
        },
        TWO,
    );
    let mut ready = vec![];
    for millis in [2, 9] {
        let at = Duration::from_millis(millis);
        assert_eq!(lane.issue(at, millis), Admission::Pending);
        lane.release(at, &mut ready);
    }
    assert_eq!(lane.issue(WINDOW, 10), Admission::Rejected(10));
    assert_eq!(
        lane.issue(Duration::from_millis(12), 12),
        Admission::Pending
    );
    assert_eq!(
        lane.issue(Duration::from_millis(18), 18),
        Admission::Rejected(18)
    );
    assert_eq!(
        lane.issue(Duration::from_millis(19), 19),
        Admission::Pending
    );
}
