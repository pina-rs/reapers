//! The surfaces (§8): dividers, ledger rows, paper slips, deckled paper
//! sheets (with native modal presentation), section headings, stat rows,
//! step rows, stage floors, and calm loading/error pages.

use leptoskit::native::Role;
use leptoskit::prelude::*;

use super::Action;
use super::Primary;
use super::State;
use super::Surface;
use super::crop_marks_on;
use super::marks::arrow;
use super::marks::class_mark;
use super::marks::disclosure_mark;
use super::measure;
use super::rise;
use super::steady;
use super::with_tap;
use crate::platform;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::class;
use crate::theme::motion;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::ink::Ink;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::text::body;
use crate::ui::text::figure;
use crate::ui::text::fitted_title;
use crate::ui::text::label;
use crate::ui::text::section_label;
use crate::ui::text::status_body;

/// The pressed hatch inside a slip: key at 22% so key words keep > 9:1
/// contrast even while pressed.
const SLIP_PRESSED_HATCH: &str = "#16121a38";

/// A rule between rows on `surface`: raised, 1.4 points, one pass, with a
/// slight bow (§8). Raised holds 7.97:1 on paper as a mark (§15.1) and sits
/// quietly between rows on vigil.
pub fn divider_on(_surface: Surface, seed: u32) -> Element {
	let width = measure();
	View()
		.class("relative w-full h-[4px]")
		.aria_hidden(true)
		.child(
			Plate::new(width, 4.0)
				.stroke(
					&Recipe::once(Mark::line(0.0, 2.0, width, 2.4), seed),
					RAISED,
					stroke::DIVIDER,
				)
				.over(),
		)
}

/// A rule between rows on the vigil page.
pub fn divider(seed: u32) -> Element {
	divider_on(Surface::Vigil, seed)
}

/// The floor a 3D reaper stands on: a rough key stroke across the stage
/// and, at its feet, a cast shadow hatched in key (replacing gradient
/// scrims across Sanctum, Oath, Armory, and Studio).
pub fn stage_floor(seed: u32) -> Element {
	const HEIGHT: f32 = 22.0;
	const LINE: f32 = 16.0;
	let (width, _) = platform::viewport();
	let span = (width as f32).min((space::COLUMN + 2 * space::MARGIN) as f32);
	let (left, right) = (span * 0.29, span * 0.8);
	let (centre, half) = (left.midpoint(right), (right - left) / 2.0);
	let shadow: Vec<(f32, f32)> = (0..=16)
		.map(|step| {
			let angle = std::f32::consts::PI * step as f32 / 16.0;
			(centre - half * angle.cos(), LINE - 9.0 * angle.sin())
		})
		.collect();
	let plate = Plate::new(span, HEIGHT)
		.stroke(
			&Recipe::once(Mark::hatch(&shadow, 2.4, 60), seed.wrapping_add(1)),
			KEY,
			1.0,
		)
		.stroke(
			&Recipe::once(Mark::line(28.0, LINE, span - 30.0, LINE + 0.4), seed),
			KEY,
			stroke::EMPHASIS,
		);
	View()
		.class("absolute left-0 right-0 bottom-0 items-center")
		.enabled(false)
		.aria_hidden(true)
		.child(
			View()
				.class(format!("relative w-[{span}px] h-[{HEIGHT}px]"))
				.child(plate.over()),
		)
}

/// A semantic section heading (`<h2>`) set in uppercase Figures with an
/// optional hand-drawn divider rule beneath it.
pub struct SectionHeading {
	title: String,
	detail: Option<String>,
	surface: Surface,
	ruled: bool,
}

impl SectionHeading {
	pub fn new(title: impl Into<String>) -> Self {
		Self {
			title: title.into(),
			detail: None,
			surface: Surface::Vigil,
			ruled: true,
		}
	}

