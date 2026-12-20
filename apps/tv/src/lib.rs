//! Remote navigation for the TV launcher. Android retains native handles.
//! screen: docs/screens/tv-home.screen.md

use ui_behaviours::roving_focus::{
    Direction, Edge, Orientation, ReadingDirection, RovingFocusOptions, bind_roving_focus,
};
use ui_kernel::Position;

/// Navigation destinations preceding the application grid.
pub const TABS: usize = 9;
/// Number of application tiles in a complete row.
pub const COLUMNS: usize = 5;

/// Inputs delivered by the active TV surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// Move within the current group or yield to its neighbour.
    Move(Direction),
    /// Return to the active tab.
    Back,
    /// Open the current target.
    Activate,
    /// Preview a settled pointer target without activating it.
    Hover(Position),
    /// Activate an explicit accessibility or pointer target.
    Click(Position),
}

/// Requests for the host, never executed during update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Load the current viewer’s personal feed.
    Feed,
    /// Open the viewer's `YouTube` collections.
    YouTube,
    /// Refresh installed applications.
    Discover,
    /// Choose a profile and browse household servers.
    Library,
    /// Find media across the selected viewer’s connections.
    Search,
    /// Open the viewer’s mixed playback queue.
    Queue,
    /// Open the profile’s TV guide.
    LiveTv,
    /// Open internet broadcasts from connected services.
    Streams,
    /// Open the device settings.
    Settings,
    /// Launch an entry in the current snapshot.
    Launch(Position),
}

/// Selection in the top bar or the app grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Home {
    /// Absolute position across the top bar followed by the grid.
    focus: usize,
    /// Active navigation stop, independent of the highlighted tab.
    active: usize,
    /// Length of the current package snapshot.
    count: usize,
    /// Validated viewer preference, absent for the standard layout.
    columns: Option<usize>,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            focus: 2,
            active: 2,
            count: 0,
            columns: None,
        }
    }
}

impl Home {
    /// Match navigation to the rendered grid, falling back for invalid input.
    pub fn set_columns(&mut self, columns: usize) {
        self.columns = matches!(columns, 1..=7).then_some(columns);
    }

    /// Selected control in presentation order.
    #[must_use]
    pub const fn focus(self) -> Position {
        Position(self.focus)
    }

    /// Replace the grid, using its previous package's new position when available.
    pub fn installed(&mut self, count: usize, restored: Option<Position>) {
        self.count = count.min(usize::MAX - TABS);
        if self.focus >= TABS {
            self.focus = restored
                .filter(|p| p.0 < self.count)
                .map_or(self.active, |p| p.0.saturating_add(TABS));
        }
    }

    /// Apply one input and return any requested external operation.
    #[must_use]
    pub fn update(&mut self, input: Input) -> Option<Command> {
        match input {
            Input::Back => self.focus = self.active,
            Input::Move(direction) => self.navigate(direction),
            Input::Hover(Position(index)) => {
                if (TABS..self.count.saturating_add(TABS)).contains(&index) {
                    self.focus = index;
                }
            }
            Input::Click(Position(index)) => {
                if index < self.count.saturating_add(TABS) {
                    self.focus = index;
                    return Some(self.activate());
                }
            }
            Input::Activate => return Some(self.activate()),
        }
        None
    }

    /// Resolve a validated selection to a host request.
    fn activate(&mut self) -> Command {
        match self.focus {
            0 => {
                self.active = 0;
                Command::Search
            }
            1 => Command::Queue,
            2 => {
                self.active = 2;
                Command::Feed
            }
            3 => {
                self.active = 3;
                Command::Library
            }
            4 => {
                self.active = 4;
                Command::YouTube
            }
            5 => {
                self.active = 5;
                Command::Streams
            }
            6 => {
                self.active = 6;
                Command::LiveTv
            }
            7 => {
                self.active = 7;
                Command::Discover
            }
            8 => Command::Settings,
            index => Command::Launch(Position(index.saturating_sub(TABS))),
        }
    }

