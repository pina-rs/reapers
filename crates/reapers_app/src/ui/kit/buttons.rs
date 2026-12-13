//! The buttons (§8): the primary, one to a screen at most, printed in the
//! spot; the secondary, a rough outline; the quiet, words with a rule under
//! them; the back button; and flat Second Ink option chips. Each calls
//! [`platform::tap`] before its action, as every button in the game does.

use leptoskit::prelude::*;

use super::Action;
use super::State;
use super::Surface;
use super::crop_marks_on;
use super::marks::arrow;
use super::marks::back_arrow;
use super::measure;
use super::snap;
use super::steady;
use super::with_tap;
use crate::l10n::Messages as _;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::display_fits_line;
use crate::theme::fit_display_line;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::ink::Ink;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::text::aside;
use crate::ui::text::body;
use crate::ui::text::display_words;
use crate::ui::text::figure;
use crate::ui::text::label;

/// The lip's hatch at rest: key at 55%.
const LIP_AT_REST: &str = "#16121a8c";
/// How tall the hatched lip is, at the foot of the primary.
const LIP: f32 = 10.0;
/// Room the label leaves at the button's ends (on the 4 pt grid).
const INSET: f32 = 16.0;

/// The hatch a pressed outline shows on vigil: paper at 22% (keeps paper
/// text > 5.7:1 WCAG AA even across the hatch).
const PRESSED_HATCH_VIGIL: &str = "#ece3cf38";
/// The hatch a pressed outline shows on paper: key at 22% (keeps key text
/// > 9.0:1 WCAG AAA across the hatch).
const PRESSED_HATCH_PAPER: &str = "#16121a38";

/// The one primary action on a screen: a spot flood under a rough key
/// frame, the label in Display, and a hatched lip at its foot.
///
/// - **Rest:** the spot plate sits 3 points down and right, out of
///   register. Under reduced motion it sits in register.
/// - **Pressed:** the frame and its label slide into register with the spot
///   (the snap spring). Under reduced motion the lip darkens instead.
/// - **Focused:** crop marks.
/// - **Busy:** the lip prints dark, a subtle key hatch overlays the face,
///   and the button takes no second press.
/// - **Disabled:** the spot gives way to a key hatch on scrim (where ash
///   holds 5.41:1 at every size), the label prints in ash, and the reason
///   is set underneath in surface-safe muted ink.
pub struct Primary {
	label: String,
	detail: Option<String>,
	spot: Rgb,
	surface: Surface,
	state: State,
	reason: Option<String>,
	test_id: Option<String>,
}

impl Primary {
	/// A primary that says `label`, printed in `spot`, the bound reaper's
	/// light.
	pub fn new(label: impl Into<String>, spot: Rgb) -> Self {
		Self {
			label: label.into(),
			detail: None,
			spot,
			surface: Surface::Vigil,
			state: State::Rest,
			reason: None,
			test_id: None,
		}
	}

	/// A figure at its right edge, with a drawn arrow after it: "2 nearby".
	#[must_use]
	pub fn detail(mut self, detail: impl Into<String>) -> Self {
		self.detail = Some(detail.into());
		self
	}

	/// Sets the ground this button sits on.
	#[must_use]
	pub const fn surface(mut self, surface: Surface) -> Self {
		self.surface = surface;
		self
	}

	/// Prints this button on a [`super::PaperSheet`] or [`super::Slip`].
	#[must_use]
	pub const fn on_paper(self) -> Self {
		self.surface(Surface::Paper)
	}

	/// Prints the button in `state`.
	#[must_use]
	pub const fn state(mut self, state: State) -> Self {
		self.state = state;
		self
	}

	/// The button unavailable, with `reason` underneath ("Needs 40 soul").
	#[must_use]
	pub fn disabled(mut self, reason: impl Into<String>) -> Self {
		self.state = State::Disabled;
		self.reason = Some(reason.into());
		self
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = Some(id.into());
		self
	}