	#[must_use]
	pub fn detail(mut self, detail: impl Into<String>) -> Self {
		self.detail = Some(detail.into());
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
	pub const fn unruled(mut self) -> Self {
		self.ruled = false;
		self
	}

	pub fn view(self) -> Element {
		let seed = seed_for(&self.title);
		let (title_ink, detail_ink) = match self.surface {
			Surface::Vigil => (PAPER, ASH),
			Surface::Paper => (KEY, RAISED),
		};
		let mut header = View()
			.class("w-full flex-row flex-wrap items-end justify-between gap-x-3 gap-y-1")
			.child(section_label(&self.title, Step::S3.size(), title_ink));
		if let Some(detail) = self.detail {
			header = header.child(figure(detail, Step::S2.size(), detail_ink));
		}
		let mut block = View().class("w-full gap-2").child(header);
		if self.ruled {
			block = block.child(divider_on(self.surface, seed));
		}
		block
	}
}

/// A key-value ledger stat row: label left in muted Figures, value right
/// in full-contrast Figures, ruled cleanly underneath. Never sets small
/// values in spot light (§15.1).
pub struct StatRow {
	name: String,
	value: String,
	surface: Surface,
	ruled: bool,
	break_anywhere: bool,
}

impl StatRow {
	pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
		Self {
			name: name.into(),
			value: value.into(),
			surface: Surface::Vigil,
			ruled: true,
			break_anywhere: false,
		}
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
	pub const fn unruled(mut self) -> Self {
		self.ruled = false;
		self
	}

	/// Allows wrapping long unbroken hashes or Solana addresses cleanly.
	#[must_use]
	pub const fn address(mut self) -> Self {
		self.break_anywhere = true;
		self
	}

	pub fn view(self) -> Element {
		let seed = seed_for(&self.name);
		let (name_ink, value_ink) = match self.surface {
			Surface::Vigil => (ASH, PAPER),
			Surface::Paper => (RAISED, KEY),
		};
		// Give an address the whole measure, keeping every wrapped line
		// flush with its label on both the ledger and a transaction sheet.
		let layout = if self.break_anywhere {
			"w-full gap-1"
		} else {
			"w-full flex-row flex-wrap items-end justify-between gap-x-4 gap-y-1"
		};
		let mut row = View().class("w-full gap-2 py-2").child(
			View()
				.class(layout)
				.child(label(&self.name, Step::S2.size(), name_ink))
				.child(figure(self.value, Step::S3.size(), value_ink).class("min-w-0")),
		);
		if self.ruled {
			row = row.child(divider_on(self.surface, seed));
		}
		row
	}
}

/// One numbered instruction step: Roman numeral or index in the margin and
/// prose beside it, sized for dynamic text scaling.
pub struct StepRow {
	numeral: String,
	words: String,
	surface: Surface,
}

impl StepRow {
	pub fn new(numeral: impl Into<String>, words: impl Into<String>) -> Self {
		Self {
			numeral: numeral.into(),
			words: words.into(),
			surface: Surface::Vigil,
		}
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

	pub fn view(self) -> Element {
		let (num_ink, body_ink) = match self.surface {
			Surface::Vigil => (ASH, PAPER),
			Surface::Paper => (RAISED, KEY),
		};
		View()
			.class("w-full flex-row items-start gap-3 py-1")
			.child(View().class("min-w-[36px] shrink-0").child(figure(
				self.numeral,
				Step::S2.size(),
				num_ink,
			)))
			.child(View().class("flex-1 min-w-0").child(body(
				self.words,
				Step::S3.size(),
				body_ink,
			)))
	}
}

/// One row of a ledger: an optional leading mark/portrait, a name in Text,
/// an optional line of status words under it, a figure at the right, and a
/// drawn arrow or disclosure chevron. Rows are ruled apart by a [`divider`]
/// at their foot.
///
/// - **Pressed:** prints on scrim on vigil (where ash status holds 5.41:1
///   and paper title holds 11.51:1; §15.1) or 14% key wash on paper.
/// - **Focused:** crop marks in the surface's focus ink.
/// - **Busy:** printed pressed, taking no second press.
/// - **Disabled:** muted ink, without the arrow.
pub struct Row {
	name: String,
	status: Option<String>,
	figure: Option<String>,
	leading: Option<Element>,
	disclosure: Option<bool>,
	surface: Surface,
	state: State,
	test_id: Option<String>,
}

impl Row {
	pub fn new(name: impl Into<String>) -> Self {
		Self {
			name: name.into(),
			status: None,
			figure: None,
			leading: None,
			disclosure: None,
			surface: Surface::Vigil,
			state: State::Rest,
			test_id: None,
		}
	}

