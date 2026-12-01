//! Off-thread command interpretation and deterministic issue-time pacing.
//!
//! spec: docs/specs/command-runner.spec.md

pub mod pacing;

use std::{
    collections::BTreeMap,
    io,
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
};
use yaai_tea::Token;

/// An owner whose tasks are disposed as a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Owner(pub u64);

/// Identifies one operation for one lifecycle owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskId {
    /// Screen or shell instance that issued the command.
    pub owner: Owner,
    /// Generation reserved by that owner.
    pub request: Token,
}

/// The interpreter's typed return value, cancellation or a caught panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome<R> {
    /// Interpreter returned, including any typed service failure.
    Returned(R),
    /// Cancellation won before the worker claimed completion.
    Cancelled,
    /// The interpreter unwound.
    Panicked,
}

/// One terminal message to route back to the initiating model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Completion<R> {
    /// Original operation identity.
    pub id: TaskId,
    /// Exactly one terminal disposition.
    pub outcome: Outcome<R>,
}

/// Why a descriptor could not be accepted. The caller retains its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected<C> {
    /// Too many outstanding operations, including unread completions.
    Full(C),
    /// The owner already has a task under this identity.
    Duplicate(C),
    /// The worker input is closed.
    Closed(C),
}

/// Value of the lifecycle cell before either side claims its outcome.
const ACTIVE: u8 = 0;
/// Value after the owner wins cancellation.
const CANCELLED: u8 = 1;
/// Value after the worker settles the outcome.
const FINISHED: u8 = 2;
/// Value after the interpreter claims an irreversible operation.
const COMMITTING: u8 = 3;

/// Cooperative probe supplied to the service interpreter.
#[derive(Debug, Clone)]
pub struct Cancellation(Arc<AtomicU8>);

impl Cancellation {
    /// Whether the owner requested cancellation before completion.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }

