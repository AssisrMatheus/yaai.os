//! Worker lifecycle promises at the same entry point used by the application.
//! spec: docs/specs/command-runner.spec.md#rules

use std::{num::NonZeroUsize, sync::mpsc, thread, time::Duration};
use yaai_command_runner::{Completion, Outcome, Owner, Rejected, Runner, TaskId};
use yaai_tea::Token;

/// Upper bound for observing a worker that has failed to report back.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Make a bounded capacity using a literal known to be positive.
const TWO: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1);

/// A queued cancellation cannot run its body and a running cancellation settles once.
#[test]
fn cancellation_returns_one_message_per_accepted_descriptor() {
    let (entered, started) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (observed, probes) = mpsc::channel();
    let (wake, awoken) = mpsc::channel();
    let ui_thread = thread::current().id();
    let started_runner = Runner::start_with_wake(
        TWO,
        move |cmd, cancellation| {
            let _ = entered.send((cmd, thread::current().id() != ui_thread));
            if cmd == 1 && gate.recv_timeout(TIMEOUT).is_ok() {
                let _ =
                    observed.send((cancellation.is_cancelled(), cancellation.try_claim_commit()));
            }
            cmd
        },
        move || {
            let _ = wake.send(());
        },
    );
    let exercised = started_runner.map(|mut runner| {
        let owner = Owner(9);
        let running = TaskId {
            owner,
            request: Token::first(),
        };
        let queued = TaskId {
            owner,
            request: running.request.following(),
        };
        let extra = TaskId {
            owner,
            request: queued.request.following(),
        };
        assert_eq!(runner.submit(running, 1), Ok(()));
        assert_eq!(started.recv_timeout(TIMEOUT), Ok((1, true)));
        assert_eq!(runner.submit(queued, 2), Ok(()));
        assert_eq!(runner.submit(queued, 3), Err(Rejected::Duplicate(3)));
        assert_eq!(runner.submit(extra, 4), Err(Rejected::Full(4)));
        assert_eq!(runner.visible().len(), 2);
        assert_eq!(runner.try_take(), None);
        runner.cancel_owner(owner);
        assert!(!runner.cancel(running));
        assert_eq!(release.send(()), Ok(()));
        assert_eq!(awoken.recv_timeout(TIMEOUT), Ok(()));
        assert_eq!(awoken.recv_timeout(TIMEOUT), Ok(()));
        assert_eq!(probes.recv_timeout(TIMEOUT), Ok((true, false)));
        assert_eq!(started.try_recv(), Err(mpsc::TryRecvError::Empty));
        assert_eq!(runner.submit(extra, 4), Err(Rejected::Full(4)));
        for id in [running, queued] {
            assert_eq!(
                runner.try_take(),
                Some(Completion {
                    id,
                    outcome: Outcome::Cancelled
                })
            );
        }
        assert_eq!(runner.try_take(), None);
        assert_eq!(runner.visible().len(), 0);
        assert!(runner.shutdown().join().is_ok());
    });
    assert_eq!(exercised.map_err(|err| err.kind()), Ok(()));
}

/// Unwinding produces a tagged failure, and later commands use the same surviving worker.
#[test]
fn completed_work_wins_late_cancellation_and_worker_survives_a_panic() {
    let (wake, awoken) = mpsc::channel();
    let started_runner = Runner::start_with_wake(
        TWO,
        |unwind, _| {
            if unwind {
                std::panic::resume_unwind(Box::new(()));
            }
            Err::<(), _>("service-error")
        },
        move || {
            let _ = wake.send(());
        },
    );
    let exercised = started_runner.map(|mut runner| {
        let owner = Owner(42);
        let first = TaskId {
            owner,
            request: Token::first(),
        };
        let second = TaskId {
            owner,
            request: first.request.following(),
        };
        assert_eq!(runner.submit(first, true), Ok(()));
        assert_eq!(runner.submit(second, false), Ok(()));
        assert_eq!(awoken.recv_timeout(TIMEOUT), Ok(()));
        assert_eq!(awoken.recv_timeout(TIMEOUT), Ok(()));
        assert!(!runner.cancel(second));
        assert_eq!(
            runner.try_take(),
            Some(Completion {
                id: first,
                outcome: Outcome::Panicked
            })
        );
        assert_eq!(
            runner.try_take(),
            Some(Completion {
                id: second,
                outcome: Outcome::Returned(Err("service-error"))
            })
        );
        assert!(runner.shutdown().join().is_ok());
    });
    assert_eq!(exercised.map_err(|err| err.kind()), Ok(()));
}

/// A cancel arriving inside a claimed write cannot mask its result with a rollback.
#[test]
fn claimed_write_delivers_its_result_after_cancel() {
    let (claimed, committing) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (wake, awoken) = mpsc::channel();
    let started = Runner::start_with_wake(
        NonZeroUsize::MIN,
        move |(), cancellation| {
            let granted = cancellation.try_claim_commit();
            let _ = claimed.send(granted);
            granted && gate.recv_timeout(TIMEOUT).is_ok()
        },
        move || {
            let _ = wake.send(());
        },
    );
    let exercised = started.map(|mut runner| {
        let id = TaskId {
            owner: Owner(1),
            request: Token::first(),
        };
        assert_eq!(runner.submit(id, ()), Ok(()));
        assert_eq!(committing.recv_timeout(TIMEOUT), Ok(true));
        runner.cancel_owner(id.owner);
        assert!(!runner.cancel(id));
        assert_eq!(release.send(()), Ok(()));
        assert_eq!(awoken.recv_timeout(TIMEOUT), Ok(()));
        assert_eq!(
            runner.try_take(),
            Some(Completion {
                id,
                outcome: Outcome::Returned(true)
            })
        );
        assert_eq!(runner.try_take(), None);
        assert!(runner.shutdown().join().is_ok());
    });
    assert_eq!(exercised.map_err(|err| err.kind()), Ok(()));
}
