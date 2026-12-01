//! Cumulative instrumentation for real GPUI render calls.
//! spec: docs/specs/gpui-adapter.spec.md

use gpui::{App, Window};
use std::{cell::Cell, io::Write as _, rc::Rc};

/// Render boundary whose projected GPUI elements were rebuilt.
#[derive(Clone, Copy)]
pub(super) enum Boundary {
    /// Screen shell.
    Root {
        /// Whether the window currently mounts the collection and focus regions.
        library: bool,
    },
    /// Visible collection rows.
    Collection(usize),
    /// Independent focus decoration.
    Focus,
}

/// Latest retained element counts and cumulative build counts by boundary.
#[derive(Clone, Copy, Default)]
struct Counts {
    /// Rebuilt roots.
    root: usize,
    /// Rebuilt collection views.
    collection: usize,
    /// Rebuilt focus views.
    focus: usize,
    /// Current visible rows.
    rows: usize,
    /// Live elements emitted by each adapter region.
    live: [usize; 3],
}

/// Optional, UI-thread-local counters. Defer output until after the frame.
#[derive(Clone)]
pub(super) struct Trace {
    /// Absent for ordinary application runs.
    counts: Option<Rc<Cell<Counts>>>,
    /// Report a coherent snapshot once after all dirty regions draw.
    queued: Rc<Cell<bool>>,
    /// Bounded mailbox for output off the UI thread.
    sender: Option<async_channel::Sender<Counts>>,
}

impl Trace {
    /// Read the tracing switch once at composition.
    pub(super) fn start(
        items: usize,
    ) -> std::io::Result<(Self, Option<std::thread::JoinHandle<()>>)> {
        let enabled = std::env::var_os("YAAI_BENCH_TRACE").as_deref() == Some("1".as_ref());
        let (sender, worker) = if enabled {
            let (sender, receiver) = async_channel::bounded::<Counts>(8);
            let worker = std::thread::Builder::new()
                .name("yaai-render-trace".into())
                .spawn(move || {
                    while let Ok(counts) = receiver.recv_blocking() {
                        let elements: usize = counts.live.into_iter().sum();
                        let _ = writeln!(
                            std::io::stderr().lock(),
                            concat!(
                                r#"YAAI_BENCH {{"root":{},"collection":{},"focus":{},"#,
                                r#""rows":{},"items":{},"live_elements":{}}}"#,
                            ),
                            counts.root,
                            counts.collection,
                            counts.focus,
                            counts.rows,
                            items,
                            elements
                        );
                    }
                })?;
            (Some(sender), Some(worker))
        } else {
            (None, None)
        };
        Ok((
            Self {
                counts: enabled.then(|| Rc::new(Cell::default())),
                queued: Rc::default(),
                sender,
            },
            worker,
        ))
    }

    /// Flush buffered snapshots after the event loop exits.
    pub(super) fn finish(&self, worker: Option<std::thread::JoinHandle<()>>) {
        if let Some(sender) = &self.sender {
            let _ = sender.close();
        }
        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }

    /// Record actual projected element counts, coalescing same-frame reports.
    pub(super) fn built(&self, region: Boundary, live: usize, window: &Window, cx: &mut App) {
        let Some(counts) = self.counts.as_ref() else {
            return;
        };
        let mut next = counts.get();
        match region {
            Boundary::Root { library } => {
                if !library {
                    next.live[1] = 0;
                    next.live[2] = 0;
                    next.rows = 0;
                }
                next.root = next.root.saturating_add(1);
                next.live[0] = live;
            }
            Boundary::Collection(rows) => {
                next.collection = next.collection.saturating_add(1);
                next.rows = rows;
                next.live[1] = live;
            }
            Boundary::Focus => {
                next.focus = next.focus.saturating_add(1);
                next.live[2] = live;
            }
        }
        counts.set(next);
        if self.queued.replace(true) {
            return;
        }
        let counts = Rc::clone(counts);
        let queued = Rc::clone(&self.queued);
        let Some(sender) = self.sender.clone() else {
            return;
        };
        window.defer(cx, move |_, _| {
            queued.set(false);
            let _ = sender.force_send(counts.get());
        });
    }
}
