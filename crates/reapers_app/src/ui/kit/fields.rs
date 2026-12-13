//! Form fields (§8): the input, and the switch, checkbox and radio, each
//! supporting both the dark vigil page and opaque paper sheets ([`Surface`]).

use leptoskit::native::Invalid;
use leptoskit::native::Role;
use leptoskit::prelude::*;

use super::Action;
use super::State;
use super::Surface;
use super::crop_marks_on;
use super::measure;
use super::with_tap;
use crate::l10n::Messages as _;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::ink::Ink;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::text::alert_body;
use crate::ui::text::aside;
use crate::ui::text::body;
use crate::ui::text::label;
use crate::ui::text::wound_words;

/// What a field does with its words as they are written.
type OnChange = Box<dyn Fn(&str) + Send + Sync + 'static>;

/// What an input holds, and how it is printed (§8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FieldState {
	/// Empty, waiting for words.
	#[default]
	Empty,
	/// Being written in: crop marks and a 2.2-point outline. A live field
	/// shows them whenever it has the keyboard.
	Focused,
	/// Holding words.
	Filled,
	/// Holding words that will not do, and saying why: a torn wound
	/// underline, and the reason beside a drawn wound cross.
	Error(String),
	/// Not available: a dashed muted outline.
	Disabled,
}

/// A text input: a rough outline on its surface, the words in Text at s4
/// (17/22 in `rem`), and its label in Figures above it.
pub struct Field {
	label: String,
	value: String,
	placeholder: Option<String>,
	autocomplete: Option<String>,
	read_only: bool,
	surface: Surface,
	state: FieldState,
	test_id: String,
}

impl Field {
	/// A field named `label`, known to tests as `test_id`. Its box takes
	/// `test_id`, and the input inside it `test_id` and `-input`.
	pub fn new(label: impl Into<String>, test_id: impl Into<String>) -> Self {
		Self {
			label: label.into(),
			value: String::new(),
			placeholder: None,
			autocomplete: None,
			read_only: false,
			surface: Surface::Vigil,
			state: FieldState::Empty,
			test_id: test_id.into(),
		}
	}

	#[must_use]
	pub fn value(mut self, value: impl Into<String>) -> Self {
		self.value = value.into();
		self
	}

	#[must_use]
	pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
		self.placeholder = Some(placeholder.into());
		self
	}

	#[must_use]
	pub fn autocomplete(mut self, hint: impl Into<String>) -> Self {
		self.autocomplete = Some(hint.into());
		self
	}

	#[must_use]
	pub const fn read_only(mut self) -> Self {
		self.read_only = true;
		self
	}

	#[must_use]
	pub const fn surface(mut self, surface: Surface) -> Self {
		self.surface = surface;
		self
	}

	#[must_use]
	pub const fn on_paper(self) -> Self {
		self.surface(Surface::Paper)
	}

	/// Prints the field in `state`.
	#[must_use]
	pub fn state(mut self, state: FieldState) -> Self {
		self.state = state;
		self
	}

	/// The field, calling `on_change` with its words as they are written.
	pub fn on_change(self, on_change: impl Fn(&str) + Send + Sync + 'static) -> Element {
		self.build(Some(Box::new(on_change)))
	}

	/// A print of one of its states, taking no words.
	pub fn print(self) -> Element {
		self.build(None)
	}

	#[allow(
		clippy::too_many_lines,
		reason = "one input control, read top to bottom"
	)]
	fn build(self, on_change: Option<OnChange>) -> Element {
		const HEIGHT: f32 = 48.0;
		let Self {
			label: name,
			value,
			placeholder,
			autocomplete,
			read_only,
			surface,
			state,
			test_id,
		} = self;
		let width = measure();
		let seed = seed_for(&test_id);
		let disabled = state == FieldState::Disabled;
		let (active_ink, muted_ink, error_ink) = match surface {
			Surface::Vigil => (PAPER, ASH, PAPER),
			Surface::Paper => (KEY, RAISED, WOUND),
		};
		let frame = Recipe::twice(Mark::frame(width, HEIGHT, 2.5), seed);
		// The focus outline is its own layer in the box's text colour, clear
		// at rest; the web shell (`assets/app.css`) inks it while the text
		// input inside this wrapper has keyboard focus.
		let focus_ink = if state == FieldState::Focused {
			format!("text-[{}]", active_ink.hex())
		} else {
			"text-[#00000000]".to_owned()
		};
		let plate = Plate::new(width, HEIGHT).stroke(&frame, Ink::Current, stroke::EMPHASIS);
		let plate = if disabled {
			plate.dashed(&frame, muted_ink, stroke::SLIP, 5.0, 5.0)
		} else {
			plate.stroke(&frame, active_ink, stroke::SLIP)
		};
		let words = if disabled { muted_ink } else { active_ink };
		let mut input = TextInput()
			.class(format!(
				"w-full bg-[#00000000] font-[var(--text)] text-[1.0625rem] leading-[1.294] text-[{}]",
				words.hex()
			))
			.value(value)
			.accessibility_label(name.clone())
			.test_id(format!("{test_id}-input"));
		if let Some(placeholder) = placeholder {
			input = input.placeholder(placeholder);
		}
		if let Some(hint) = autocomplete {
			input = input.autocomplete(hint);
		}
		if read_only {
			input = input.read_only(true);
		}
		if let FieldState::Error(reason) = &state {
			input = input
				.aria_invalid(Invalid::True)
				.aria_description(reason.clone());
		}
		input = match on_change {
			Some(on_change) if !disabled && !read_only => {
				input.on_change(move |text| on_change(text))
			}
			_ => input.enabled(!disabled),
		};
		let mut field = View()
			.class(format!(
				"relative w-full min-h-[{HEIGHT}px] justify-center px-3 {focus_ink}"
			))
			.test_id(test_id)
			.child(plate.over())
			.child(input);
		if state == FieldState::Focused {
			field = field.child(crop_marks_on(surface));
		}
		let mut column = View()
			.class("w-full gap-2")
			.child(label(&name, Step::S2.size(), muted_ink))
			.child(field);
		if let FieldState::Error(reason) = state {
			let tear: Vec<(f32, f32)> = (0..=24)
				.map(|step| {
					let x = step as f32 * width / 24.0;
					let y = if step % 2 == 0 { 1.0 } else { 3.5 };
					(x, y)
				})
				.collect();
			column = column
				.child(
					View()
						.class("relative w-full h-[5px] -mt-1")
						.aria_hidden(true)
						.child(
							Plate::new(width, 5.0)
								.stroke(
									&Recipe::once(Mark::path(&tear, false), seed.wrapping_add(1)),
									WOUND,
									stroke::EMPHASIS,
								)
								.over(),
						),
				)
				.child(wound_words(
					alert_body(reason, Step::S3.size(), error_ink),
					Step::S3.size(),
				));
		}
		column
	}
}

