//! Headless focus and scroll benchmark through the shipped listbox and a pure TEA host.
//!
//! Times one remote input from proposal to projected visible parts. No renderer runs, so the
//! figure is reducer latency only and is never labelled input-to-frame.
//! spec: docs/tooling/ui-bench.tool.md#commands
use crate::report::{Measure, Report, VERSION};
use crate::stats;
use std::hint::black_box;
use ui_primitives::{
    Controlled, Direction, Edge, Input, Listbox, ListboxMsg, ListboxPart, ListboxState,
    Orientation, Position, ReadingDirection, RovingFocusOptions, listbox,
};

/// Workload of one headless run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Workload {
    /// Options in the listbox.
    pub(crate) items: usize,
    /// Rows the viewport shows.
    pub(crate) rows: usize,
    /// Timed inputs.
    pub(crate) steps: u64,
    /// Untimed inputs run first.
    pub(crate) warmup: u64,
    /// Seed of the input script.
    pub(crate) seed: u64,
}

impl Workload {
    /// Provenance naming every input that shapes the counters, so only identical
    /// workloads gate against each other.
    pub(crate) fn source(self) -> String {
        format!(
            "headless items={} rows={} steps={} warmup={} seed={}",
            self.items, self.rows, self.steps, self.warmup, self.seed
        )
    }
}

/// A window over the logical list: only these positions are projected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Viewport {
    /// First visible position.
    first: usize,
    /// Visible rows.
    rows: usize,
}

impl Viewport {
    /// Scroll the minimum distance that reveals `position`. Returns whether it scrolled.
    fn reveal(&mut self, position: Position) -> bool {
        let before = self.first;
        if position.0 < self.first {
            self.first = position.0;
        } else if position.0 >= self.first.saturating_add(self.rows) {
            self.first = position.0.saturating_add(1).saturating_sub(self.rows);
        }
        before != self.first
    }

    /// Visible positions.
    fn positions(self) -> impl Iterator<Item = Position> {
        (self.first..self.first.saturating_add(self.rows)).map(Position)
    }
}

/// The benchmark host's model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Model {
    /// Listbox logical state.
    listbox: ListboxState,
    /// Virtualised window.
    viewport: Viewport,
}

/// Messages the host accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Msg {
    /// A listbox proposal, accepted as is.
    Listbox(ListboxMsg),
}

/// Pure host update: accept the proposal, then keep the focused option visible. It issues
/// no commands: nothing here performs work outside the model.
fn update(model: &mut Model, msg: Msg) {
    let Msg::Listbox(proposal) = msg;
    model.listbox = model.listbox.update(proposal);
    if let ListboxMsg::Focus(change) = proposal {
        let _scrolled = model.viewport.reveal(change.value);
    }
}

/// One projected row: position, item part and indicator part.
type Row = (Position, ListboxPart, ListboxPart);

/// Project the visible rows, as a renderer would read them.
fn project(model: &Model) -> Vec<Row> {
    model
        .viewport
        .positions()
        .filter_map(|position| {
            model
                .listbox
                .item(position)
                .map(|(item, indicator)| (position, item, indicator))
        })
        .collect()
}

/// Rows kept across a step whose parts changed, and rows newly mounted.
fn diff(before: &[Row], after: &[Row]) -> (u64, u64) {
    after.iter().fold((0, 0), |(changed, mounted), row| {
        match before.iter().find(|old| old.0 == row.0) {
            Some(old) if old != row => (changed.saturating_add(1), mounted),
            Some(_) => (changed, mounted),
            None => (changed, mounted.saturating_add(1)),
        }
    })
}

/// Percentage of bursts that press Down; the next band presses Up, then OK, then Back.
const DOWN_BURSTS: u64 = 70;
/// Upper bound of the Up band, in percent.
const UP_BURSTS: u64 = DOWN_BURSTS + 20;
/// Upper bound of the OK band, in percent; the remainder presses Back.
const OK_BURSTS: u64 = UP_BURSTS + 7;
/// Longest run of repeated Down presses, as from a held remote key.
const LONGEST_DOWN: u64 = 8;
/// Longest run of repeated Up presses.
const LONGEST_UP: u64 = 4;

/// Deterministic remote script: bursts of Down, shorter bursts of Up, some OK and Back.
#[derive(Debug, Clone)]
struct Script {
    /// xorshift64 state, never zero.
    state: u64,
    /// Input repeated for the rest of the burst.
    burst: Input,
    /// Inputs left in the burst.
    left: u64,
}

impl Script {
    /// Start a script; a zero seed is remapped because xorshift cannot leave zero.
    const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
            burst: Input::Back,
            left: 0,
        }
    }

    /// Next pseudo-random value.
    const fn next_u64(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    /// Next remote input: six-button only.
    fn input(&mut self) -> Input {
        if self.left == 0 {
            let roll = self.next_u64() % 100;
            let length = self.next_u64();
            (self.burst, self.left) = match roll {
                0..DOWN_BURSTS => (
                    Input::Move(Direction::Down),
                    (length % LONGEST_DOWN).saturating_add(1),
                ),
                DOWN_BURSTS..UP_BURSTS => (
                    Input::Move(Direction::Up),
                    (length % LONGEST_UP).saturating_add(1),
                ),
                UP_BURSTS..OK_BURSTS => (Input::Ok, 1),
                _ => (Input::Back, 1),
            };
        }
        self.left = self.left.saturating_sub(1);
        self.burst
    }
}

