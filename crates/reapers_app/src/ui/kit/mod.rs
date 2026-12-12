//! The interface kit of Second Ink: every control and mark every screen
//! is made of (the art bible, §8), drawn in Skribble's hand
//! ([`super::ink`]) from the tokens in [`crate::theme`].
//!
//! - Every control names its [`State`]s, respects [`Surface`] polarity
//!   (dark vigil page vs opaque paper sheets), and keeps a hit area of at
//!   least 44 points (§15.3).
//! - It moves only as §13 allows: a press is a snap of 120 ms, a slip rises
//!   8 points in 333 ms, and nothing idles.
//! - Under reduced motion (§14) nothing slides: the primary sits in
//!   register and a press darkens its lip, and slips, stamps and sheets
//!   appear in place.
//!
//! A control follows the hand by itself: a press is its `active:` style, and
//! keyboard focus draws crop marks from the web shell (`assets/app.css`),
//! switching ink automatically on `.bg-[#ece3cf]` paper surfaces.
//! [`State::Pressed`] and [`State::Focused`] print those looks held, for the
//! kit page.

mod buttons;
mod fields;
mod marks;
mod surfaces;
mod tabs;

pub use buttons::BackButton;
pub use buttons::Chip;
pub use buttons::Primary;
pub use buttons::Quiet;
pub use buttons::Secondary;
pub use fields::Field;
pub use fields::FieldState;
pub use fields::Toggle;
pub use fields::ToggleKind;
use leptoskit::prelude::*;
pub use marks::TALLY_GATE;
pub use marks::arrow;
pub use marks::back_arrow;
pub use marks::class_mark;
pub use marks::disclosure_mark;
pub use marks::lamp;
pub use marks::meter;
pub use marks::meter_with;
pub use marks::pips;
pub use marks::pips_on;
pub use marks::rating_pips;
pub use marks::soul_dial;
pub use marks::stamp;
pub use marks::stamp_on;
pub use marks::status_dot;
pub use marks::tally;
pub use surfaces::ErrorPage;
pub use surfaces::LoadingNotice;
pub use surfaces::PaperSheet;
pub use surfaces::Row;
pub use surfaces::SectionHeading;
pub use surfaces::Slip;
pub use surfaces::SlipState;
pub use surfaces::StatRow;
pub use surfaces::StepRow;
pub use surfaces::divider;
pub use surfaces::divider_on;
pub use surfaces::stage_floor;
pub use tabs::SubTab;
pub use tabs::Tab;
pub use tabs::TabIcon;
pub use tabs::app_tabs;
pub use tabs::sub_tabs;
pub use tabs::tab_bar;

use crate::platform;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::motion;
use crate::theme::space;

/// Which ground a control or mark prints on: the dark vigil page (default)
/// or opaque paper inside a [`PaperSheet`] or [`Slip`]. Every ink switches
/// polarity so words and strokes hold WCAG AA contrast on both grounds
/// (never ash on paper, never paper on paper; §15.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Surface {
	/// The dark vigil page (`#342F33`): paper words, ash quiet text, raised rules.
	#[default]
	Vigil,
	/// Opaque cream paper (`#ECE3CF`): key words, raised quiet text and rules,
	/// wound error ink.
	Paper,
}

/// A control's state (§8). Every control prints each one it can be in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum State {
	/// At rest, and answering the hand: printed pressed while held, and
	/// with crop marks while focused from the keyboard.
	#[default]
	Rest,
	/// Held down, printed so.
	Pressed,
	/// Reached from the keyboard: crop marks at the four corners.
	Focused,
	/// Working on what it was asked: it takes no second press.
	Busy,
	/// Not available: drawn muted, saying why where it can.
	Disabled,
}

impl State {
	/// Every state, in the order the kit page prints them.
	pub const ALL: [Self; 5] = [
		Self::Rest,
		Self::Pressed,
		Self::Focused,
		Self::Busy,
		Self::Disabled,
	];

	/// Whether a press reaches the control's action. A held print on the
	/// kit page takes none, as a busy or disabled control takes none.
	pub const fn takes_presses(self) -> bool {
		matches!(self, Self::Rest)
	}

	/// Whether the control is not available.
	pub const fn is_disabled(self) -> bool {
		matches!(self, Self::Disabled)
	}
}

/// What a control does when it is pressed.
type Action = Box<dyn Fn() + Send + Sync + 'static>;

/// The press of `action`, with the tap under the thumb every control in the
/// game gives first.
fn with_tap(action: impl Fn() + Send + Sync + 'static) -> Action {
	Box::new(move || {
		platform::tap();
		action();
	})
}

