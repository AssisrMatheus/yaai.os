//! Bounded policies for a single logical command key, driven by caller-supplied elapsed time.
//!
//! spec: docs/specs/command-runner.spec.md

use std::{collections::VecDeque, num::NonZeroUsize, time::Duration};

/// When a descriptor can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    /// Release the latest intent after a quiet interval.
    Debounce(Duration),
    /// Accept only the first intent during a cooldown.
    Throttle(Duration),
    /// Limit admissions in a rolling interval.
    RateLimit {
        /// Maximum admissions per interval.
        count: NonZeroUsize,
        /// Length of a sliding interval.
        interval: Duration,
    },
    /// Release the oldest accepted descriptor on each poll.
    Queue,
    /// Release a group together after a size or time threshold.
    Batch {
        /// Number of items that makes a batch immediately ready.
        size: NonZeroUsize,
        /// Maximum wait beginning at the oldest item.
        wait: Duration,
    },
}

/// What the host must do with the descriptor after pacing admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission<C> {
    /// Descriptor has been retained for release.
    Pending,
    /// New descriptor retained; settle the replaced descriptor as superseded.
    Superseded(C),
    /// No space or policy allowance; settle this descriptor or retry it later.
    Rejected(C),
}

/// Scheduler for one owner and key. All methods take monotonic elapsed time from that owner.
#[derive(Debug)]
pub struct Pacer<C> {
    /// Policy fixed over the lifetime of this key.
    policy: Policy,
    /// Maximum number of retained descriptors.
    capacity: NonZeroUsize,
    /// FIFO descriptors paired with their original issue times.
    pending: VecDeque<(Duration, C)>,
    /// Admissions within the current rate window.
    admitted: VecDeque<Duration>,
    /// Earliest next admission to a throttled key.
    next_admission: Duration,
}

impl<C> Pacer<C> {
    /// Construct an empty lane. A batch larger than capacity releases when capacity is reached.
    #[must_use]
    pub fn new(policy: Policy, capacity: NonZeroUsize) -> Self {
        Self {
            policy,
            capacity,
            pending: VecDeque::new(),
            admitted: VecDeque::new(),
            next_admission: Duration::ZERO,
        }
    }

    /// Admit a descriptor or return the value requiring settlement.
    #[must_use]
    pub fn issue(&mut self, now: Duration, command: C) -> Admission<C> {
        let replaced = match self.policy {
            Policy::Debounce(_) => self.pending.pop_back(),
            Policy::Queue
            | Policy::Batch { .. }
            | Policy::Throttle(_)
            | Policy::RateLimit { .. } => None,
        };
        if self.pending.len() >= self.capacity.get() {
            return Admission::Rejected(command);
        }
        match self.policy {
            Policy::Throttle(interval) => {
                if now < self.next_admission {
                    return Admission::Rejected(command);
                }
                self.next_admission = now.saturating_add(interval);
            }
            Policy::RateLimit { count, interval } => {
                while self
                    .admitted
                    .front()
                    .is_some_and(|then| now.saturating_sub(*then) >= interval)
                {
                    let _ = self.admitted.pop_front();
                }
                if self.admitted.len() >= count.get() {
                    return Admission::Rejected(command);
                }
                self.admitted.push_back(now);
            }
            Policy::Debounce(_) | Policy::Queue | Policy::Batch { .. } => {}
        }
        self.pending.push_back((now, command));
        replaced.map_or(Admission::Pending, |(_, old)| Admission::Superseded(old))
    }

    /// The next time the head can be released, or nothing for an empty lane.
    #[must_use]
    pub fn deadline(&self) -> Option<Duration> {
        let (first, _) = self.pending.front()?;
        let wait = match self.policy {
            Policy::Debounce(wait) => wait,
            Policy::Batch { size, wait }
                if self.pending.len() < size.get().min(self.capacity.get()) =>
            {
                wait
            }
            Policy::Batch { .. }
            | Policy::Queue
            | Policy::Throttle(_)
            | Policy::RateLimit { .. } => Duration::ZERO,
        };
        Some(first.saturating_add(wait))
    }

    /// Move one ready descriptor or one batch to the host's supplied output storage.
    pub fn release(&mut self, now: Duration, ready: &mut Vec<C>) {
        if self.deadline().is_none_or(|at| now < at) {
            return;
        }
        if let Policy::Batch { size, .. } = self.policy {
            let count = size.get().min(self.pending.len());
            ready.extend(self.pending.drain(..count).map(|(_, item)| item));
        } else if let Some((_, item)) = self.pending.pop_front() {
            ready.push(item);
        }
    }

    /// Drain pending descriptors to the owner for explicit cancelled outcomes.
    pub fn cancel_pending(&mut self, cancelled: &mut Vec<C>) {
        cancelled.extend(self.pending.drain(..).map(|(_, item)| item));
    }
}
