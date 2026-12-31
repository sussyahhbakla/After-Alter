//! The axes of a variable font, from the button beside the font style in the Character and
//! Properties panels (AE 26: Variable Font in Properties): a slider and a number for each. Where a
//! font is on its axes is in its name ([`bae_text::FontSystem::name_on_axes`], AE's own names), so
//! it is set as any font is: for the characters that are selected, seen while it is dragged, one
//! undo step.

use bae_ui::tr;
use bae_ui::widgets;
use egui::{Id, Sense, Ui, vec2};
use serde_json::{Value as Json, json};

use super::character::{self, Gesture};
use crate::common;

/// Room for the button at the end of the font style's row.
pub(crate) const BUTTON_W: f32 = 26.0;

/// Whether `font` has axes to set.
pub(crate) fn has(font: &str) -> bool {
    !font.is_empty() && !character::font_axes(font).is_empty()
}

/// How finely an axis is set: a weight of 100 to 900 in whole numbers, a slant to a tenth.
fn decimals(axis: &bae_text::FontAxis) -> usize {
    match axis.max - axis.min {
        range if range >= 50.0 => 0,
        range if range >= 5.0 => 1,
        _ => 2,
    }
}

/// Its name in AE's words where it is a registered axis, else as the font calls it.
fn name(axis: &bae_text::FontAxis) -> &str {
    match common::font_axis_name(&axis.tag) {
        tag if tag == axis.tag => &axis.name,
        name => tr(name),
    }
}

/// The button and what it opens. What is set comes as a font into `change`.
pub(crate) fn button(ui: &mut Ui, id: Id, font: &str, change: &mut Json, gesture: &mut Gesture) {
    let id = id.with("axes");
    let open = egui::Popup::is_id_open(ui.ctx(), id);
    let resp = character::style_button(ui, open, None, "T\u{2194}", tr("Variable Font"), true);
    let popup = egui::Popup::menu(&resp).id(id);
    // (Not by a click on a slider.)
    let popup = popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    popup.show(|ui| {
        let axes = character::font_axes(font);
        // While one is dragged the text already has the font of this moment, the project not.
        // Where it is stays what it was as long as another thread has the fonts: without its
        // number the field that is typed in would be gone.
        let known = id.with("places");
        let last = || ui.data(|d| d.get_temp::<Vec<f32>>(known));
        let places = character::font_place(font).or_else(last);
        let Some(places) = places.filter(|p| p.len() == axes.len()) else {
            return;
        };
        ui.data_mut(|d| d.insert_temp(known, places.clone()));
        ui.set_width(250.0);
        for (i, axis) in axes.iter().enumerate() {
            let set = row(ui, id.with(i), axis, f64::from(places[i]), gesture);
            if let Some(value) = set {
                let mut places = places.clone();
                places[i] = value as f32;
                if let Some(name) = character::font_at(font, &places) {
                    change["font"] = json!(name);
                }
            }
        }
    });
}

/// One axis; its new value.
fn row(
    ui: &mut Ui,
    id: Id,
    axis: &bae_text::FontAxis,
    value: f64,
    gesture: &mut Gesture,
) -> Option<f64> {
    let range = f64::from(axis.min)..=f64::from(axis.max);
    let (label, decimals) = (name(axis), decimals(axis));
    let mut set = None;
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let number = id.with("number");
            let model = Some(value);
            set = character::number(
                ui,
                gesture,
                number,
                model,
                "",
                range.clone(),
                decimals,
                label,
            );
        });
    });
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let held = id.with("held");
    let mut v = ui.data(|d| d.get_temp::<f64>(held)).unwrap_or(value);
    let resp = widgets::ae_slider(ui, track, &mut v, range, label);
    let fine = 10f64.powi(decimals as i32);
    let v = (v * fine).round() / fine;
    if resp.is_pointer_button_down_on() {
        ui.data_mut(|d| d.insert_temp(held, v));
        if resp.changed() {
            *gesture = Gesture::Live;
            set = Some(v);
        }
    } else if let Some(v) = ui.data_mut(|d| d.remove_temp::<f64>(held)) {
        *gesture = Gesture::Ended;
        set = (v != value).then_some(v);
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(tag: &str, name: &str, min: f32, max: f32) -> bae_text::FontAxis {
        bae_text::FontAxis {
            tag: tag.into(),
            name: name.into(),
            min,
            default: min,
            max,
        }
    }

    /// An axis is set as finely as it is long, and called as AE calls it, or as the font does.
    #[test]
    fn axes_are_named_and_as_fine_as_they_are_long() {
        let weight = axis("wght", "Gewicht", 100.0, 900.0);
        assert_eq!((name(&weight), decimals(&weight)), ("Weight", 0));
        let slant = axis("slnt", "Slant", -10.0, 0.0);
        assert_eq!(decimals(&slant), 1);
        // (Skia's, from 0.48 to 3.2.)
        assert_eq!(decimals(&axis("wght", "Weight", 0.48, 3.2)), 2);
        assert_eq!(
            name(&axis("XOPQ", "Thick Stroke", 27.0, 175.0)),
            "Thick Stroke"
        );
        assert!(!has(""), "characters in several fonts");
    }
}