	/// The button, doing `action` when it is pressed at rest.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	/// The button with nothing to do: a print of one of its states.
	pub fn print(self) -> Element {
		self.build(None)
	}

	fn build(self, action: Option<Action>) -> Element {
		let Self {
			label: text,
			detail,
			spot,
			surface,
			state,
			reason,
			test_id,
		} = self;
		let width = measure();
		let inner = (width - 2.0 * INSET).max(80.0);
		let seed = seed_for(&text);
		let steady = steady();
		let disabled = state.is_disabled();
		let busy = state == State::Busy;

		let accessible = match &detail {
			Some(detail) => format!("{text}, {detail}"),
			None => text.clone(),
		};
		let words = if disabled { ASH } else { KEY };
		let (size, stacked) = match &detail {
			Some(detail) => {
				let detail_w = detail.chars().count() as f32 * 9.0 + 28.0;
				let side_room = (inner - detail_w - 12.0).max(0.0);
				match display_fits_line(&text, side_room, Step::S6) {
					Some(size) => (size, false),
					None => (fit_display_line(&text, inner, Step::S6), true),
				}
			}
			None => (fit_display_line(&text, inner, Step::S6), false),
		};
		let height = if stacked { 80.0 } else { space::PRIMARY as f32 };
		let layout = if stacked {
			format!("flex-col items-start justify-center gap-1 px-[{INSET}px] pt-2 pb-4")
		} else {
			format!("flex-row items-center justify-between gap-3 px-[{INSET}px] pt-1 pb-4")
		};
		let mut face = Pressable(accessible)
			.class(format!(
				"relative w-full min-h-[{height}px] {layout} {} {}",
				snap(),
				primary_hand(state, steady)
			))
			.child(primary_plate(width, height, seed, disabled, busy).over())
			.child(display_words(text, size, words).class("shrink"));
		if let Some(detail) = detail {
			let detail_row = if stacked {
				"w-full flex-row items-center justify-between gap-2"
			} else {
				"flex-row items-center gap-2 shrink-0"
			};
			face = face.child(
				View()
					.class(detail_row)
					.child(label(&detail, Step::S2.size(), words))
					.child(arrow(words, seed.wrapping_add(3))),
			);
		}
		if let Some(id) = test_id {
			face = face.test_id(id);
		}
		face = match (action, state) {
			(Some(action), State::Rest) => face.on_press(action),
			(_, State::Busy) => face.aria_busy(true).enabled(false),
			(_, State::Disabled) => face.enabled(false),
			_ => face,
		};
		if state == State::Focused {
			face = face.child(crop_marks_on(surface));
		}

		let mut button = View().class("relative w-full");
		if !disabled {
			button = button.child(spot_plate(spot, steady));
		}
		button = button.child(face);
		match reason {
			Some(reason) if disabled => {
				let caption = match surface {
					Surface::Vigil => aside(reason),
					Surface::Paper => body(reason, Step::S3.size(), RAISED),
				};
				View().class("w-full gap-2").child(button).child(caption)
			}
			_ => button,
		}
	}
}

/// What the hand does to the primary's face: it slides into register with
/// the spot, or, under reduced motion, its lip darkens (§14). The lip is
/// inked in the face's text colour.
fn primary_hand(state: State, steady: bool) -> String {
	let register = space::REGISTER;
	let key = KEY.hex();
	match (state, steady) {
		(State::Busy | State::Pressed, true) => format!("text-[{key}]"),
		(State::Busy, false) => {
			format!("text-[{key}] translate-x-[{register}px] translate-y-[{register}px]")
		}
		(State::Rest, true) => format!("text-[{LIP_AT_REST}] active:text-[{key}]"),
		(State::Pressed, false) => {
			format!("text-[{LIP_AT_REST}] translate-x-[{register}px] translate-y-[{register}px]")
		}
		(State::Rest, false) => {
			format!(
				"text-[{LIP_AT_REST}] active:translate-x-[{register}px] active:translate-y-[{register}px]"
			)
		}
		(State::Focused | State::Disabled, _) => format!("text-[{LIP_AT_REST}]"),
	}
}