/// What kind of choice a toggle is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToggleKind {
	/// On or off, at once.
	Switch,
	/// One of several that may all be chosen.
	Checkbox,
	/// One of several, only one of which is chosen.
	Radio,
}

/// A switch, a checkbox or a radio: a rough outline on its surface, the
/// word "On" or "Off" in Figures beside it, and its label, in a target at
/// least 44 points tall (§8).
///
/// - **On:** spot hachure inside (or key hachure on paper), a solid
///   knob/tick/dot, and "On".
/// - **Off:** a muted outline, a hollow knob inset at `(4, 4)` for switches,
///   and "Off".
/// - **Pressed:** the hachure prints at once, held.
/// - **Focused:** crop marks.
/// - **Busy:** holds its print and ignores presses (`aria_busy`).
/// - **Disabled:** dashed muted outline, preserving the on/off indicator
///   geometry so a disabled-on toggle stays visually honest.
pub struct Toggle {
	kind: ToggleKind,
	label: String,
	help: Option<String>,
	on: bool,
	spot: Rgb,
	surface: Surface,
	state: State,
	test_id: Option<String>,
}

impl Toggle {
	pub fn new(kind: ToggleKind, label: impl Into<String>, on: bool, spot: Rgb) -> Self {
		Self {
			kind,
			label: label.into(),
			help: None,
			on,
			spot,
			surface: Surface::Vigil,
			state: State::Rest,
			test_id: None,
		}
	}

	/// A short helper sentence printed beneath the toggle.
	#[must_use]
	pub fn help(mut self, text: impl Into<String>) -> Self {
		self.help = Some(text.into());
		self
	}

	#[must_use]
	pub const fn surface(mut self, surface: Surface) -> Self {
		self.surface = surface;
		self
	}

	#[must_use]
	pub const fn on_paper(self) -> Self {
		self.surface(Surface::Paper)
	}

	/// Prints the toggle in `state`.
	#[must_use]
	pub const fn state(mut self, state: State) -> Self {
		self.state = state;
		self
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = Some(id.into());
		self
	}

	/// The toggle, doing `action` when it is pressed at rest.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	/// A print of one of its states, with nothing to do.
	pub fn print(self) -> Element {
		self.build(None)
	}