	/// Status words under the name: "Held", "Loose".
	#[must_use]
	pub fn status(mut self, status: impl Into<String>) -> Self {
		self.status = Some(status.into());
		self
	}

	/// A figure at the right edge.
	#[must_use]
	pub fn figure(mut self, figure: impl Into<String>) -> Self {
		self.figure = Some(figure.into());
		self
	}

	/// A small mark or portrait printed before the name.
	#[must_use]
	pub fn leading(mut self, element: Element) -> Self {
		self.leading = Some(element);
		self
	}

	/// Marks this row as a collapsible disclosure header (`aria_expanded`),
	/// replacing the right arrow with a hand-drawn disclosure mark.
	#[must_use]
	pub const fn disclosure(mut self, open: bool) -> Self {
		self.disclosure = Some(open);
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

	/// Prints the row in `state`.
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

	/// The row, opening what it names when it is pressed at rest.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	/// A print of one of its states, with nothing to do.
	pub fn print(self) -> Element {
		self.build(None)
	}

	fn build(self, action: Option<Action>) -> Element {
		let Self {
			name,
			status,
			figure: figure_text,
			leading,
			disclosure,
			surface,
			state,
			test_id,
		} = self;
		let seed = seed_for(&name);
		let disabled = state.is_disabled();
		let (title_ink, status_ink, press_bg) = match surface {
			Surface::Vigil => (if disabled { ASH } else { PAPER }, ASH, SCRIM.hex()),
			Surface::Paper => {
				(
					if disabled { RAISED } else { KEY },
					RAISED,
					KEY.hex_alpha(0.14),
				)
			}
		};
		let accessible = [
			Some(name.as_str()),
			status.as_deref(),
			figure_text.as_deref(),
		]
		.into_iter()
		.flatten()
		.collect::<Vec<_>>()
		.join(", ");
		let ground = match state {
			State::Pressed | State::Busy => format!("bg-[{press_bg}]"),
			State::Rest => format!("active:bg-[{press_bg}]"),
			State::Focused | State::Disabled => String::new(),
		};
		let mut names =
			View()
				.class("flex-1 min-w-0 gap-1")
				.child(body(name, Step::S4.size(), title_ink));
		if let Some(status) = status {
			names = names.child(label(&status, Step::S2.size(), status_ink));
		}
		let mut row = Pressable(accessible).class(format!(
			"relative w-full min-h-[56px] flex-row items-center gap-3 px-1 py-3 {ground}"
		));
		if let Some(leading) = leading {
			row = row.child(View().class("shrink-0").child(leading));
		}
		row = row.child(names);
		if let Some(figure_text) = figure_text {
			row = row.child(View().class("shrink-0").child(figure(
				figure_text,
				Step::S3.size(),
				title_ink,
			)));
		}
		if let Some(open) = disclosure {
			row = row
				.aria_expanded(open)
				.child(View().class("shrink-0").child(disclosure_mark(
					open,
					title_ink,
					seed.wrapping_add(3),
				)));
		} else if !disabled {
			row = row.child(
				View()
					.class("shrink-0")
					.child(arrow(title_ink, seed.wrapping_add(3))),
			);
		}
		row = row.child(
			View()
				.class("absolute left-0 right-0 bottom-[-2px]")
				.child(divider_on(surface, seed)),
		);
		if let Some(id) = test_id {
			row = row.test_id(id);
		}
		if state == State::Focused {
			row = row.child(crop_marks_on(surface));
		}
		match (action, state) {
			(Some(action), State::Rest) => row.on_press(action),
			(_, State::Busy) => row.aria_busy(true).enabled(false),
			(_, State::Disabled) => row.enabled(false),
			_ => row,
		}
	}
}

/// Where a slip is in its life (§8, §13).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SlipState {
	/// Pinned, and rising into place the first time it is shown: 8 points
	/// in 333 ms, or in place under reduced motion.
	#[default]
	Rest,
	/// Printed where it rises from, 8 points low, for the kit page.
	Entering,
	/// Printed at the last of its three shrinks as it goes, for the kit
	/// page.
	Leaving,
	/// Held down, when the slip is a control: a 22% key hatch inside.
	Pressed,
}

/// A slip: opaque paper with a rough key outline, turned by its seed, and
/// key words on it (§8). Every hunt word is set on one. An error slip has
/// its left edge torn in wound and announces itself as `Role::Alert` when
/// non-interactive.
pub struct Slip {
	words: String,
	state: SlipState,
	torn: bool,
	full_width: bool,
	test_id: Option<String>,
}

impl Slip {
	pub fn new(words: impl Into<String>) -> Self {
		Self {
			words: words.into(),
			state: SlipState::Rest,
			torn: false,
			full_width: false,
			test_id: None,
		}
	}