/// The primary's key plate: the rough frame and the hatched lip, or, when
/// it is disabled, a key hatch over scrim in place of the spot (so ash
/// words hold 5.41:1 at every size; §15.1).
fn primary_plate(width: f32, height: f32, seed: u32, disabled: bool, busy: bool) -> Plate {
	let frame = Recipe::twice(Mark::frame(width, height, 4.0), seed);
	if disabled {
		return Plate::new(width, height)
			.flood(0.0, 0.0, width, height, SCRIM)
			.stroke(
				&Recipe::once(
					Mark::hatch_box(0.0, 0.0, width, height, 4.0, 60),
					seed.wrapping_add(2),
				),
				KEY.color_alpha(0.55),
				1.2,
			)
			.stroke(&frame, KEY, stroke::PRIMARY);
	}
	let lip = Recipe::once(
		Mark::hatch_box(0.0, height - LIP, width, LIP, 4.0, 60),
		seed.wrapping_add(1),
	);
	let mut plate = Plate::new(width, height);
	if busy {
		plate = plate.stroke(
			&Recipe::once(
				Mark::hatch_box(2.0, 2.0, width - 4.0, height - LIP - 2.0, 5.0, 60),
				seed.wrapping_add(5),
			),
			KEY.color_alpha(0.18),
			1.0,
		);
	}
	plate
		.stroke(&lip, Ink::Current, 1.1)
		.stroke(&frame, KEY, stroke::PRIMARY)
}

/// The spot plate under the primary: its own layer, so misregistration is
/// a translate of it and nothing is redrawn (§8). Out of register by 3
/// points, or in register under reduced motion.
fn spot_plate(spot: Rgb, steady: bool) -> Element {
	let register = space::REGISTER;
	let offset = if steady {
		String::new()
	} else {
		format!("translate-x-[{register}px] translate-y-[{register}px]")
	};
	View()
		.class(format!("absolute inset-0 bg-[{}] {offset}", spot.hex()))
		.enabled(false)
		.aria_hidden(true)
}

/// A secondary action: a rough outline on its surface, the label in Text,
/// and a figure or a drawn arrow at its right edge. As a destructive action
/// it carries a wound strike under its words, which say the loss.
///
/// - **Pressed:** a 22% hatch at 60° inside, preserving text legibility.
/// - **Focused:** crop marks in the surface's focus ink.
/// - **Busy:** the hatch prints and it takes no second press.
/// - **Disabled:** a dashed muted outline and muted label.
pub struct Secondary {
	label: String,
	detail: Option<String>,
	surface: Surface,
	state: State,
	destructive: bool,
	test_id: Option<String>,
}

impl Secondary {
	pub fn new(label: impl Into<String>) -> Self {
		Self {
			label: label.into(),
			detail: None,
			surface: Surface::Vigil,
			state: State::Rest,
			destructive: false,
			test_id: None,
		}
	}

	/// A figure at the right edge: a price, a count.
	#[must_use]
	pub fn detail(mut self, detail: impl Into<String>) -> Self {
		self.detail = Some(detail.into());
		self
	}

	/// Sets the ground this button sits on.
	#[must_use]
	pub const fn surface(mut self, surface: Surface) -> Self {
		self.surface = surface;
		self
	}

	/// Prints this button on a [`super::PaperSheet`] or [`super::Slip`].
	#[must_use]
	pub const fn on_paper(self) -> Self {
		self.surface(Surface::Paper)
	}

	/// Prints the button in `state`.
	#[must_use]
	pub const fn state(mut self, state: State) -> Self {
		self.state = state;
		self
	}

	/// A destructive action (release, sell, leave): a wound strike under the
	/// words. Its words must say the loss, and a sheet confirms it.
	#[must_use]
	pub const fn destructive(mut self) -> Self {
		self.destructive = true;
		self
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = Some(id.into());
		self
	}

