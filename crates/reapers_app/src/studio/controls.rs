//! The studio's small controls, built on the Second Ink kit: flat chips
//! (`Chip`) for a choice among a few, a drawn switch (`Toggle`), a 44-point
//! slider under a `SectionHeading`, and WAI-ARIA `sub_tabs`.

use leptoskit::prelude::*;

use crate::theme::Rgb;
use crate::theme::UNBOUND;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::kit::Chip;
use crate::ui::kit::Quiet;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::State;
use crate::ui::kit::SubTab;
use crate::ui::kit::Surface;
use crate::ui::kit::Toggle;
use crate::ui::kit::ToggleKind;
use crate::ui::kit::sub_tabs;

thread_local! {
	/// The specimen's class light, which the studio is lit with as it renders.
	static LIGHT: std::cell::Cell<Rgb> = const { std::cell::Cell::new(UNBOUND) };
}

/// Lights the studio's controls with `light`: the specimen's class spot.
pub fn set_light(light: Rgb) {
	LIGHT.with(|cell| cell.set(light));
}

/// The light the studio is lit with.
pub fn light() -> Rgb {
	LIGHT.with(std::cell::Cell::get)
}

/// What a control does when pressed.
pub type Action = Box<dyn Fn() + Send + Sync>;

/// A row of chips that wraps, spaced on the 4-point grid.
pub fn chips(children: Vec<Element>) -> Element {
	View().class("flex-row flex-wrap gap-2").children(children)
}

/// One choice among a few: a flat Second Ink chip (`≥ 44 pt`, zero radius,
/// `aria_pressed`). `on_press` is `None` for a choice that cannot be made now.
pub fn chip(
	text: &str,
	selected: bool,
	id: impl Into<String>,
	on_press: Option<Action>,
) -> Element {
	let chip = Chip::new(text, selected, light()).test_id(id);
	match on_press {
		Some(on_press) => chip.on_press(on_press),
		None => chip.state(State::Disabled).print(),
	}
}

/// A Second Ink switch row, with optional helper copy beneath.
pub fn switch_row(
	text: &str,
	help: Option<&str>,
	checked: bool,
	id: &str,
	on_toggle: impl Fn(bool) + Send + Sync + 'static,
) -> Element {
	let mut toggle = Toggle::new(ToggleKind::Switch, text, checked, light()).test_id(id);
	if let Some(help) = help {
		toggle = toggle.help(help);
	}
	toggle.on_press(move || on_toggle(!checked))
}

/// A heading with a 44-point touch-target slider under it, over `min..=max`
/// in steps of `step`. `value` is shown at the nearest step; a move proposes
/// the step it lands on.
pub fn slider_row(
	text: &str,
	trailing: Option<String>,
	value: f64,
	(min, max, step): (f64, f64, f64),
	id: &str,
	value_text: String,
	on_change: impl Fn(f64) + Send + Sync + 'static,
) -> Element {
	let snapped = (((value - min) / step).round() * step + min).clamp(min, max);
	let slider = SliderState::new(min, max, snapped, Some(step))
		.or_else(|_| SliderState::new(min, max, min, Some(step)))
		.unwrap_or_default();
	let mut heading = SectionHeading::new(text);
	if let Some(detail) = trailing {
		heading = heading.detail(detail);
	}
	View()
		.class("w-full gap-1 pt-5")
		.child(heading.view())
		.child(
			Slider(slider)
				.class(format!("w-full h-[{}px]", space::TARGET))
				.accessibility_label(text.to_owned())
				.aria_value_text(value_text)
				.test_id(id.to_owned())
				.on_value_change(on_change),
		)
}

/// The tabs across a section: a WAI-ARIA tablist with neutral labels and a
/// drawn spot underline on the active tab.
pub fn tabs(accessible_label: &str, entries: Vec<(&str, &str, bool, Action)>) -> Element {
	let items = entries
		.into_iter()
		.map(|(name, id, chosen, on_press)| {
			SubTab {
				label: name.to_owned(),
				test_id: id.to_owned(),
				active: chosen,
				open: on_press,
			}
		})
		.collect();
	sub_tabs(items, light(), Surface::Vigil, accessible_label)
}

/// A small quiet action under a rough underline.
pub fn text_button(text: &str, id: &str, on_press: impl Fn() + Send + Sync + 'static) -> Element {
	Quiet::new(text).test_id(id).on_press(on_press)
}

/// Running help under a control.
pub fn help(text: impl Into<String>) -> Element {
	View().class("pt-2").child(aside(text))
}
