//! Stereo output meters, and the Audio Levels of the selected layer on three sliders (AE).
use super::*;
use bae_ui::widgets::HotNumber;
use egui::{Color32, Stroke};

use bae_ui::dialog::{self, Outcome};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

const MINIMUMS: [i8; 8] = [-12, -24, -36, -48, -60, -72, -84, -96];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Options {
    percentage: bool,
    minimum_db: i8,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            percentage: false,
            minimum_db: -12,
        }
    }
}

/// How far the master volume goes down.
const QUIETEST: f64 = -60.0;

impl Options {
    /// Where the meters begin: at −24 dB with AE's slider minimum of −12 dB.
    fn meter_db(self) -> i8 {
        self.minimum_db.min(-24)
    }
    fn display(self, db: f64) -> String {
        if self.percentage {
            format!("{:.1}%", 100.0 * 10.0_f64.powf(db / 20.0))
        } else {
            format!("{db:.1} dB")
        }
    }
    fn parse(self, value: &str) -> Option<f64> {
        let value = value
            .trim()
            .trim_end_matches('%')
            .trim_end_matches("dB")
            .trim()
            .parse::<f64>()
            .ok()?;
        if self.percentage {
            (value >= 0.0).then(|| (20.0 * (value / 100.0).log10()).max(QUIETEST))
        } else {
            Some(value)
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioOptionsDialog {
    current: Arc<Mutex<Options>>,
    draft: Options,
    session: SharedSession,
    /// The volume BAE plays at (AE has none of its own).
    master_db: f64,
}

impl AudioOptionsDialog {
    pub(crate) fn ui(&mut self, ctx: &egui::Context) -> bool {
        let outcome = dialog::window(
            ctx,
            egui::Id::new("audio-options"),
            tr("Audio Options"),
            |ui| {
                ui.set_width(290.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let labels = [tr("Units"), tr("Slider Minimum"), tr("Master Volume")];
                let units = [tr("Decibels (dB)"), tr("Percentage")];
                let label = labels
                    .iter()
                    .map(|l| {
                        let font = theme::body();
                        let galley = ui.painter().layout_no_wrap((*l).into(), font, color::TEXT);
                        galley.size().x
                    })
                    .fold(0.0, f32::max);
                let width = 290.0 - label - 8.0;
                let choose = |ui: &mut Ui, text: &str, id: &str, i: &mut usize, names: &[&str]| {
                    dialog::line(ui, dialog::CONTROL_H, |ui| {
                        dialog::label_to(ui, label, text);
                        dialog::at_x(ui, label + 8.0);
                        let items: Vec<_> = names.iter().map(|n| dialog::Choice::Item(n)).collect();
                        dialog::dropdown(ui, id, i, &items, width);
                    });
                };
                let mut unit = usize::from(self.draft.percentage);
                choose(ui, labels[0], "units", &mut unit, &units);
                self.draft.percentage = unit == 1;
                let texts = MINIMUMS.map(|db| format!("{db} dB"));
                let names: Vec<&str> = texts.iter().map(String::as_str).collect();
                let current = self.draft.minimum_db;
                let mut i = MINIMUMS.iter().position(|m| *m == current).unwrap_or(4);
                choose(ui, labels[1], "minimum", &mut i, &names);
                self.draft.minimum_db = MINIMUMS[i];
                dialog::line(ui, dialog::CONTROL_H, |ui| {
                    dialog::label_to(ui, label, labels[2]);
                    dialog::at_x(ui, label + 8.0);
                    let options = self.draft;
                    let display = move |db: f64| options.display(db);
                    let parse = move |text: &str| options.parse(text);
                    ui.add(
                        HotNumber::new(&mut self.master_db)
                            .label(labels[2])
                            .range(QUIETEST..=12.0)
                            .speed(0.1)
                            .decimals(1)
                            .text(&display, &parse)
                            .boxed(70.0),
                    );
                });
                dialog::buttons(ui, true)
            },
        );
        if outcome == Some(Outcome::Ok) {
            *self.current.lock().unwrap() = self.draft;
            let mut s = self.session.lock();
            s.master_db = self.master_db as f32;
            if let Some(output) = &s.output {
                output.set_gain(10.0_f32.powf(s.master_db / 20.0));
            }
        }
        !matches!(outcome, Some(Outcome::Ok | Outcome::Cancel))
    }
}

pub(crate) struct AudioPanel {
    levels: [f32; 2],
    options: Arc<Mutex<Options>>,
    eval: EvalCache,
}

impl AudioPanel {
    pub(crate) fn from_state(saved: Option<&serde_json::Value>) -> Self {
        let options: Options = saved
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .filter(|o: &Options| MINIMUMS.contains(&o.minimum_db))
            .unwrap_or_default();
        Self {
            levels: [f32::from(options.meter_db()); 2],
            options: Arc::new(Mutex::new(options)),
            eval: EvalCache::default(),
        }
    }

    fn options(&self) -> Options {
        *self.options.lock().unwrap()
    }
}

impl Panel for AudioPanel {
    fn tab(&self, _cx: &PanelContext<'_>) -> TabInfo {
        TabInfo::new(tr("Audio")).min_size(vec2(144.0, 110.0))
    }

    fn menu(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        if ui.button(tr("Options...")).clicked() {
            let session = common::session(cx.resources);
            let master_db = session.lock().master_db.into();
            crate::dialogs::audio_options(
                cx,
                AudioOptionsDialog {
                    current: self.options.clone(),
                    draft: self.options(),
                    session,
                    master_db,
                },
            );
            ui.close();
        }
    }

    fn save_state(&self) -> Option<serde_json::Value> {
        serde_json::to_value(self.options()).ok()
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let session = common::session(cx.resources);
        let (peaks, monitoring, now, layer) = {
            let mut s = session.lock();
            s.sync(cx.stage);
            // (One layer that sounds: with several selected AE's sliders are gray.)
            let layer = match s.selected_layers.as_slice() {
                [one] => bae_media::audio::layer_footage(cx.stage, one).map(|_| one.clone()),
                _ => None,
            };
            (
                s.output.as_ref().map(|o| o.peaks()),
                s.monitoring_audio(),
                s.active_time(),
                layer,
            )
        };
        let options = self.options();
        let minimum = f32::from(options.meter_db());
        let decay = ui.input(|i| i.stable_dt) * 32.0;
        for (channel, level) in self.levels.iter_mut().enumerate() {
            *level = peaks.map_or(minimum, |p| {
                (20.0 * p[channel].log10()).max(*level - decay).max(minimum)
            });
        }
        // AE 26: the meters at the left with their scale, then the sliders of the selected
        // layer's left side, of both and of its right side, their scale and the two values.
        let area = ui.available_rect_before_wrap();
        let height = (ui.available_height() - 38.0).max(48.0);
        let top = area.top() + 14.0;
        let meters = Rect::from_min_size(pos2(area.left() + 13.0, top), vec2(19.0, height));
        let marks = marks(options, height);
        meter_bars(ui, meters, self.levels, options);
        scale(
            ui,
            meters,
            meters.center().x + 34.0,
            Align2::CENTER_CENTER,
            &marks.meters,
        );
        let value = layer.as_ref().and_then(|l| {
            let shown = session.lock().preview_value(l, common::LEVELS).cloned();
            shown.or_else(|| {
                let eval = self.eval.get(cx.stage);
                common::current_value(eval, cx.stage, l, common::LEVELS, now)
            })
        });
        let value = match value {
            Some(Value::Vec2(v)) => Some(v),
            _ => None,
        };
        let levels = value.unwrap_or_default();
        let middle = (levels[0] + levels[1]) / 2.0;
        let mut edit = common::Edit::None;
        let mut apply = |n: common::Num, i: usize| {
            let to = |x: f64| {
                let by = [x - levels[0], x - middle, x - levels[1]][i];
                Value::Vec2([0, 1].map(|c| {
                    if i == 1 || i == 2 * c {
                        levels[c] + by
                    } else {
                        levels[c]
                    }
                }))
            };
            match n {
                common::Num::None => {}
                common::Num::Typing => edit = common::Edit::Typing,
                common::Num::Live(x) => edit = common::Edit::Live(to(x)),
                common::Num::Commit(x) | common::Num::Typed(x) => {
                    edit = common::Edit::Commit(to(x));
                }
            }
        };
        let names = [tr("Left"), tr("Left and Right"), tr("Right")];
        let slide = |i: usize| {
            let x = area.left() + 92.0 + 23.5 * i as f32;
            Rect::from_min_size(pos2(x - 9.0, top), vec2(18.0, height))
        };
        ui.add_enabled_ui(value.is_some(), |ui| {
            for (i, db) in [levels[0], middle, levels[1]].into_iter().enumerate() {
                let n = level_slider(ui, slide(i), names[i], db, options.minimum_db.into());
                apply(n, i);
                if i == 1 {
                    continue;
                }
                let at = pos2(slide(i).center().x, top + height + 14.0);
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_center_size(at, vec2(44.0, 18.0)))
                        .layout(egui::Layout::centered_and_justified(
                            egui::Direction::LeftToRight,
                        )),
                );
                let style = common::NumStyle {
                    trim: true,
                    places: Some(1),
                    share: options.percentage,
                    range: layer
                        .as_ref()
                        .and_then(|l| common::value_range(cx.stage, l, common::LEVELS)),
                    ..Default::default()
                };
                let id = ui.id().with(("level", i));
                let ink = color::ACCENT;
                let n =
                    common::number(&mut child, id, db, common::LEVELS, "", names[i], ink, style);
                apply(n, i);
            }
        });
        let last = slide(2);
        let x = last.center().x + 15.0;
        scale(ui, last, x, Align2::LEFT_CENTER, &marks.slider);
        ui.advance_cursor_after_rect(Rect::from_min_max(
            area.min,
            pos2(last.right(), top + height + 23.0),
        ));
        if let Some(layer) = &layer {
            common::apply_edit(cx, &session, layer, common::LEVELS, now, edit);
        }
        if monitoring || self.levels.iter().any(|level| *level > minimum) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}

/// A scale: text and how far down it is, 0 to 1.
type Marks = Vec<(f32, String)>;

struct Scales {
    /// From the slider minimum to 0 dB.
    meters: Marks,
    /// From the slider minimum to +12 dB.
    slider: Marks,
}

/// The two scales with as many steps as `height` has room for.
fn marks(options: Options, height: f32) -> Scales {
    let scale = |minimum: i8, top: i32| {
        let minimum = i32::from(minimum);
        let span = (top - minimum) as f32;
        // Half decibels: 1.5 dB apart where the panel is high enough (AE).
        let step = [3, 6, 12, 24, 48]
            .into_iter()
            .find(|half| height / (span * 2.0) * *half as f32 >= 15.0)
            .unwrap_or(48);
        (minimum * 2..=top * 2)
            .rev()
            .filter(|half| half % step == 0)
            .map(|half| {
                let db = half as f32 / 2.0;
                let text = if options.percentage {
                    format!("{:.0}%", 100.0 * 10.0_f32.powf(db / 20.0))
                } else if step == 3 {
                    format!("{db:.1}")
                } else {
                    format!("{db:.0}")
                };
                ((top as f32 - db) / span, text)
            })
            .collect()
    };
    Scales {
        meters: scale(options.meter_db(), 0),
        slider: scale(options.minimum_db, 12),
    }
}

fn scale(ui: &Ui, beside: Rect, x: f32, align: Align2, marks: &Marks) {
    for (down, text) in marks {
        let y = egui::lerp(beside.top()..=beside.bottom(), *down);
        ui.painter()
            .text(pos2(x, y), align, text, theme::small(), color::TEXT);
    }
}

/// The left and right output meters: green, yellow from −6 dB, with a box on
/// top that turns red above 0 dB.
fn meter_bars(ui: &Ui, at: Rect, levels: [f32; 2], options: Options) {
    let minimum = f32::from(options.meter_db());
    let y = |db: f32| at.bottom() - (db.clamp(minimum, 0.0) - minimum) / -minimum * at.height();
    let p = ui.painter();
    for (i, label) in ["Left output level", "Right output level"]
        .into_iter()
        .enumerate()
    {
        let left = at.left() + 10.0 * i as f32;
        let bar = Rect::from_min_size(pos2(left, at.top()), vec2(9.0, at.height()));
        p.rect_filled(bar, 0.0, color::FIELD);
        let clip = Rect::from_min_size(pos2(left, at.top() - 9.0), vec2(9.0, 8.0));
        let over = levels[i] > 0.0;
        p.rect_filled(
            clip,
            0.0,
            if over {
                Color32::LIGHT_RED
            } else {
                color::FIELD
            },
        );
        for (low, high, color) in [
            (minimum, -6.0, Color32::from_rgb(75, 175, 86)),
            (-6.0, 0.0, Color32::from_rgb(226, 187, 68)),
        ] {
            let level = levels[i].min(high);
            if level > low {
                let part = Rect::from_x_y_ranges(bar.x_range(), y(level)..=y(low));
                p.rect_filled(part, 0.0, color);
            }
        }
        ui.interact(bar.union(clip), ui.id().with(i), Sense::hover())
            .on_hover_text(format!(
                "{}  {}",
                tr(label),
                options.display(levels[i].into())
            ));
    }
}

/// AE's upright slider: a thin line with a ring on it, which goes where it is pressed.
fn level_slider(ui: &Ui, at: Rect, name: &str, db: f64, minimum: f32) -> common::Num {
    const RADIUS: f32 = 6.5;
    let maximum = common::LEVEL_DRAGGED as f32;
    let span = maximum - minimum;
    let resp = ui.interact(at, ui.id().with(name), Sense::click_and_drag());
    let to = |p: egui::Pos2| {
        let up = ((at.bottom() - p.y) / at.height()).clamp(0.0, 1.0);
        (f64::from(minimum + up * span) * 100.0).round() / 100.0
    };
    let edit = match resp.interact_pointer_pos().map(to) {
        Some(to) if resp.clicked() || resp.drag_stopped_by(egui::PointerButton::Primary) => {
            common::Num::Commit(to)
        }
        Some(to) if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()) => {
            common::Num::Live(to)
        }
        _ => common::Num::None,
    };
    let up = ((db as f32 - minimum) / span).clamp(0.0, 1.0);
    let knob = pos2(at.center().x, at.bottom() - up * at.height());
    let p = ui.painter();
    let line = Stroke::new(1.5, color::NAVIGATOR);
    let gap = RADIUS + 3.0;
    if knob.y - gap > at.top() {
        p.vline(knob.x, at.top()..=knob.y - gap, line);
    }
    if knob.y + gap < at.bottom() {
        p.vline(knob.x, knob.y + gap..=at.bottom(), line);
    }
    let ring = if !ui.is_enabled() {
        color::NAVIGATOR
    } else if resp.hovered() || resp.dragged() {
        Color32::WHITE
    } else {
        color::TEXT_STRONG
    };
    p.circle_stroke(knob, RADIUS - 1.0, Stroke::new(2.0, ring));
    resp.labeled_value(egui::WidgetType::Slider, name, &format!("{db:.2} dB"));
    edit
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_units_preserves_gain_and_silence_is_the_quietest() {
        let options = Options {
            percentage: true,
            minimum_db: -84,
        };
        assert_eq!(options.display(0.0), "100.0%");
        assert_eq!(options.parse("100%"), Some(0.0));
        assert_eq!(options.parse("0%"), Some(QUIETEST));
        assert_eq!(Options::default().parse("-12 dB"), Some(-12.0));
        assert!(MINIMUMS.contains(&Options::default().minimum_db));
    }
}