	/// The button, doing `action` when it is pressed at rest.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	/// A print of one of its states, with nothing to do.
	pub fn print(self) -> Element {
		self.build(None)
	}

	fn build(self, action: Option<Action>) -> Element {
		let Self {
			label: text,
			detail,
			surface,
			state,
			destructive,
			test_id,
		} = self;
		let width = measure();
		let height = space::SECONDARY as f32;
		let seed = seed_for(&text);
		let disabled = state.is_disabled();
		let (words, outline, muted_ink, pressed_hatch) = match surface {
			Surface::Vigil => {
				(
					if disabled { ASH } else { PAPER },
					PAPER,
					ASH,
					PRESSED_HATCH_VIGIL,
				)
			}
			Surface::Paper => {
				(
					if disabled { RAISED } else { KEY },
					KEY,
					RAISED,
					PRESSED_HATCH_PAPER,
				)
			}
		};
		let accessible = match &detail {
			Some(detail) => format!("{text}, {detail}"),
			None => text.clone(),
		};

		let hatch_ink = match state {
			State::Pressed | State::Busy => format!("text-[{pressed_hatch}]"),
			State::Rest => format!("text-[#00000000] active:text-[{pressed_hatch}]"),
			State::Focused | State::Disabled => "text-[#00000000]".to_owned(),
		};
		let plate = secondary_plate(width, height, seed, outline, muted_ink, disabled);
		let mut words_box =
			View()
				.class("relative shrink min-w-0")
				.child(body(text, Step::S4.size(), words));
		if destructive {
			words_box = words_box.child(wound_underline(seed.wrapping_add(4)));
		}
		// A detail may take a second line. Keep an arrow beside even a
		// multi-line label when the reader enlarges the text.
		let wrap = if detail.is_some() { "flex-wrap" } else { "" };
		let mut button = Pressable(accessible)
			.class(format!(
				"relative w-full min-h-[{height}px] flex-row {wrap} items-center justify-between gap-x-4 gap-y-1 px-4 py-2 {hatch_ink}"
			))
			.child(plate)
			.child(words_box);
		if let Some(detail) = detail {
			button = button.child(View().class("min-w-0 max-w-full").child(figure(
				detail,
				Step::S3.size(),
				words,
			)));
		} else if !disabled {
			button = button.child(
				View()
					.class("shrink-0")
					.child(arrow(words, seed.wrapping_add(3))),
			);
		}
		if let Some(id) = test_id {
			button = button.test_id(id);
		}
		if state == State::Focused {
			button = button.child(crop_marks_on(surface));
		}
		match (action, state) {
			(Some(action), State::Rest) => button.on_press(action),
			(_, State::Busy) => button.aria_busy(true).enabled(false),
			(_, State::Disabled) => button.enabled(false),
			_ => button,
		}
	}
}

fn secondary_plate(
	width: f32,
	height: f32,
	seed: u32,
	outline: Rgb,
	muted_ink: Rgb,
	disabled: bool,
) -> Element {
	let frame = Recipe::twice(Mark::frame(width, height, 2.5), seed);
	let hatch = Recipe::once(
		Mark::hatch_box(2.0, 2.0, width - 4.0, height - 4.0, 4.0, 60),
		seed.wrapping_add(1),
	);
	let plate = Plate::new(width, height).stroke(&hatch, Ink::Current, 1.1);
	let plate = if disabled {
		plate.dashed(&frame, muted_ink, stroke::SLIP, 5.0, 5.0)
	} else {
		plate.stroke(&frame, outline, stroke::SLIP)
	};
	plate.over()
}

fn wound_underline(seed: u32) -> Element {
	View()
		.class("absolute left-0 right-0 bottom-[-4px] h-[6px]")
		.aria_hidden(true)
		.child(
			Plate::new(100.0, 6.0)
				.stroke(
					&Recipe::once(Mark::line(1.0, 3.0, 99.0, 3.6), seed),
					WOUND,
					stroke::EMPHASIS,
				)
				.over(),
		)
}

