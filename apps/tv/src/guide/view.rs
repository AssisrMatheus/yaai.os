//! Bounded projection and pointer targets for the three guide layouts.
//! screen: docs/screens/live-tv.screen.md#view

use serde_json::{Value, json};

use super::{Channel, Filter, Focus, Guide, Layout, Programme, TABS, remaining};

/// Align the guide with half-hour boundaries.
const TICK: i64 = 1800;
/// Four columns on the TV baseline.
const SPAN: i64 = 4 * TICK;
/// Bound native views even for malformed schedules with seconds-long programmes.
const CELL_LIMIT: usize = 16;

/// A visible cell is either a programme or a gap. Keep gaps tunable.
#[derive(Clone, Copy)]
struct Cell<'a> {
    /// Left edge in epoch seconds.
    start: i64,
    /// Right edge in epoch seconds.
    end: i64,
    /// Absent when the provider has no guide.
    listing: Option<&'a Programme>,
}

/// The schedule immediately surrounding the cursor, plus the initial gap if any.
fn cells(listings: &[Programme], start: i64, end: i64, time: i64, limit: usize) -> Vec<Cell<'_>> {
    let after = remaining(listings, start);
    let skip = after
        .partition_point(|p| p.end <= time)
        .saturating_sub(limit / 2);
    let mut result = Vec::with_capacity(limit);
    let mut cursor = skip
        .checked_sub(1)
        .and_then(|i| after.get(i))
        .map_or(start, |p| p.end);
    for p in after
        .iter()
        .skip(skip)
        .take_while(|p| p.start < end)
        .take(limit)
    {
        if cursor < p.start {
            result.push(Cell {
                start: cursor,
                end: p.start,
                listing: None,
            });
        }
        result.push(Cell {
            start: p.start,
            end: p.end,
            listing: Some(p),
        });
        cursor = p.end;
    }
    if cursor < end
        && after
            .get(skip.saturating_add(limit))
            .is_none_or(|p| p.start >= end)
    {
        result.push(Cell {
            start: cursor,
            end,
            listing: None,
        });
    }
    let first = result
        .partition_point(|cell| cell.end <= time)
        .saturating_sub(limit / 2)
        .min(result.len().saturating_sub(limit));
    drop(result.drain(..first));
    result.truncate(limit);
    result
}

impl Guide {
    /// Keep the anchored time in view while the current window advances.
    fn window(&self, now: i64) -> (i64, i64) {
        let time = self.anchor.max(now);
        let base = now.saturating_sub(now.rem_euclid(TICK));
        let start = if time < base.saturating_add(SPAN) {
            base
        } else {
            time.saturating_sub(time.rem_euclid(TICK))
                .saturating_sub(TICK)
        };
        (start, start.saturating_add(SPAN))
    }