	/// The drawn control: its outline, its hachure in the toggle's text
	/// colour, and its knob, tick or dot.
	fn control(&self, seed: u32) -> (Element, f32) {
		let disabled = self.state.is_disabled();
		let (active_ink, muted_ink) = match self.surface {
			Surface::Vigil => (PAPER, ASH),
			Surface::Paper => (KEY, RAISED),
		};
		let outline = if disabled || !self.on {
			muted_ink
		} else {
			active_ink
		};
		let indicator = if disabled { muted_ink } else { active_ink };
		let (width, height) = match self.kind {
			ToggleKind::Switch => (44.0, 24.0),
			ToggleKind::Checkbox | ToggleKind::Radio => (24.0, 24.0),
		};
		let shape = match self.kind {
			ToggleKind::Switch | ToggleKind::Checkbox => Mark::frame(width, height, 1.5),
			ToggleKind::Radio => Mark::circle(12.0, 12.0, 10.5),
		};
		let inside: Vec<(f32, f32)> = match self.kind {
			ToggleKind::Switch | ToggleKind::Checkbox => {
				vec![
					(2.0, 2.0),
					(width - 2.0, 2.0),
					(width - 2.0, height - 2.0),
					(2.0, height - 2.0),
				]
			}
			ToggleKind::Radio => {
				(0..12)
					.map(|step| {
						let angle = step as f32 / 12.0 * std::f32::consts::TAU;
						(12.0 + 8.5 * angle.cos(), 12.0 + 8.5 * angle.sin())
					})
					.collect()
			}
		};
		let frame = Recipe::twice(shape, seed);
		let mut plate = Plate::new(width, height).stroke(
			&Recipe::once(Mark::hatch(&inside, 3.4, 60), seed.wrapping_add(1)),
			Ink::Current,
			1.1,
		);
		plate = if disabled {
			plate.dashed(&frame, muted_ink, stroke::TOGGLE, 4.0, 4.0)
		} else {
			plate.stroke(&frame, outline, stroke::TOGGLE)
		};
		// Keep checked geometry visible even when disabled so a locked-on
		// toggle never visually lies about its state.
		if self.on {
			plate = match self.kind {
				ToggleKind::Switch => plate.flood(width - 20.0, 4.0, 16.0, 16.0, indicator),
				ToggleKind::Checkbox => {
					plate.stroke(
						&Recipe::twice(
							Mark::path(&[(5.0, 12.5), (10.0, 17.5), (19.5, 5.5)], false),
							seed.wrapping_add(2),
						),
						indicator,
						stroke::EMPHASIS,
					)
				}
				ToggleKind::Radio => {
					plate.fill(
						&Recipe::once(Mark::waxing(12.0, 12.0, 4.5, 1.0), 0),
						indicator,
					)
				}
			};
		} else if self.kind == ToggleKind::Switch {
			plate = plate.stroke(
				&Recipe::once(Mark::rect(4.0, 4.0, 16.0, 16.0, 0.0), seed.wrapping_add(3)),
				outline,
				1.2,
			);
		}
		(plate.sized(), width)
	}

	fn build(self, action: Option<Action>) -> Element {
		let words = crate::app::messages();
		let seed = seed_for(&self.label);
		let disabled = self.state.is_disabled();
		let (active_ink, muted_ink, hatch_hex) = match self.surface {
			Surface::Vigil => (PAPER, ASH, self.spot.hex()),
			// Never print light spot ink directly onto cream paper (§3.2).
			Surface::Paper => (KEY, RAISED, KEY.hex_alpha(0.32)),
		};
		let (control, _) = self.control(seed);
		let hachure =
			if (self.on && !disabled) || matches!(self.state, State::Pressed | State::Busy) {
				format!("text-[{hatch_hex}]")
			} else if self.state == State::Rest {
				format!("text-[#00000000] active:text-[{hatch_hex}]")
			} else {
				"text-[#00000000]".to_owned()
			};
		let role = match self.kind {
			ToggleKind::Switch => Role::Switch,
			ToggleKind::Checkbox => Role::Checkbox,
			ToggleKind::Radio => Role::Radio,
		};
		let name = if disabled { muted_ink } else { active_ink };
		let word = if self.on {
			words.common_on()
		} else {
			words.common_off()
		};
		let word_colour = if self.on && !disabled {
			active_ink
		} else {
			muted_ink
		};
		let mut toggle = Pressable(self.label.clone())
			.class(format!(
				"relative w-full min-h-[{target}px] flex-row items-center gap-3 py-1 {hachure}",
				target = space::TARGET
			))
			.role(role)
			.aria_checked(self.on)
			.child(control)
			.child(View().class("min-w-[32px] shrink-0").child(label(
				word,
				Step::S1.size(),
				word_colour,
			)))
			.child(body(self.label, Step::S4.size(), name).class("flex-1 min-w-0"));
		if let Some(id) = self.test_id {
			toggle = toggle.test_id(id);
		}
		if self.state == State::Focused {
			toggle = toggle.child(crop_marks_on(self.surface));
		}
		let toggle = match (action, self.state) {
			(Some(action), State::Rest) => toggle.on_press(action),
			(_, State::Busy) => toggle.aria_busy(true).enabled(false),
			(_, State::Disabled) => toggle.enabled(false),
			_ => toggle,
		};
		match self.help {
			Some(help) => {
				let caption = match self.surface {
					Surface::Vigil => aside(help),
					Surface::Paper => body(help, Step::S3.size(), RAISED),
				};
				View().class("w-full gap-1").child(toggle).child(caption)
			}
			None => toggle,
		}
	}
}