/// A quiet action: words in Text with a one-pass rule under them, for the
/// lesser of two choices and for links. A press thickens the rule to 2.2
/// points, and the target always keeps at least 44×44 points (§15.3).
pub struct Quiet {
	label: String,
	detail: Option<String>,
	surface: Surface,
	state: State,
	centered: bool,
	test_id: Option<String>,
}

impl Quiet {
	pub fn new(label: impl Into<String>) -> Self {
		Self {
			label: label.into(),
			detail: None,
			surface: Surface::Vigil,
			state: State::Rest,
			centered: false,
			test_id: None,
		}
	}

	/// A secondary aside printed alongside the underlined words inside one
	/// full-row press target (for example, "Walk as a shade — A practice hunt").
	#[must_use]
	pub fn detail(mut self, detail: impl Into<String>) -> Self {
		self.detail = Some(detail.into());
		self
	}

	/// Sets the ground this action sits on.
	#[must_use]
	pub const fn surface(mut self, surface: Surface) -> Self {
		self.surface = surface;
		self
	}

	/// Prints this action on a [`super::PaperSheet`] or [`super::Slip`].
	#[must_use]
	pub const fn on_paper(self) -> Self {
		self.surface(Surface::Paper)
	}

	/// Prints the action in `state`.
	#[must_use]
	pub const fn state(mut self, state: State) -> Self {
		self.state = state;
		self
	}

	/// Centres the action inside its column instead of aligning it to the
	/// start edge (for sheet dismissals under a full-width action).
	#[must_use]
	pub const fn centered(mut self) -> Self {
		self.centered = true;
		self
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = Some(id.into());
		self
	}

	/// The action, doing `action` when it is pressed at rest.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	/// A print of one of its states, with nothing to do.
	pub fn print(self) -> Element {
		self.build(None)
	}

	fn build(self, action: Option<Action>) -> Element {
		let Self {
			label: text,
			detail,
			surface,
			state,
			centered,
			test_id,
		} = self;
		let seed = seed_for(&text);
		let disabled = state.is_disabled();
		let (active_ink, muted_ink) = match surface {
			Surface::Vigil => (PAPER, ASH),
			Surface::Paper => (KEY, RAISED),
		};
		let words = if disabled { muted_ink } else { active_ink };
		let thick = match state {
			State::Pressed | State::Busy => format!("text-[{}]", active_ink.hex()),
			State::Rest => format!("text-[#00000000] active:text-[{}]", active_ink.hex()),
			State::Focused | State::Disabled => "text-[#00000000]".to_owned(),
		};
		let align = if detail.is_some() {
			"w-full flex-row flex-wrap items-center gap-x-3 gap-y-1 py-2"
		} else if centered {
			"justify-center self-center"
		} else {
			"justify-center self-start"
		};
		let press_ground = if detail.is_some() && state == State::Rest {
			match surface {
				Surface::Vigil => format!("active:bg-[{}]", SCRIM.hex()),
				Surface::Paper => format!("active:bg-[{}]", KEY.hex_alpha(0.14)),
			}
		} else {
			String::new()
		};
		let rule = Recipe::once(Mark::line(0.5, 3.0, 99.5, 3.4), seed);
		let mut underline = Plate::new(100.0, 6.0).stroke(&rule, Ink::Current, stroke::EMPHASIS);
		if !disabled {
			underline = underline.stroke(&rule, active_ink, stroke::LINK);
		}
		let accessible = match &detail {
			Some(aside) => format!("{text} — {aside}"),
			None => text.clone(),
		};
		let mut quiet = Pressable(accessible)
			.class(format!(
				"relative min-w-[{target}px] min-h-[{target}px] {align} px-1 {thick} {press_ground}",
				target = space::TARGET
			))
			.child(
				View()
					.class("relative")
					.aria_hidden(detail.is_some())
					.child(body(text, Step::S3.size(), words))
					.child(
						View()
							.class("absolute left-0 right-0 bottom-[-4px] h-[6px]")
							.aria_hidden(true)
							.child(underline.over()),
					),
			);
		if let Some(aside) = detail {
			quiet = quiet.child(body(aside, Step::S3.size(), muted_ink).aria_hidden(true));
		}
		if let Some(id) = test_id {
			quiet = quiet.test_id(id);
		}
		if state == State::Focused {
			quiet = quiet.child(crop_marks_on(surface));
		}
		match (action, state) {
			(Some(action), State::Rest) => quiet.on_press(action),
			(_, State::Busy) => quiet.aria_busy(true).enabled(false),
			(_, State::Disabled) => quiet.enabled(false),
			_ => quiet,
		}
	}
}

