//! Pure TEA contribution for the sample media library.
//! screen: docs/screens/sample-library.screen.md
#![no_std]

use core::num::NonZeroUsize;
use yaai_library_control::{Action, Control};
pub use yaai_library_control::{Key, Region};
use yaai_tea::Token;

/// Registered locales in the example setting's navigation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// English.
    English,
    /// Canadian French.
    FrenchCanada,
    /// Brazilian Portuguese.
    PortugueseBrazil,
}

impl Language {
    /// Next supported locale; the last wraps to the first.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::English => Self::FrenchCanada,
            Self::FrenchCanada => Self::PortugueseBrazil,
            Self::PortugueseBrazil => Self::English,
        }
    }
}

/// Public task projection used to choose status and action semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// No selection has been saved yet.
    Idle,
    /// Work is running. Cancel is reachable.
    Pending,
    /// Cancellation has been requested. Await authoritative result.
    Cancelling,
    /// Save failed. Retry is reachable.
    Failed,
    /// The latest request was cancelled.
    Cancelled,
    /// The latest request succeeded.
    Saved,
}

impl Task {
    /// Whether a title can start a save.
    #[must_use]
    pub fn items_available(self) -> bool {
        !matches!(self, Self::Pending | Self::Cancelling)
    }
}

/// Outcome of the background save, mapped by the composition root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    /// The value became authoritative.
    Saved,
    /// The service or its interpreter failed.
    Failed,
    /// The runner settled a cancellation.
    Cancelled,
}

/// Every supported input to the contributed screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    /// Canonical remote action.
    Remote(Key),
    /// Direct activation by accessibility, pointer or touch.
    ActivateItem(usize),
    /// Move focus to a supported action region.
    Focus(Region),
    /// A resize reclassifies the visible item count.
    Resize(NonZeroUsize),
    /// The active interface locale changed elsewhere.
    LanguageChanged(Language),
    /// A service result routed by owner and request identity.
    Finished {
        /// Issuing generation.
        request: Token,
        /// Exactly one terminal disposition.
        outcome: ResultKind,
    },
}

/// Effects interpreted by the host and worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Persist an optimistic selection on a background worker.
    Save {
        /// Generation repeated in the terminal message.
        request: Token,
        /// Stable zero-based fixture item ID.
        item: usize,
    },
    /// Request cancellation on the worker.
    Cancel {
        /// Generation of the save.
        request: Token,
    },
    /// Publish a new interface locale to other owners.
    SetLanguage(Language),
    /// Return to the theme’s prior location.
    Return,
}

/// A typed projection for a theme to compose. The half-open range is the visible collection window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    /// Logical catalogue size.
    pub count: usize,
    /// First visible index.
    pub first: usize,
    /// First index after the visible window.
    pub end: usize,
    /// Focused option in the collection.
    pub focused: Option<usize>,
    /// Currently shown selection, including the latest optimistic intent.
    pub selected: Option<usize>,
    /// Active group on the screen.
    pub region: Region,
    /// Status and available task action.
    pub task: Task,
    /// Interface locale.
    pub locale: Language,
}

impl View {
    /// Bounded materialisation range including at most one overscan row per edge.
    #[must_use]
    pub fn materialised(self) -> core::ops::Range<usize> {
        self.first.saturating_sub(1)..self.end.saturating_add(1).min(self.count)
    }
}

/// A save carries the precise original identity through cancellation and reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Attempt {
    /// Original task generation.
    request: Token,
    /// Requested item.
    item: usize,
}

/// State-specific payloads prevent an idle task from being cancelled or retried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// No request issued yet.
    Idle,
    /// In-flight save.
    Pending(Attempt),
    /// Owner has requested cancellation.
    Cancelling(Attempt),
    /// Last target remains available for retry.
    Failed(usize),
    /// Terminal cancelled result.
    Cancelled,
    /// Terminal saved result.
    Saved,
}

impl Progress {
    /// Project the public status.
    fn task(self) -> Task {
        match self {
            Self::Idle => Task::Idle,
            Self::Pending(_) => Task::Pending,
            Self::Cancelling(_) => Task::Cancelling,
            Self::Failed(_) => Task::Failed,
            Self::Cancelled => Task::Cancelled,
            Self::Saved => Task::Saved,
        }
    }
    /// Whether the task currently exposes an activatable control.
    fn has_action(self) -> bool {
        matches!(self, Self::Pending(_) | Self::Failed(_))
    }
}