/// Counters of one run; deterministic for a workload.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Counters {
    /// Accepted focus moves.
    pub(crate) focus_moves: u64,
    /// Kept rows re-rendered by focus moves.
    pub(crate) focus_rerenders: u64,
    /// Viewport scrolls.
    pub(crate) scrolls: u64,
    /// Rows mounted by scrolls.
    pub(crate) mounted: u64,
}

/// Drive the script through the listbox and viewport, timing each timed step with `clock`,
/// which returns monotonic nanoseconds.
pub(crate) fn run(workload: Workload, clock: &mut impl FnMut() -> u64) -> (Counters, Vec<u64>) {
    let options = RovingFocusOptions {
        orientation: Orientation::Vertical,
        reading: ReadingDirection::LeftToRight,
        edge: Edge::Yield,
    };
    let control = listbox(workload.items, Controlled::Default(None), options);
    let api: Listbox = control.api;
    let mut model = Model {
        listbox: control.state,
        viewport: Viewport {
            first: 0,
            rows: workload.rows,
        },
    };
    let mut script = Script::new(workload.seed);
    let mut frame = project(&model);
    let mut counters = Counters::default();
    let mut samples = Vec::with_capacity(usize::try_from(workload.steps).unwrap_or(0));
    for step in 0..workload.warmup.saturating_add(workload.steps) {
        let input = script.input();
        let start = clock();
        let proposal = api.input(model.listbox, input);
        let first = model.viewport.first;
        if let Some(msg) = proposal {
            update(&mut model, Msg::Listbox(msg));
        }
        let next = black_box(project(&model));
        let elapsed = clock().saturating_sub(start);
        if step < workload.warmup {
            frame = next;
            continue;
        }
        samples.push(elapsed);
        let (changed, mounted) = diff(&frame, &next);
        if let Some(ListboxMsg::Focus(_)) = proposal {
            counters.focus_moves = counters.focus_moves.saturating_add(1);
            counters.focus_rerenders = counters.focus_rerenders.saturating_add(changed);
        }
        if model.viewport.first != first {
            counters.scrolls = counters.scrolls.saturating_add(1);
            counters.mounted = counters.mounted.saturating_add(mounted);
        }
        frame = next;
    }
    (counters, samples)
}

/// Run the workload and build its report. `None` when there are no timed steps.
pub(crate) fn report(workload: Workload, clock: &mut impl FnMut() -> u64) -> Option<Report> {
    let (counters, samples) = run(workload, clock);
    let samples_len = u64::try_from(samples.len()).ok()?;
    let latency = stats::latency(samples)?;
    Some(Report {
        version: VERSION,
        measure: Measure::ReducerLatency,
        source: workload.source(),
        samples: samples_len,
        p50_ns: latency.p50,
        p95_ns: latency.p95,
        max_ns: latency.max,
        focus_moves: counters.focus_moves,
        focus_rerenders: Some(counters.focus_rerenders),
        frames: None,
        missed_refresh: None,
        scrolls: Some(counters.scrolls),
        mounted: Some(counters.mounted),
        regressions: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    //! Behaviour of the benchmark host. spec: docs/tooling/ui-bench.tool.md#commands
    use super::{Counters, Input, Script, Workload, report, run};
    use ui_primitives::Direction;

    /// A fake clock that advances `tick` nanoseconds per reading.
    fn ticking(tick: u64) -> impl FnMut() -> u64 {
        let mut now = 0_u64;
        move || {
            now = now.saturating_add(tick);
            now
        }
    }

    /// A small list, three rows, no warmup.
    const fn small(steps: u64, seed: u64) -> Workload {
        Workload {
            items: 10,
            rows: 3,
            steps,
            warmup: 0,
            seed,
        }
    }

    /// A seed whose first burst is long enough to walk past the viewport.
    fn down_seed() -> u64 {
        (1..10_000)
            .find(|&seed| {
                let mut script = Script::new(seed);
                (0..6).all(|_| script.input() == Input::Move(Direction::Down))
            })
            .unwrap_or(1)
    }

    /// Two moves inside the window re-render two rows each; four scrolling moves re-render
    /// only the old focus and mount the new one.
    #[test]
    fn focus_and_scroll_counters() {
        let (counters, samples) = run(small(6, down_seed()), &mut ticking(5));
        assert_eq!(samples, [5; 6]);
        assert_eq!(
            counters,
            Counters {
                focus_moves: 6,
                focus_rerenders: 2 * 2 + 4,
                scrolls: 4,
                mounted: 4,
            }
        );
    }

    /// The same seed gives the same counters; the script only emits six-button input.
    #[test]
    fn deterministic_and_remote_only() {
        let workload = Workload {
            items: 1_000_000,
            rows: 9,
            steps: 5_000,
            warmup: 100,
            seed: 7,
        };
        assert_eq!(
            run(workload, &mut ticking(1)).0,
            run(workload, &mut ticking(3)).0
        );
        let timed = report(workload, &mut ticking(4)).map(|timed| {
            (
                timed.measure,
                timed.samples,
                timed.p95_ns,
                timed.missed_refresh,
            )
        });
        assert_eq!(
            timed,
            Some((crate::report::Measure::ReducerLatency, 5_000, 4, None))
        );
        assert_eq!(
            report(
                Workload {
                    steps: 0,
                    ..workload
                },
                &mut ticking(1)
            ),
            None
        );
        let mut script = Script::new(0);
        assert!((0..1_000).all(|_| matches!(
            script.input(),
            Input::Move(Direction::Up | Direction::Down) | Input::Ok | Input::Back
        )));
    }
}