/// The way back at the top of a secondary screen: a hand-drawn left arrow
/// and optional uppercase Figures label, keeping at least 44×44 points
/// (§15.3) and defaulting to `test_id("ledger-back")`.
pub struct BackButton {
	label: Option<String>,
	accessibility_label: Option<String>,
	surface: Surface,
	test_id: String,
}

impl Default for BackButton {
	fn default() -> Self {
		Self::new()
	}
}

impl BackButton {
	pub fn new() -> Self {
		Self {
			label: None,
			accessibility_label: None,
			surface: Surface::Vigil,
			test_id: "ledger-back".to_owned(),
		}
	}

	/// Shows a short label beside the arrow ("Back", "Sanctum", "Leave").
	#[must_use]
	pub fn label(mut self, text: impl Into<String>) -> Self {
		self.label = Some(text.into());
		self
	}

	/// Overrides the screen-reader name while keeping the arrow compact
	/// (for dense combat HUD slips where `"Retreat"` must be announced without
	/// crowding the husk title).
	#[must_use]
	pub fn accessibility_label(mut self, text: impl Into<String>) -> Self {
		self.accessibility_label = Some(text.into());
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

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = id.into();
		self
	}

	/// The button, navigating back safely (falling back to home on deep links).
	pub fn back_or_home(self) -> Element {
		self.on_press(crate::screens::back_or_home)
	}

	/// The button, doing `action` when pressed.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		let words = crate::app::messages();
		let ink = match self.surface {
			Surface::Vigil => PAPER,
			Surface::Paper => KEY,
		};
		let accessible = self
			.accessibility_label
			.or_else(|| self.label.clone())
			.unwrap_or_else(|| words.common_back().to_owned());
		let seed = seed_for(&accessible);
		let press_shift = if steady() {
			String::new()
		} else {
			"active:-translate-x-[2px]".to_owned()
		};
		let layout = if self.label.is_some() {
			"flex-row items-center gap-2 self-start px-1"
		} else {
			"flex-row items-center justify-center self-start px-1"
		};
		let mut button = Pressable(accessible)
			.class(format!(
				"relative min-w-[{target}px] min-h-[{target}px] {layout} {} {press_shift}",
				snap(),
				target = space::TARGET
			))
			.test_id(self.test_id)
			.on_press(with_tap(action))
			.child(back_arrow(ink, seed));
		if let Some(text) = self.label {
			button = button.child(label(&text, Step::S2.size(), ink));
		}
		button
	}
}

/// A flat Second Ink option chip (zero corner radius, ≥ 44×44 points):
/// chosen options flood with the spot under a two-pass key frame and key
/// text (≥ 4.78:1 across all six lights), while unchosen options carry a
/// quiet rough outline. Uses `aria_pressed` for toggle-button semantics.
pub struct Chip {
	label: String,
	selected: bool,
	spot: Rgb,
	surface: Surface,
	state: State,
	toggle: bool,
	accessibility_label: Option<String>,
	test_id: Option<String>,
}

impl Chip {
	pub fn new(label: impl Into<String>, selected: bool, spot: Rgb) -> Self {
		Self {
			label: label.into(),
			selected,
			spot,
			surface: Surface::Vigil,
			state: State::Rest,
			toggle: true,
			accessibility_label: None,
			test_id: None,
		}
	}