	/// Prints the slip in `state`.
	#[must_use]
	pub const fn state(mut self, state: SlipState) -> Self {
		self.state = state;
		self
	}

	/// An error notice: the slip's left edge torn in wound. Its words say
	/// what went wrong.
	#[must_use]
	pub const fn torn(mut self) -> Self {
		self.torn = true;
		self
	}

	/// Spans the full column measure, square-aligned (for inline notices on
	/// forms and ledgers).
	#[must_use]
	pub const fn full_width(mut self) -> Self {
		self.full_width = true;
		self
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = Some(id.into());
		self
	}

	/// The slip as words on paper.
	pub fn view(self) -> Element {
		self.build(None)
	}

	/// The slip as a control, doing `action` when it is pressed.
	pub fn on_press(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		self.build(Some(with_tap(action)))
	}

	fn build(self, action: Option<Action>) -> Element {
		const HEIGHT: f32 = 48.0;
		let Self {
			words,
			state,
			torn,
			full_width,
			test_id,
		} = self;
		let width = if full_width { measure() } else { 300.0 };
		let seed = seed_for(&words);
		// Turned by its seed, within 2° either way (held straight when full-width).
		let turn = if full_width {
			String::new()
		} else {
			let tenths = seed % 41;
			if tenths >= 20 {
				format!("rotate-[{:.1}deg]", (tenths - 20) as f32 / 10.0)
			} else {
				format!("-rotate-[{:.1}deg]", (20 - tenths) as f32 / 10.0)
			}
		};
		let motion_class = match state {
			SlipState::Rest => rise(motion::RISE_PT),
			SlipState::Entering => format!("translate-y-[{}px]", motion::RISE_PT),
			SlipState::Leaving => "scale-[0.82]".to_owned(),
			SlipState::Pressed => String::new(),
		};
		let hatch_ink = match (state, action.is_some()) {
			(SlipState::Pressed, _) => format!("text-[{SLIP_PRESSED_HATCH}]"),
			(_, true) => format!("text-[#00000000] active:text-[{SLIP_PRESSED_HATCH}]"),
			_ => "text-[#00000000]".to_owned(),
		};
		let mut plate = Plate::new(width, HEIGHT)
			.stroke(
				&Recipe::once(
					Mark::hatch_box(3.0, 3.0, width - 6.0, HEIGHT - 6.0, 4.0, 60),
					seed.wrapping_add(1),
				),
				Ink::Current,
				1.0,
			)
			.stroke(
				&Recipe::twice(Mark::frame(width, HEIGHT, 2.5), seed),
				KEY,
				stroke::SLIP,
			);
		if torn {
			let points: Vec<(f32, f32)> = (0..=12)
				.map(|step| {
					let y = step as f32 * HEIGHT / 12.0;
					let x = if step % 2 == 0 { 1.0 } else { 4.5 };
					(x, y)
				})
				.collect();
			plate = plate.stroke(
				&Recipe::once(Mark::path(&points, false), seed.wrapping_add(2)),
				WOUND,
				stroke::EMPHASIS,
			);
		}
		let inset = if torn { "pl-5" } else { "pl-4" };
		let align = if full_width {
			"w-full"
		} else {
			"self-center w-full max-w-[300px]"
		};
		let content = |element: Element| {
			element
				.class(format!(
					"relative {align} justify-center min-h-[{HEIGHT}px] bg-[{}] {inset} pr-4 py-2 {turn} {motion_class} {hatch_ink}",
					PAPER.hex()
				))
				.child(plate.over())
				.child(body(words.clone(), Step::S3.size(), KEY))
		};
		let mut slip = if let Some(action) = action {
			content(Pressable(words.clone())).on_press(action)
		} else {
			let view = content(View());
			if torn { view.role(Role::Alert) } else { view }
		};
		if let Some(id) = test_id {
			slip = slip.test_id(id);
		}
		slip
	}
}

/// A sheet risen from the foot of the page: full opaque paper, key words,
/// a deckled top edge spanning the viewport, a key handle 36 by 3 points,
/// a scrollable 520 pt reading column, no rounded corners, and nothing
/// dimmed behind it (§8).
///
/// Use [`PaperSheet::overlay`] for live modal sheets (native `<dialog>`
/// top-layer presentation with focus trapping, Escape dismissal, and
/// transparent backdrop), or [`PaperSheet::view`] for inline specimens on
/// `/kit`.
pub struct PaperSheet {
	seed: u32,
	title: Option<String>,
	children: Vec<Element>,
	test_id: Option<String>,
}

impl PaperSheet {
	pub fn new(seed: u32, children: Vec<Element>) -> Self {
		Self {
			seed,
			title: None,
			children,
			test_id: None,
		}
	}