/// Whether the reader has asked for less motion (§14): the device's
/// setting, read through the platform.
pub fn steady() -> bool {
	platform::reduced_motion()
}

/// The width the page's content is set to: the screen less its margins,
/// and never wider than the column (§9). Plates are drawn to it, so a rule
/// is drawn at the length it is shown.
pub fn measure() -> f32 {
	let (width, _) = platform::viewport();
	let margins = 2.0 * space::MARGIN as f32;
	(width as f32 - margins).clamp(240.0, space::COLUMN as f32)
}

/// The press of a control (§13): the snap spring, about 120 ms, as a
/// transition of its transform. Empty under reduced motion, where nothing
/// slides.
fn snap() -> String {
	if steady() {
		String::new()
	} else {
		format!(
			"transition-transform duration-[{}ms] ease-out",
			motion::SNAP.settles_ms
		)
	}
}

/// How a slip, a stamp or a sheet enters (§13): risen `rise` points over
/// the rise's 333 ms, or nothing under reduced motion, where it appears in
/// place (§14).
fn rise(rise: u32) -> String {
	if steady() {
		String::new()
	} else {
		format!(
			"starting:translate-y-[{rise}px] transition-transform duration-[{}ms] ease-out",
			motion::RISE_MS
		)
	}
}

/// Crop marks at the four corners of the box they are laid in: each mark
/// 2 points wide and 6 long, 5 outside the corner (§8), in paper on vigil
/// or key on paper. It is focus, printed held, for the kit page; a live
/// control draws the same marks from the web shell when the keyboard
/// reaches it.
pub fn crop_marks_on(surface: Surface) -> Element {
	const MARKS: [&str; 8] = [
		"left-[-11px] top-[-1px] w-[6px] h-[2px]",
		"left-[-1px] top-[-11px] w-[2px] h-[6px]",
		"right-[-11px] top-[-1px] w-[6px] h-[2px]",
		"right-[-1px] top-[-11px] w-[2px] h-[6px]",
		"left-[-11px] bottom-[-1px] w-[6px] h-[2px]",
		"left-[-1px] bottom-[-11px] w-[2px] h-[6px]",
		"right-[-11px] bottom-[-1px] w-[6px] h-[2px]",
		"right-[-1px] bottom-[-11px] w-[2px] h-[6px]",
	];
	let ink = match surface {
		Surface::Vigil => PAPER.hex(),
		Surface::Paper => KEY.hex(),
	};
	MARKS.into_iter().fold(
		View()
			.class("absolute inset-0")
			.enabled(false)
			.aria_hidden(true),
		|marks, place| marks.child(View().class(format!("absolute {place} bg-[{ink}]"))),
	)
}