	/// Presents the chip as a compact one-shot action button instead of a
	/// stateful toggle, omitting `aria-pressed` so screen readers announce it
	/// as a plain button rather than a pressed/unpressed toggle.
	#[must_use]
	pub const fn action(mut self) -> Self {
		self.toggle = false;
		self
	}

	/// Sets an explicit accessible name when the visual label is brief
	/// (for example `"Buy Shrouded Scythe, 120 anima"` for a `"120 anima"` chip).
	#[must_use]
	pub fn accessibility_label(mut self, name: impl Into<String>) -> Self {
		self.accessibility_label = Some(name.into());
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

	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	pub fn print(self) -> Element {
		self.build(None)
	}

	fn build(self, action: Option<Action>) -> Element {
		let Self {
			label: text,
			selected,
			spot,
			surface,
			state,
			toggle,
			accessibility_label,
			test_id,
		} = self;
		let seed = seed_for(&text);
		let disabled = state.is_disabled();
		let width = ((text.chars().count() as f32 * 8.5) + 28.0).clamp(52.0, 220.0);
		let height = space::TARGET as f32;
		let pressed_hatch = if selected && !disabled {
			PRESSED_HATCH_PAPER
		} else {
			match surface {
				Surface::Vigil => PRESSED_HATCH_VIGIL,
				Surface::Paper => PRESSED_HATCH_PAPER,
			}
		};
		let hatch_ink = match state {
			State::Pressed | State::Busy => format!("text-[{pressed_hatch}]"),
			State::Rest => format!("text-[#00000000] active:text-[{pressed_hatch}]"),
			State::Focused | State::Disabled => "text-[#00000000]".to_owned(),
		};
		let hatch = Recipe::once(
			Mark::hatch_box(2.0, 2.0, width - 4.0, height - 4.0, 4.0, 60),
			seed.wrapping_add(1),
		);
		let (words, plate, bg_class) = if selected && !disabled {
			let plate = Plate::new(width, height)
				.stroke(&hatch, Ink::Current, 1.1)
				.stroke(
					&Recipe::twice(Mark::frame(width, height, 2.0), seed),
					KEY,
					stroke::SLIP,
				);
			(KEY, plate, format!("bg-[{}]", spot.hex()))
		} else {
			let (text_ink, frame_ink) = match surface {
				Surface::Vigil => {
					if disabled {
						(ASH, ASH)
					} else {
						// ASH on Vigil holds 4.83:1 (WCAG 1.4.11 >= 3.0:1).
						(PAPER, ASH)
					}
				}
				Surface::Paper => {
					if disabled {
						(RAISED, RAISED)
					} else {
						(KEY, RAISED)
					}
				}
			};
			let frame = Recipe::once(Mark::frame(width, height, 1.5), seed);
			let base = Plate::new(width, height).stroke(&hatch, Ink::Current, 1.1);
			let plate = if disabled {
				base.dashed(&frame, frame_ink, stroke::CARD, 4.0, 4.0)
			} else {
				base.stroke(&frame, frame_ink, stroke::CARD)
			};
			(text_ink, plate, String::new())
		};
		let accessible = accessibility_label.unwrap_or_else(|| text.clone());
		let mut chip = Pressable(accessible)
			.class(format!(
				"relative min-w-[{target}px] min-h-[{target}px] items-center justify-center px-3 py-2 {bg_class} {hatch_ink}",
				target = space::TARGET
			))
			.child(plate.over())
			.child(label(&text, Step::S2.size(), words));
		if toggle {
			chip = chip.aria_pressed(selected);
		}
		if let Some(id) = test_id {
			chip = chip.test_id(id);
		}
		if state == State::Focused {
			chip = chip.child(crop_marks_on(surface));
		}
		match (action, state) {
			(Some(action), State::Rest) => chip.on_press(action),
			(_, State::Busy) => chip.aria_busy(true).enabled(false),
			(_, State::Disabled) => chip.enabled(false),
			_ => chip,
		}
	}
}