	/// The accessible name of the dialog.
	#[must_use]
	pub fn title(mut self, title: impl Into<String>) -> Self {
		self.title = Some(title.into());
		self
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = Some(id.into());
		self
	}

	/// The sheet presented as a live modal over the page: top-layer native
	/// [`Modal`], focus-trapped, dismissed by Escape or a press above the
	/// sheet, with nothing dimmed behind it (§8).
	pub fn overlay(self, on_dismiss: impl Fn() + Send + Sync + 'static) -> Element {
		let label = self.title.clone();
		let mut modal = Modal(true)
			.class("justify-end")
			.on_dismiss(with_tap(on_dismiss))
			.child(self.build(true, true));
		if let Some(label) = label {
			modal = modal.aria_label(label);
		}
		modal
	}

	/// The sheet printed inline (for `/kit`), `risen` as it enters or open.
	pub fn view(self, risen: bool) -> Element {
		self.build(risen, false)
	}

	fn build(self, risen: bool, is_modal: bool) -> Element {
		const DECKLE: f32 = 7.0;
		let (vw, _) = platform::viewport();
		let width = (vw as f32).max(measure() + 40.0);
		// A torn top edge, cut by the seed: never the same twice, always the
		// same for one sheet.
		let mut state = self.seed | 1;
		let mut points = vec![(0.0, DECKLE + 1.0)];
		let mut x = 0.0;
		while x < width {
			state ^= state << 13;
			state ^= state >> 17;
			state ^= state << 5;
			let lift = (state % 100) as f32 / 100.0 * (DECKLE - 1.5);
			points.push((x, 1.0 + lift));
			x += 3.0 + (state % 7) as f32 * 0.6;
		}
		points.push((width, DECKLE));
		points.push((width, DECKLE + 1.0));
		let entering = if risen && !steady() {
			format!(
				"starting:translate-y-[120px] transition-transform duration-[{}ms] ease-out",
				motion::RISE_MS
			)
		} else {
			String::new()
		};
		let body_column = View()
			.class(format!(
				"w-full max-w-[{}px] self-center px-[{}px] pt-3 pb-safe-offset-8 gap-3",
				space::COLUMN_OUTER,
				space::MARGIN
			))
			.child(
				View()
					.class(format!(
						"self-center w-[36px] h-[3px] bg-[{}] mb-2",
						KEY.hex()
					))
					.aria_hidden(true),
			)
			.children(self.children);
		let body_surface = if is_modal {
			ScrollView()
				.class(format!("w-full max-h-[78vh] bg-[{}]", PAPER.hex()))
				.child(body_column)
		} else {
			View()
				.class(format!("w-full bg-[{}]", PAPER.hex()))
				.child(body_column)
		};
		let mut sheet = View()
			.class(format!("relative w-full items-stretch {entering}"))
			.child(
				View()
					.class(format!("relative w-full h-[{DECKLE}px] mb-[-1px]"))
					.aria_hidden(true)
					.child(Plate::new(width, DECKLE + 1.0).shape(&points, PAPER).over()),
			)
			.child(body_surface);
		if !is_modal {
			sheet = sheet.role(Role::Dialog);
			if let Some(title) = self.title {
				sheet = sheet.accessibility_label(title);
			}
		}
		if let Some(id) = self.test_id {
			sheet = sheet.test_id(id);
		}
		sheet
	}
}

/// A calm full-screen loading page on the vigil ground: a hand-drawn
/// registration mark in `spot` and a live status message, with no spinners
/// or gradients.
pub struct LoadingNotice {
	message: String,
	spot: Rgb,
}

impl LoadingNotice {
	pub fn new(message: impl Into<String>, spot: Rgb) -> Self {
		Self {
			message: message.into(),
			spot,
		}
	}

