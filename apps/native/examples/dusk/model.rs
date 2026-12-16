//! Pure inspector state and shader inputs.
//! screen: docs/screens/dusk.screen.md

/// One control remembers its last strength while bypassed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Effect {
    /// Position on the percentage scale.
    pub(super) amount: u8,
    /// Include this contribution.
    pub(super) enabled: bool,
}

/// Inspector state in display order.
#[derive(Clone)]
pub(super) struct Model {
    /// Successive compositions.
    pub(super) seed: u16,
    /// Persistent playback, black point and camera followed by three cloud controls.
    pub(super) playback: [Effect; 6],
    /// Independent clock rates. The midpoint means normal speed.
    pub(super) rates: [Effect; 8],
    /// Active composition.
    pub(super) style: usize,
    /// Nonempty RGB stops.
    pub(super) colors: Vec<[u8; 3]>,
    /// Current stop.
    pub(super) selected: usize,
    /// Eight rows per group.
    pub(super) effects: [Effect; 24],
    /// Current group.
    pub(super) group: usize,
    /// Keyboard focus.
    pub(super) row: usize,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            rates: [Effect {
                enabled: true,
                amount: 50,
            }; 8],
            style: 0,
            seed: 0,
            playback: [28, 48, 62, 0, 52, 68].map(|amount| Effect {
                amount: if amount == 0 { 80 } else { amount },
                enabled: amount != 0,
            }),
            colors: vec![
                [39, 85, 243],
                [115, 200, 255],
                [255, 194, 154],
                [255, 93, 50],
            ],
            selected: 0,
            effects: [
                54, 42, 16, 50, 50, 50, 12, 0, 74, 47, 44, 68, 43, 52, 38, 48, 42, 12, 22, 53, 50,
                54, 50, 32,
            ]
            .map(|amount| Effect {
                amount: if amount == 0 { 40 } else { amount },
                enabled: amount > 0,
            }),
            group: 0,
            row: 0,
        }
    }
}

/// Inputs shared by keyboard and pointer.
#[derive(Clone, Copy)]
pub(super) enum Edit {
    /// New scene.
    Generate,
    /// Replay the preceding seed.
    Previous,
    /// Apply composition settings.
    Style(usize),
    /// Grow the palette.
    Add,
    /// Remove the current stop.
    Remove,
    /// Select an existing stop.
    Select(usize),
    /// Switch groups.
    Group(usize),
    /// Move keyboard focus.
    Focus(usize),
    /// Toggle effect by absolute index.
    Toggle(usize),
    /// Set RGB or effect row by visible position.
    Set(usize, u8),
}