    /// Atomically reserve the irreversible part of this command.
    ///
    /// Call once immediately before the write. Only the successful claimant may proceed.
    /// Cancellation after a successful claim preserves the interpreter's actual outcome.
    #[must_use]
    pub fn try_claim_commit(&self) -> bool {
        self.0
            .compare_exchange(ACTIVE, COMMITTING, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Claim cancellation once while the command is still reversible.
    fn cancel(&self) -> bool {
        self.0
            .compare_exchange(ACTIVE, CANCELLED, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

/// Message consumed only by the off-thread interpreter.
#[derive(Debug)]
struct Job<C> {
    /// Identity returned to the host.
    id: TaskId,
    /// Service work described by update.
    command: C,
    /// Shared lifecycle cell.
    cancellation: Cancellation,
}

/// Ownership table cancels its tasks before the input channel closes.
#[derive(Debug, Default)]
struct Active(BTreeMap<TaskId, Cancellation>);

impl Drop for Active {
    fn drop(&mut self) {
        for cancel in self.0.values() {
            let _ = cancel.cancel();
        }
    }
}

/// Bounded host-side owner. Submission and completion polling never wait for a worker.
#[derive(Debug)]
pub struct Runner<C, R> {
    /// Dropped first so queued work observes cancellation on teardown.
    active: Active,
    /// The maximum outstanding task count.
    capacity: NonZeroUsize,
    /// The only producer of commands.
    commands: SyncSender<Job<C>>,
    /// Buffered terminal outcomes, bounded by active task count.
    results: Receiver<Completion<R>>,
    /// Joined explicitly away from the UI, or released after cancellation on drop.
    worker: JoinHandle<()>,
}

impl<C: Send + 'static, R: Send + 'static> Runner<C, R> {
    /// Start a worker at composition time with its service interpreter.
    ///
    /// The interpreter runs serially and must honour cancellation and external-call deadlines.
    ///
    /// # Errors
    ///
    /// Returns the OS thread creation error when no worker could be started.
    pub fn start(
        capacity: NonZeroUsize,
        interpret: impl FnMut(C, &Cancellation) -> R + Send + 'static,
    ) -> io::Result<Self> {
        Self::start_with_wake(capacity, interpret, || {})
    }

    /// Start a worker that wakes the host event loop after each terminal outcome is buffered.
    ///
    /// The wake callback runs on the worker. It should post a thread-safe platform event and
    /// return immediately. A failed wake cannot discard an outcome already buffered for polling.
    ///
    /// # Errors
    ///
    /// Returns the OS thread creation error if the worker could not be started.
    pub fn start_with_wake(
        capacity: NonZeroUsize,
        mut interpret: impl FnMut(C, &Cancellation) -> R + Send + 'static,
        mut wake: impl FnMut() + Send + 'static,
    ) -> io::Result<Self> {
        let (commands, input) = mpsc::sync_channel::<Job<C>>(capacity.get());
        let (output, results) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("yaai-command-runner".into())
            .spawn(move || {
                for Job {
                    id,
                    command,
                    cancellation,
                } in input
                {
                    let result = if cancellation.is_cancelled() {
                        Outcome::Cancelled
                    } else {
                        match catch_unwind(AssertUnwindSafe(|| interpret(command, &cancellation))) {
                            Ok(value) => Outcome::Returned(value),
                            Err(_) => Outcome::Panicked,
                        }
                    };
                    let outcome = if cancellation.0.swap(FINISHED, Ordering::AcqRel) == CANCELLED {
                        Outcome::Cancelled
                    } else {
                        result
                    };
                    if output.send(Completion { id, outcome }).is_err() {
                        break;
                    }
                    let _ = catch_unwind(AssertUnwindSafe(&mut wake));
                }
            })?;
        Ok(Self {
            active: Active::default(),
            capacity,
            commands,
            results,
            worker,
        })
    }
}

impl<C, R> Runner<C, R> {
    /// Register a task if there is capacity, returning immediately.
    ///
    /// # Errors
    ///
    /// Returns the original descriptor on backpressure, duplicate identity or disconnection.
    pub fn submit(&mut self, id: TaskId, command: C) -> Result<(), Rejected<C>> {
        if self.active.0.contains_key(&id) {
            return Err(Rejected::Duplicate(command));
        }
        if self.active.0.len() >= self.capacity.get() {
            return Err(Rejected::Full(command));
        }
        let cancellation = Cancellation(Arc::new(AtomicU8::new(ACTIVE)));
        let job = Job {
            id,
            command,
            cancellation: cancellation.clone(),
        };
        self.commands.try_send(job).map_err(|err| match err {
            TrySendError::Full(job) => Rejected::Full(job.command),
            TrySendError::Disconnected(job) => Rejected::Closed(job.command),
        })?;
        let _ = self.active.0.insert(id, cancellation);
        Ok(())
    }

    /// Tasks awaiting terminal delivery in stable identity order.
    pub fn visible(&self) -> impl ExactSizeIterator<Item = TaskId> + '_ {
        self.active.0.keys().copied()
    }

    /// Request cancellation of one task. Returns whether this call won.
    pub fn cancel(&self, id: TaskId) -> bool {
        self.active.0.get(&id).is_some_and(Cancellation::cancel)
    }

    /// Request cancellation of every outstanding task of this owner.
    pub fn cancel_owner(&self, owner: Owner) {
        for (id, cancellation) in &self.active.0 {
            if id.owner == owner {
                let _ = cancellation.cancel();
            }
        }
    }

    /// Remove at most one available terminal message without waiting.
    pub fn try_take(&mut self) -> Option<Completion<R>> {
        let result = self.results.try_recv().ok()?;
        let _ = self.active.0.remove(&result.id);
        Some(result)
    }

    /// Close input and cancel owned work. Join the returned handle away from the UI.
    #[must_use]
    pub fn shutdown(self) -> JoinHandle<()> {
        let Self {
            active,
            commands,
            worker,
            ..
        } = self;
        drop(active);
        drop(commands);
        worker
    }
}