    /// Let the shared horizontal behaviour handle each row independently.
    fn navigate(&mut self, direction: Direction) {
        let total = self.count.saturating_add(TABS);
        let index = self.focus;
        let grid = index >= TABS;
        let columns = self.columns.unwrap_or(COLUMNS);
        let column = if grid {
            index
                .saturating_sub(TABS)
                .checked_rem(columns)
                .unwrap_or_default()
        } else {
            index
        };
        let start = index.saturating_sub(column);
        let width = if grid {
            columns.min(total.saturating_sub(start))
        } else {
            TABS
        };
        let options = RovingFocusOptions {
            orientation: Orientation::Horizontal,
            reading: ReadingDirection::LeftToRight,
            edge: Edge::Yield,
        };
        self.focus = match direction {
            Direction::Left | Direction::Right => {
                bind_roving_focus(options, width, Some(Position(column)), direction)
                    .map_or(index, |change| start.saturating_add(change.value.0))
            }
            Direction::Up if grid && start == TABS => self.active,
            Direction::Up if grid => index.saturating_sub(columns),
            Direction::Down if !grid && self.count > 0 => TABS,
            Direction::Down if grid && total.saturating_sub(start) > columns => {
                index.saturating_add(columns).min(total.saturating_sub(1))
            }
            Direction::Up | Direction::Down => index,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pointer preview never launches a title or follows a stale position.
    #[test]
    fn hover_only_moves_focus() {
        let mut model = Home::default();
        model.installed(3, None);
        for target in [TABS + 1, TABS + 3, 0] {
            assert_eq!(model.update(Input::Hover(Position(target))), None);
            assert_eq!(model.focus(), Position(TABS + 1));
        }
        assert_eq!(
            model.update(Input::Activate),
            Some(Command::Launch(Position(1)))
        );
    }

    /// A track list advances by one and cannot move sideways.
    #[test]
    fn track_list() {
        let mut model = Home::default();
        model.set_columns(1);
        model.installed(8, None);
        assert_eq!(
            model.update(Input::Click(Position(TABS))),
            Some(Command::Launch(Position(0)))
        );
        for direction in [Direction::Down, Direction::Right, Direction::Left] {
            assert_eq!(model.update(Input::Move(direction)), None);
            assert_eq!(model.focus(), Position(TABS + 1));
        }
    }

    /// Changing density preserves vertical alignment and short-row clamping.
    #[test]
    fn density() {
        for (requested, width) in [
            (0, 5),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 7),
            (usize::MAX, 5),
        ] {
            let mut model = Home::default();
            model.set_columns(requested);
            model.installed(width * 2 + 1, None);
            assert_eq!(
                model.update(Input::Click(Position(TABS + 1))),
                Some(Command::Launch(Position(1)))
            );
            for target in [TABS + width + 1, TABS + width * 2] {
                assert_eq!(model.update(Input::Move(Direction::Down)), None);
                assert_eq!(model.focus(), Position(target));
            }
            assert_eq!(model.update(Input::Move(Direction::Up)), None);
            assert_eq!(model.focus(), Position(TABS + width));
        }
    }

    /// Browse through a short last row, activate and recover after uninstall.
    #[test]
    fn browse_and_restore() {
        let mut model = Home::default();
        model.installed(7, None);
        for key in [
            Direction::Down,
            Direction::Right,
            Direction::Right,
            Direction::Down,
        ] {
            assert_eq!(model.update(Input::Move(key)), None);
        }
        assert_eq!(
            model.update(Input::Activate),
            Some(Command::Launch(Position(6)))
        );
        model.installed(6, Some(Position(3)));
        assert_eq!(model.focus(), Position(TABS + 3));
        model.installed(5, None);
        assert_eq!(model.focus(), Position(2));
    }

    /// Home is central and the visible order is also the remote order.
    #[test]
    fn return_and_activate() {
        let mut model = Home::default();
        assert_eq!(model.update(Input::Activate), Some(Command::Feed));
        for _ in 0..2 {
            assert_eq!(model.update(Input::Move(Direction::Left)), None);
        }
        for command in [
            Command::Search,
            Command::Queue,
            Command::Feed,
            Command::Library,
            Command::YouTube,
            Command::Streams,
            Command::LiveTv,
            Command::Discover,
            Command::Settings,
        ] {
            assert_eq!(model.update(Input::Activate), Some(command));
            assert_eq!(model.update(Input::Move(Direction::Right)), None);
        }
        assert_eq!(model.update(Input::Click(Position(TABS))), None);
        assert_eq!(model.update(Input::Back), None);
        assert_eq!(model.focus(), Position(7));
    }
}

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod preview;
#[cfg(target_os = "android")]
mod styled;

#[cfg(target_os = "android")]
mod youtube;
#[cfg(any(test, target_os = "android"))]
mod youtube_retry;

/// Worker-owned media server sessions.
pub mod library;

/// Virtual TV schedule.
pub mod guide;
/// IPTV source adapters.
pub mod iptv;
#[cfg(any(test, target_os = "android"))]
mod live;

#[cfg(target_os = "android")]
mod broadcasts;
#[cfg(any(test, target_os = "android"))]
mod lengths;
#[cfg(any(test, target_os = "android"))]
mod twitch;
#[cfg(any(test, target_os = "android"))]
mod uploads;

#[cfg(any(test, target_os = "android"))]
mod update;

#[cfg(any(test, target_os = "android"))]
mod phone;
#[cfg(any(test, target_os = "android"))]
mod remote;

#[cfg(any(test, target_os = "android"))]
mod pairing;