impl Model {
    /// Apply a single message. Rows 0–3 are actions, 4–6 RGB, 7 group, 8–15 effects.
    pub(super) fn update(&mut self, edit: Edit) {
        match edit {
            Edit::Style(i) => {
                let [_, _, _, brightness, scale, filaments] = &mut self.playback;
                brightness.enabled = i == 4;
                if i == 4 {
                    for (control, amount) in [(brightness, 80), (scale, 52), (filaments, 68)] {
                        *control = Effect {
                            amount,
                            enabled: true,
                        };
                    }
                }
                let values = match i {
                    4 => [
                        38, 23, 12, 50, 50, 50, 0, 0, 0, 36, 9, 0, 56, 32, 27, 0, 22, 6, 12, 54,
                        50, 56, 50, 37,
                    ],
                    1 => [
                        24, 18, 10, 50, 50, 44, 0, 56, 30, 42, 14, 85, 38, 66, 34, 96, 44, 8, 29,
                        55, 50, 50, 50, 48,
                    ],
                    2 => [
                        14, 0, 0, 50, 50, 72, 83, 0, 16, 52, 94, 0, 30, 22, 17, 0, 41, 10, 6, 32,
                        56, 42, 58, 12,
                    ],
                    3 => [
                        0, 0, 0, 50, 50, 54, 0, 0, 85, 38, 22, 0, 0, 0, 0, 0, 48, 8, 36, 52, 50,
                        60, 50, 56,
                    ],
                    _ => {
                        self.style = 0;
                        self.effects = Self::default().effects;
                        return;
                    }
                };
                self.effects = values.map(|amount| Effect {
                    amount: if amount == 0 { 40 } else { amount },
                    enabled: amount > 0,
                });
                self.style = i;
            }
            Edit::Previous => self.seed = self.seed.wrapping_sub(1),
            Edit::Generate => self.seed = self.seed.wrapping_add(1),
            Edit::Add => {
                self.selected = self.colors.len();
                self.colors.push([195, 128, 241]);
            }
            Edit::Remove => {
                if self.colors.len() > 1 {
                    let _ = self.colors.remove(self.selected);
                    self.selected = self.selected.saturating_sub(1);
                }
            }
            Edit::Select(i) => self.selected = i.checked_rem(self.colors.len()).unwrap_or_default(),
            Edit::Group(i) => self.group = i % 4,
            Edit::Focus(i) => self.row = i % 23,
            Edit::Toggle(i) => {
                if let Some(effect) = self
                    .effects
                    .iter_mut()
                    .chain(&mut self.playback)
                    .chain(&mut self.rates)
                    .nth(i)
                {
                    effect.enabled = !effect.enabled;
                }
            }
            Edit::Set(row, value) => {
                self.row = row;
                let index = self.index(row);
                if let Some(channel) = self
                    .colors
                    .get_mut(self.selected)
                    .and_then(|color| color.get_mut(row.wrapping_sub(4)))
                {
                    *channel = value;
                } else if let Some(effect) = self
                    .effects
                    .iter_mut()
                    .chain(&mut self.playback)
                    .chain(&mut self.rates)
                    .nth(index)
                {
                    *effect = Effect {
                        amount: value.min(100),
                        enabled: true,
                    };
                }
            }
        }
    }
    /// Map a visible row to its group offset.
    pub(super) const fn index(&self, row: usize) -> usize {
        if row >= 17 {
            return row.saturating_add(7);
        }
        if self.group == 3 {
            return row.saturating_add(22);
        }
        self.group
            .saturating_mul(8)
            .saturating_add(row.saturating_sub(8))
    }

    /// Translate arrows and OK into the same messages as clicks.
    pub(super) fn key(&self, key: &str) -> Option<Edit> {
        let step = match key {
            "up" => return Some(Edit::Focus(self.row.saturating_add(22) % 23)),
            "down" => return Some(Edit::Focus(self.row.saturating_add(1))),
            "left" => -1,
            "right" => 1,
            "enter" | "space" => 0,
            _ => return None,
        };
        let cycle = |current: usize, count: usize| {
            if step < 0 {
                current
                    .checked_sub(1)
                    .unwrap_or_else(|| count.saturating_sub(1))
            } else {
                current
                    .saturating_add(1)
                    .checked_rem(count)
                    .unwrap_or_default()
            }
        };
        let adjust = |value: u8| {
            if step < 0 {
                value.saturating_sub(1)
            } else {
                value.saturating_add(1)
            }
        };
        Some(match self.row {
            0 if step < 0 => Edit::Previous,
            0 => Edit::Generate,
            1 => Edit::Select(cycle(self.selected, self.colors.len())),
            2 if step == 0 => Edit::Remove,
            3 if step == 0 => Edit::Add,
            4..=6 => Edit::Set(
                self.row,
                adjust(
                    *self
                        .colors
                        .get(self.selected)?
                        .get(self.row.saturating_sub(4))?,
                ),
            ),
            7 => Edit::Group(cycle(self.group, 4)),
            16 => Edit::Style(cycle(self.style, 5)),
            8.. if step == 0 => Edit::Toggle(self.index(self.row)),
            8.. => Edit::Set(
                self.row,
                adjust(
                    self.effects
                        .iter()
                        .chain(&self.playback)
                        .chain(&self.rates)
                        .nth(self.index(self.row))?
                        .amount,
                ),
            ),
            _ => return None,
        })
    }