/// Paper crop marks on the vigil page.
pub fn crop_marks() -> Element {
	crop_marks_on(Surface::Vigil)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_a_control_at_rest_takes_a_press() {
		let taking: Vec<State> = State::ALL
			.into_iter()
			.filter(|state| state.takes_presses())
			.collect();
		assert_eq!(taking, [State::Rest]);
	}

	#[test]
	fn nothing_slides_under_reduced_motion() {
		platform::set_reduced_motion(true);
		assert_eq!(snap(), "");
		assert_eq!(rise(8), "");
		platform::set_reduced_motion(false);
		assert!(snap().contains("duration-[120ms]"), "{}", snap());
		assert!(
			rise(8).contains("starting:translate-y-[8px]"),
			"{}",
			rise(8)
		);
		assert!(rise(8).contains("duration-[333ms]"), "{}", rise(8));
	}

	#[test]
	fn the_measure_keeps_the_margins_and_the_column() {
		// The tests' phone is 390 wide: 350 between the margins.
		assert!((measure() - 350.0).abs() < f32::EPSILON, "{}", measure());
	}

	/// `make`, with the game's words to read, as the app provides them.
	fn with_words(make: impl FnOnce() -> Element) -> Element {
		leptoskit::reactive::owner::Owner::new().with(|| {
			crate::l10n::L10n::new(&[]).provide();
			make()
		})
	}

	/// Every control of the kit, at rest and live, and each one busy or
	/// disabled, on a phone-sized page.
	#[allow(
		clippy::too_many_lines,
		reason = "test fixture listing every kit control"
	)]
	fn controls(presses: &std::sync::Arc<std::sync::atomic::AtomicUsize>) -> Element {
		use std::sync::atomic::Ordering;

		use crate::theme::CHAFF;
		let press = |presses: &std::sync::Arc<std::sync::atomic::AtomicUsize>| {
			let presses = std::sync::Arc::clone(presses);
			move || {
				presses.fetch_add(1, Ordering::SeqCst);
			}
		};
		let tabs = [
			(TabIcon::Lamp, "tab-lamp"),
			(TabIcon::Box, "tab-box"),
			(TabIcon::Blade, "tab-blade"),
			(TabIcon::Book, "tab-book"),
			(TabIcon::Crack, "tab-crack"),
		]
		.into_iter()
		.enumerate()
		.map(|(index, (icon, id))| {
			Tab {
				icon,
				label: id.to_owned(),
				test_id: id.to_owned(),
				active: index == 0,
				state: State::Rest,
				open: Box::new(press(presses)),
			}
		})
		.collect();
		View()
			.class("w-full px-5 gap-3")
			.child(
				Primary::new("Go hunting", CHAFF)
					.detail("2 nearby")
					.test_id("primary")
					.on_press(press(presses)),
			)
			.child(
				Primary::new("Throw the orb", CHAFF)
					.disabled("Needs 40 soul")
					.test_id("primary-disabled")
					.on_press(press(presses)),
			)
			.child(
				Secondary::new("Back to the sanctum")
					.test_id("secondary")
					.on_press(press(presses)),
			)
			.child(
				Secondary::new("Buy")
					.state(State::Busy)
					.test_id("secondary-busy")
					.on_press(press(presses)),
			)
			.child(
				Quiet::new("Colophon")
					.test_id("quiet")
					.on_press(press(presses)),
			)
			.child(
				Quiet::new("Go")
					.test_id("quiet-short")
					.on_press(press(presses)),
			)
			.child(
				Chip::new("Spirit", true, CHAFF)
					.test_id("chip")
					.on_press(press(presses)),
			)
			.child(
				BackButton::new()
					.test_id("back-button")
					.on_press(press(presses)),
			)
			.child(Slip::new("A slip").test_id("slip").on_press(press(presses)))
			.child(
				Row::new("Penguin #1")
					.status("Loose")
					.figure("1:47")
					.test_id("row")
					.on_press(press(presses)),
			)
			.child(
				Toggle::new(ToggleKind::Switch, "Music", true, CHAFF)
					.test_id("switch")
					.on_press(press(presses)),
			)
			.child(
				Toggle::new(ToggleKind::Checkbox, "Haptics", false, CHAFF)
					.test_id("checkbox")
					.on_press(press(presses)),
			)
			.child(
				Toggle::new(ToggleKind::Radio, "Night", true, CHAFF)
					.test_id("radio")
					.on_press(press(presses)),
			)
			.child(
				Toggle::new(ToggleKind::Switch, "Locked", true, CHAFF)
					.state(State::Busy)
					.test_id("switch-busy")
					.on_press(press(presses)),
			)
			.child(tab_bar(tabs, CHAFF))
	}

	#[test]
	fn every_control_keeps_a_target_of_forty_four_points_and_only_rest_takes_presses() {
		use std::sync::Arc;
		use std::sync::atomic::AtomicUsize;
		use std::sync::atomic::Ordering;

		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let presses = Arc::new(AtomicUsize::new(0));
		let page = Arc::clone(&presses);
		let mut tester = WidgetTester::new(
			move || with_words(|| ScrollView().class("w-full h-screen").child(controls(&page))),
			390.0,
			1600.0,
		)
		.unwrap();
		let target = space::TARGET as f32;
		for id in [
			"primary",
			"primary-disabled",
			"secondary",
			"secondary-busy",
			"quiet",
			"quiet-short",
			"chip",
			"back-button",
			"slip",
			"row",
			"switch",
			"checkbox",
			"radio",
			"switch-busy",
			"tab-lamp",
			"tab-box",
			"tab-blade",
			"tab-book",
			"tab-crack",
		] {
			let frame = tester.find(&Finder::test_id(id)).unwrap().frame;
			assert!(
				frame.height >= target && frame.width >= target,
				"{id} is {frame:?}"
			);
		}
		// The primary is 54 points tall, and grows rather than clip a label
		// the tests' host measures wider than the face does.
		let primary = tester.find(&Finder::test_id("primary")).unwrap().frame;
		assert!(
			primary.height >= space::PRIMARY as f32 && primary.width >= 349.0,
			"{primary:?}\n{}",
			tester.tree()
		);
		// At 390 wide, the five tabs inside `px-5` (350 wide) split cleanly
		// without overflowing, and on a full-width bar they fill 78px each.
		let tab = tester.find(&Finder::test_id("tab-box")).unwrap().frame;
		assert!(
			tab.width >= target && (tab.height - space::TAB_HEIGHT as f32).abs() < 0.01,
			"{tab:?}"
		);

		for (id, count) in [
			("primary", 1),
			("secondary", 2),
			("quiet", 3),
			("chip", 4),
			("back-button", 5),
			("slip", 6),
			("row", 7),
			("switch", 8),
			("tab-box", 9),
		] {
			tester.tap(&Finder::test_id(id)).unwrap();
			assert_eq!(presses.load(Ordering::SeqCst), count, "{id}");
		}
		for id in ["primary-disabled", "secondary-busy", "switch-busy"] {
			let _refused = tester.tap(&Finder::test_id(id));
			assert_eq!(presses.load(Ordering::SeqCst), 9, "{id} took a press");
		}
	}

	#[test]
	fn tab_bar_centres_each_destination_in_its_share_of_the_column() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		use crate::theme::CHAFF;

		let make_tabs = || {
			[
				(TabIcon::Lamp, "tab-lamp"),
				(TabIcon::Box, "tab-box"),
				(TabIcon::Blade, "tab-blade"),
				(TabIcon::Book, "tab-book"),
				(TabIcon::Crack, "tab-crack"),
			]
			.into_iter()
			.enumerate()
			.map(|(index, (icon, id))| {
				Tab {
					icon,
					label: id.to_owned(),
					test_id: id.to_owned(),
					active: index == 0,
					state: State::Rest,
					open: Box::new(|| {}),
				}
			})
			.collect()
		};
		for viewport_width in [320.0_f32, 360.0, 390.0, 1280.0] {
			let tester = WidgetTester::new(
				move || with_words(|| View().class("w-full").child(tab_bar(make_tabs(), CHAFF))),
				viewport_width,
				800.0,
			)
			.unwrap();
			let width = viewport_width.min(space::COLUMN as f32);
			let ids = ["tab-lamp", "tab-box", "tab-blade", "tab-book", "tab-crack"];
			for (index, id) in ids.into_iter().enumerate() {
				let frame = tester.find(&Finder::test_id(id)).unwrap().frame;
				let centre = (viewport_width - width) / 2.0 + (index as f32 + 0.5) * width / 5.0;
				assert!(
					(frame.x + frame.width / 2.0 - centre).abs() <= 1.0,
					"at {viewport_width}: expected {id} centred at {centre}, got {frame:?}"
				);
				assert!(
					frame.width >= space::TARGET as f32 && frame.height >= space::TAB_HEIGHT as f32,
					"at {viewport_width}: {id} is {frame:?}"
				);
				assert!(
					frame.x >= -0.5 && frame.x + frame.width <= viewport_width + 0.5,
					"at {viewport_width}: {id} overflows ({frame:?})"
				);
			}
		}
	}

	#[test]
	fn a_toggle_says_its_state_in_words_and_to_a_screen_reader() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		use crate::theme::CHAFF;
		let tester = WidgetTester::new(
			|| {
				with_words(|| {
					View()
						.child(
							Toggle::new(ToggleKind::Switch, "Music", true, CHAFF)
								.test_id("on")
								.print(),
						)
						.child(
							Toggle::new(ToggleKind::Switch, "Haptics", false, CHAFF)
								.test_id("off")
								.print(),
						)
						.child(
							Toggle::new(ToggleKind::Switch, "Locked", true, CHAFF)
								.state(State::Disabled)
								.test_id("disabled-on")
								.print(),
						)
				})
			},
			390.0,
			844.0,
		)
		.unwrap();
		let tree = tester.tree();
		assert!(tree.contains("ON"), "{tree}");
		assert!(tree.contains("OFF"), "{tree}");
		tester.find(&Finder::test_id("on")).unwrap();
		tester.find(&Finder::test_id("disabled-on")).unwrap();
	}

	#[test]
	fn stamp_fits_every_level_from_one_to_thirty() {
		use leptoskit_testing::WidgetTester;

		use crate::theme::COBALT;
		use crate::theme::roman_numeral;
		let tester = WidgetTester::new(
			|| {
				with_words(|| {
					(1..=30).fold(View().class("w-full gap-1"), |col, level| {
						let numeral = roman_numeral(level);
						col.child(stamp(&numeral, COBALT, level as u32))
					})
				})
			},
			390.0,
			2600.0,
		)
		.unwrap();
		assert!(tester.tree().contains("XXVIII"));
	}
}