    /// Use one bounded list for rendering and hit testing.
    fn visible_cells(&self, channel: &Channel, now: i64) -> Vec<Cell<'_>> {
        let time = self.anchor.max(now);
        if self.layout == Layout::Simple {
            let listings = self.listings(channel);
            let end = listings
                .last()
                .map_or(now, |p| p.end)
                .max(now.saturating_add(1));
            cells(listings, now, end, time, self.capacity())
        } else {
            let (start, end) = self.window(now);
            let listings = self.listings(channel);
            // No timetable means one full-width tuning target, independent of the clock.
            let first = if listings.is_empty() {
                start
            } else {
                start.max(now)
            };
            cells(listings, first, end, time, CELL_LIMIT)
        }
    }

    /// Merge a station with its selected programme for the fixed detail area.
    fn detail(&self, now: i64) -> Value {
        let Some(channel) = self.channel(self.row) else {
            return Value::Null;
        };
        let show = self.selected(now);
        let next = remaining(self.listings(channel), show.map_or(now, |p| p.end)).first();
        json!({
            "number":self.rows.get(self.row).map_or(0,|i|i.saturating_add(1)),
            "next":next.map_or("",|p|&p.title),"nextStart":next.map_or(0,|p|p.start),
            "name":channel.name,"group":channel.group,"logo":channel.logo,
            "title":show.map_or("", |p| &p.title),
            "description":show.map_or("", |p| &p.description),
            "start":show.map_or(0, |p| p.start),"end":show.map_or(0, |p| p.end),
        })
    }

    /// Return a stable gap target across clock ticks.
    fn cell_token(row: usize, cell: Cell<'_>) -> String {
        if let Some(p) = cell.listing {
            format!("p:{row}:{}", p.start)
        } else {
            format!("g:{row}:{}", cell.end)
        }
    }

    /// Never project a stream address. An empty title selects the localised guide fallback.
    fn project_cells(&self, row: usize, channel: &Channel, now: i64) -> Vec<Value> {
        let time = self.anchor.max(now);
        let fallback = if self.filter == Filter::Vod {
            channel.name.as_str()
        } else {
            ""
        };
        self.visible_cells(channel, now)
            .into_iter()
            .map(|cell| {
                let focus = self.menu.is_none()
                    && self.row == row
                    && self.focus == Focus::Programme
                    && (cell.start..cell.end).contains(&time);
                let reminder = cell.listing.is_some() && self.scheduled(&channel.id, cell.start);
                json!({"title":cell.listing.map_or(fallback, |p| &p.title),
                "start":cell.start,"end":cell.end,"token":format!("{}:{}",self.revision,Self::cell_token(row,cell)),
                "focus":focus,"reminder":reminder})
            })
            .collect()
    }

    /// Render only rows in the viewport. Simple mode has one separate schedule column.
    fn project_row(&self, row: usize, now: i64) -> Option<Value> {
        let c = self.channel(row)?;
        let station = self.filter != Filter::Vod;
        let focus = self.menu.is_none() && self.row == row && self.focus == Focus::Station;
        let cells = if self.layout == Layout::Simple {
            Vec::new()
        } else {
            self.project_cells(row, c, now)
        };
        Some(json!({
            "name":c.name,"group":c.group,"logo":c.logo,"number":self.rows.get(row)?.saturating_add(1),
            "favourite":station && self.prefs.favourites.contains(&c.id),
            "pinned":station && self.prefs.pinned.as_ref() == Some(&c.id),
            "playing":station && self.playing == c.id,"token":format!("{}:s:{row}",self.revision),
            "focus":focus,"selected":self.row == row,"cells":cells,
        }))
    }

    /// Project a fresh, bounded set of labelled controls. All times are epoch seconds.
    #[must_use]
    pub fn view(&self, now: i64) -> Value {
        let (start, end) = self.window(now);
        let rows: Vec<_> = (self.top..self.rows.len())
            .take(self.capacity())
            .filter_map(|row| self.project_row(row, now))
            .collect();
        let tabs: Vec<_> = TABS
            .iter()
            .enumerate()
            .filter(|_| self.layout == Layout::Full)
            .map(|(i, &key)| {
                let (label, value) = self.tab_label(key);
                json!({"label":label,"value":value,"token":format!("{}:t:{i}",self.revision),
                "focus":self.menu.is_none() && self.focus == Focus::Tab(i),
                "active":i==0 || label != key || !value.is_empty()})
            })
            .collect();
        let dropdown = self.menu.as_ref().and_then(|m| m.dropdown.as_ref());
        let dialog = self.menu.as_ref().and_then(|m| m.dialog.as_ref());
        let menu: Vec<_> = self.option_range().filter_map(|i| {
            let (label,value) = self.option(i)?;
            let group = if label == "group" { self.group_status(i) } else { None };
            let active = dropdown.is_some_and(|d| d.selected == Some(i)) || group.is_some_and(|(member, _)| member);
            Some(json!({"label":label,"value":value,"token":format!("{}:m:{i}",self.revision),
                "focus":self.menu.as_ref()?.index==i,"active":active,"count":group.map(|(_, count)| count)}))
        }).collect();
        let programmes = if self.layout == Layout::Simple {
            self.channel(self.row)
                .map(|c| self.project_cells(self.row, c, now))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        json!({"now":now,"start":start,"end":end,"total":self.rows.len(),"query":self.query,
            "groupName":dialog.map(|d| &d.name),"groupToken":dialog.map(|d| &d.token),
            "groupAction":dialog.map(|d| d.action.key()),
            "guided":self.filters.guided,"dropdown":dropdown.and_then(|d| i32::try_from(d.tab).ok()).unwrap_or(-1),
            "expanded":self.expanded,"compact":self.layout==Layout::Compact,"simple":self.layout==Layout::Simple,
            "vod":self.filter==Filter::Vod,"rows":rows,"tabs":tabs,"menu":menu,
            "detail":self.detail(now),"programmes":programmes})
    }

    /// Resolve an enabled target from a currently mounted control. Reject background input.
    pub(super) fn point(&mut self, token: &str, now: i64) -> bool {
        let Some((revision, token)) = token.split_once(':') else {
            return false;
        };
        if revision.parse::<u64>() != Ok(self.revision) {
            return false;
        }
        let Some((kind, rest)) = token.split_once(':') else {
            return false;
        };
        let (index, stamp) = rest.split_once(':').unwrap_or((rest, ""));
        let Ok(i) = index.parse::<usize>() else {
            return false;
        };
        if self.menu.is_some() {
            if kind == "m"
                && stamp.is_empty()
                && self.option_range().contains(&i)
                && let Some(menu) = &mut self.menu
            {
                menu.index = i;
                return true;
            }
            return false;
        }
        if kind == "t" && stamp.is_empty() && self.layout == Layout::Full && i < TABS.len() {
            self.focus = Focus::Tab(i);
            return true;
        }
        if !(self.top..self.top.saturating_add(self.capacity())).contains(&i) {
            return false;
        }
        let Some(channel) = self.channel(i) else {
            return false;
        };
        if kind == "s" && stamp.is_empty() {
            self.focus = Focus::Station;
            self.anchor = 0;
        } else if (self.layout != Layout::Simple || i == self.row)
            && let Some(cell) = self
                .visible_cells(channel, now)
                .into_iter()
                .find(|&cell| Self::cell_token(i, cell) == token)
        {
            self.anchor = if cell.start <= now { 0 } else { cell.start };
            self.focus = Focus::Programme;
        } else {
            return false;
        }
        self.row = i;
        true
    }
}
