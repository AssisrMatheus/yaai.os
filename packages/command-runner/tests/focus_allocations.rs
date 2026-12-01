//! Compare actual headless dispatch with and without cloning a large model.
//! spec: docs/specs/command-runner.spec.md#rules

use allocation_counter::measure;
use ui_behaviours::roving_focus::{
    Direction, Edge, Orientation, ReadingDirection, RovingFocusOptions, bind_roving_focus,
};
use ui_kernel::Position;
use yaai_tea::{Logic, Loop};

/// Catalogue cardinality held constant across the two experiments.
const ROWS: usize = 4096;
/// Identical input stream length across the two update representations.
const MOVES: usize = 1000;

/// Plain model with allocated catalogue storage and an independent focus location.
#[derive(Clone)]
struct Model {
    /// The same stable placeholder rows in both experiments.
    rows: Vec<u64>,
    /// Current logical focus.
    focused: Option<Position>,
}

/// Both runs use the same update and behaviour. Only the ownership strategy changes.
struct Focus {
    /// Whether to clone and replace the model on each dispatch.
    clone_model: bool,
}

impl Logic for Focus {
    type Model = Model;
    type Msg = Direction;
    type Effect = ();

    fn update(&self, model: &mut Model, direction: Direction) -> Vec<()> {
        if self.clone_model {
            *model = std::hint::black_box(model.clone());
        }
        let options = RovingFocusOptions {
            orientation: Orientation::Horizontal,
            reading: ReadingDirection::LeftToRight,
            edge: Edge::Yield,
        };
        if let Some(change) = bind_roving_focus(options, model.rows.len(), model.focused, direction)
        {
            model.focused = Some(change.value);
        }
        Vec::new()
    }
}

/// Zero heap operations for the hot focus path across the full message loop.
#[test]
fn exclusive_update_eliminates_one_catalogue_copy_per_focus_move() {
    for (clone_model, allocations) in [(false, 0), (true, 1000)] {
        let mut program = Loop::new(
            Focus { clone_model },
            Model {
                rows: vec![0; ROWS],
                focused: Some(Position(0)),
            },
        );
        let measured = measure(|| {
            for _ in 0..MOVES {
                assert_eq!(program.dispatch(Direction::Right), [(); 0]);
            }
        });
        assert_eq!(program.model().focused, Some(Position(MOVES)));
        assert_eq!(measured.count_total, allocations);
        assert_eq!(measured.bytes_total, allocations.saturating_mul(32_768));
    }
}