/// Plain screen state; all mutations are reached through update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// Input and selection state supplied by the shared control.
    control: Control,
    /// Start of the visible viewport, retained outside the renderer.
    first: usize,
    /// Positive visible capacity at the current layout.
    rows: NonZeroUsize,
    /// Interface language shared through environment messages.
    locale: Language,
    /// Latest service-confirmed selection used for rollback.
    confirmed: Option<usize>,
    /// Next unused request identity.
    next_request: Token,
    /// Task state for this live screen instance.
    progress: Progress,
}

impl Model {
    /// Initialise with a fixed logical collection and no prior selection.
    #[must_use]
    pub fn new(count: usize, visible_rows: NonZeroUsize, locale: Language) -> Self {
        Self::restore(count, visible_rows, locale, None, None)
    }

    /// Initialise from stable focus and confirmed IDs. Removed IDs fall back to a valid stop.
    #[must_use]
    pub fn restore(
        count: usize,
        rows: NonZeroUsize,
        locale: Language,
        focus: Option<usize>,
        confirmed: Option<usize>,
    ) -> Self {
        let confirmed = confirmed.filter(|id| *id < count);
        let mut model = Self {
            control: Control::new(count, focus, confirmed),
            first: 0,
            rows,
            locale,
            confirmed,
            next_request: Token::first(),
            progress: Progress::Idle,
        };
        model.reveal();
        model
    }

    /// Pure model projection. No strings, storage reads or renderer state are involved.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            count: self.control.count(),
            first: self.first,
            end: self
                .first
                .saturating_add(self.rows.get())
                .min(self.control.count()),
            focused: self.control.focused(),
            selected: self.control.selected(),
            region: self.control.region(),
            task: self.progress.task(),
            locale: self.locale,
        }
    }

    /// Apply one ordered message using exclusive model ownership.
    #[must_use = "the host must interpret a returned command or navigation intent"]
    pub fn update(&mut self, message: Msg) -> Option<Effect> {
        let action = match message {
            Msg::Remote(key) => self.control.remote(key, self.progress.has_action()),
            Msg::ActivateItem(_) if !self.progress.task().items_available() => return None,
            Msg::ActivateItem(item) => self.control.activate_item(item),
            Msg::Focus(region) => {
                self.control.focus(region, self.progress.has_action());
                Action::None
            }
            Msg::Resize(rows) => {
                self.rows = rows;
                Action::None
            }
            Msg::LanguageChanged(locale) => {
                self.locale = locale;
                Action::None
            }
            Msg::Finished { request, outcome } => {
                self.finish(request, outcome);
                Action::None
            }
        };
        let effect = match action {
            Action::None => None,
            Action::Select(item) => self.save(item),
            Action::Language => {
                self.locale = self.locale.next();
                Some(Effect::SetLanguage(self.locale))
            }
            Action::Task => self.activate_task(),
            Action::Back => Some(Effect::Return),
        };
        self.control
            .focus(self.control.region(), self.progress.has_action());
        self.reveal();
        effect
    }

    /// Scroll just far enough to include the logical stop and keep the last window full.
    fn reveal(&mut self) {
        let focused = self.control.focused().unwrap_or_default();
        let min = focused.saturating_sub(self.rows.get().saturating_sub(1));
        self.first = self
            .first
            .clamp(min, focused)
            .min(self.control.count().saturating_sub(self.rows.get()));
    }

    /// Begin an optimistic save when there is no unsettled operation.
    fn save(&mut self, item: usize) -> Option<Effect> {
        if !self.progress.task().items_available() {
            return None;
        }
        let request = self.next_request;
        self.next_request = request.following();
        self.progress = Progress::Pending(Attempt { request, item });
        self.control.reconcile(Some(item));
        Some(Effect::Save { request, item })
    }

    /// Interpret the current task's single available action.
    fn activate_task(&mut self) -> Option<Effect> {
        match self.progress {
            Progress::Pending(attempt) => {
                self.progress = Progress::Cancelling(attempt);
                Some(Effect::Cancel {
                    request: attempt.request,
                })
            }
            Progress::Failed(item) => self.save(item),
            Progress::Idle | Progress::Cancelling(_) | Progress::Saved | Progress::Cancelled => {
                None
            }
        }
    }

    /// Reconcile exactly the active attempt, retaining a newer operation on stale delivery.
    fn finish(&mut self, request: Token, outcome: ResultKind) {
        let (Progress::Pending(attempt) | Progress::Cancelling(attempt)) = self.progress else {
            return;
        };
        if request != attempt.request {
            return;
        }
        self.progress = match outcome {
            ResultKind::Saved => {
                self.confirmed = Some(attempt.item);
                Progress::Saved
            }
            ResultKind::Failed => Progress::Failed(attempt.item),
            ResultKind::Cancelled => Progress::Cancelled,
        };
        self.control.reconcile(self.confirmed);
    }
}