    /// Rates use a quadratic scale for fine control at low speeds.
    pub(super) fn rates(&self) -> [f64; 8] {
        let [master, ..] = self.playback;
        let scale = if master.enabled {
            0.028 * (f64::from(master.amount) / 28.).powi(2)
        } else {
            0.
        };
        self.rates.map(|e| {
            if e.enabled {
                scale * (f64::from(e.amount) / 50.).powi(2)
            } else {
                0.
            }
        })
    }

    /// Contiguous shader storage. Neutral midpoint for signed and gain controls.
    pub(super) fn inputs(&self) -> Vec<f32> {
        let mut data = vec![f32::from(self.seed)];
        data.extend(self.effects.iter().enumerate().map(|(i, e)| {
            if e.enabled {
                f32::from(e.amount) / 100.
            } else if matches!(i, 3 | 4 | 19..=22) {
                0.5
            } else {
                0.
            }
        }));
        data.push(f32::from(u8::try_from(self.style).unwrap_or_default()));
        let [_, black, camera, brightness, scale, filaments] = self.playback;
        data.extend([0.; 8]);
        data.push(0.);
        data.extend([black, camera, brightness, scale, filaments].map(|e| {
            if e.enabled {
                f32::from(e.amount) / 100.
            } else {
                0.
            }
        }));
        for color in &self.colors {
            data.extend(color.map(|c| f32::from(c) / 255.));
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_independent_rate_can_freeze_and_resume() {
        let mut model = Model::default();
        let before = model.rates();
        model.update(Edit::Group(3));
        model.update(Edit::Toggle(model.index(8)));
        let mut expected = before;
        if let Some(rate) = expected.first_mut() {
            *rate = 0.;
        }
        assert_eq!(model.rates().map(f64::to_bits), expected.map(f64::to_bits));
        model.update(Edit::Toggle(model.index(8)));
        assert_eq!(model.rates().map(f64::to_bits), before.map(f64::to_bits));
        model.update(Edit::Set(17, 0));
        assert!(model.rates().iter().all(|rate| *rate == 0.));
    }

    #[test]
    fn camera_rates_change_one_channel_at_a_time() {
        let mut model = Model::default();
        model.update(Edit::Group(3));
        let before = model.rates();
        for row in 10..=12 {
            model.update(Edit::Set(row, 75));
            let changed = model.rates();
            model.update(Edit::Toggle(model.index(row)));
            let paused = model.rates();
            for (channel, ((base, faster), stopped)) in
                before.into_iter().zip(changed).zip(paused).enumerate()
            {
                if row == channel.saturating_add(8) {
                    assert!(faster > base);
                    assert_eq!(stopped.to_bits(), 0_f64.to_bits());
                } else {
                    assert_eq!(base.to_bits(), faster.to_bits());
                    assert_eq!(base.to_bits(), stopped.to_bits());
                }
            }
            model.update(Edit::Set(row, 50));
        }
    }

    #[test]
    fn selection_and_navigation_keep_the_frame() {
        let mut model = Model::default();
        let before = model.inputs();
        for edit in [
            Edit::Select(2),
            Edit::Focus(7),
            Edit::Group(2),
            Edit::Set(4, 255),
        ] {
            model.update(edit);
            assert_eq!(before, model.inputs());
        }
    }

    #[test]
    fn nonempty_palette_and_reversible_bypass() {
        let mut model = Model::default();
        for _ in 0..8 {
            model.update(Edit::Remove);
        }
        assert_eq!(model.colors.len(), 1);
        model.update(Edit::Set(8, 0));
        model.update(Edit::Toggle(0));
        model.update(Edit::Toggle(0));
        assert_eq!(model.effects.first().map(|e| e.amount), Some(0));
        let original = model.inputs();
        model.update(Edit::Toggle(7));
        assert_ne!(original, model.inputs());
        model.update(Edit::Toggle(7));
        assert_eq!(original, model.inputs());
        for _ in 0..32 {
            model.update(Edit::Add);
        }
        assert_eq!(model.colors.len(), 33);
        assert_eq!(model.inputs().len(), 40 + 33 * 3);
    }
}