	pub fn view(self) -> Element {
		let seed = seed_for(&self.message);
		View()
			.class(format!(
				"flex-1 min-h-screen w-full items-center justify-center px-[{}px] gap-4 {}",
				space::MARGIN,
				class::VIGIL_BG
			))
			.child(View().aria_hidden(true).child(class_mark(self.spot, seed)))
			.child(status_body(self.message, Step::S3.size(), ASH))
	}
}

/// A full-screen error recovery page on the vigil ground: a torn wound
/// slip or paper heading, clear prose, and one primary recovery action
/// carrying `test_id("notice-action")` by default.
pub struct ErrorPage {
	title: String,
	body: String,
	action_label: String,
	spot: Rgb,
	test_id: String,
}

impl ErrorPage {
	pub fn new(
		title: impl Into<String>,
		body: impl Into<String>,
		action_label: impl Into<String>,
		spot: Rgb,
	) -> Self {
		Self {
			title: title.into(),
			body: body.into(),
			action_label: action_label.into(),
			spot,
			test_id: "notice-action".to_owned(),
		}
	}

	#[must_use]
	pub fn test_id(mut self, id: impl Into<String>) -> Self {
		self.test_id = id.into();
		self
	}

	pub fn on_action(self, action: impl Fn() + Send + Sync + 'static) -> Element {
		View()
			.class(format!(
				"flex-1 min-h-screen w-full justify-center px-[{}px] py-8 {}",
				space::MARGIN,
				class::VIGIL_BG
			))
			.child(
				View()
					.class(format!(
						"w-full max-w-[{}px] self-center gap-4",
						space::COLUMN
					))
					.child(fitted_title(&self.title, measure(), Step::S6, PAPER))
					.child(Slip::new(self.body).torn().full_width().view())
					.child(
						View().class("pt-2").child(
							Primary::new(self.action_label, self.spot)
								.test_id(self.test_id)
								.on_press(action),
						),
					),
			)
	}
}
