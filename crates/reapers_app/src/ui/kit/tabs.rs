//! The tab bar (§8): five places, each a drawn icon over a label, under a
//! rough raised rule — plus [`sub_tabs`] for in-page WAI-ARIA tablists.

use leptoskit::native::Current;
use leptoskit::native::Role;
use leptoskit::prelude::*;

use super::Action;
use super::State;
use super::Surface;
use super::crop_marks_on;
use super::surfaces::divider_on;
use super::with_tap;
use crate::l10n::Messages as _;
use crate::routes::Route;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::ink::Ink;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::text::label;

/// The icon box: icons are drawn round its centre, in the 24-point box the
/// bible gives them with room for their overshoot.
const ICON: f32 = 32.0;

/// A well behind the selected label and a deeper impression under the
/// finger. The underline still distinguishes selection from hover.
fn tab_ground(surface: Surface, active: bool) -> String {
	let (well, pressed) = match surface {
		Surface::Vigil => (SCRIM.hex(), KEY.hex()),
		Surface::Paper => (KEY.hex_alpha(0.08), KEY.hex_alpha(0.14)),
	};
	let hover = if active { "" } else { "hover:" };
	format!("{hover}bg-[{well}] active:bg-[{pressed}]")
}

/// The five icons, one stroke family: rough seeded paths, two passes, round
/// caps, 1.7 points, no fill but the active hachure (§8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabIcon {
	/// The sanctum: a lamp on its hook.
	Lamp,
	/// The vault: a lidded box.
	Box,
	/// The armory: a blade.
	Blade,
	/// The codex: an open book.
	Book,
	/// The rifts: a cracked ring.
	Crack,
}

impl TabIcon {
	/// The icon's strokes, and the outline its active hachure fills.
	fn marks(self) -> (Vec<Mark>, Vec<(f32, f32)>) {
		let (x, y) = (ICON / 2.0, ICON / 2.0);
		match self {
			Self::Lamp => {
				let ring: Vec<(f32, f32)> = (0..16)
					.map(|step| {
						let angle = step as f32 / 16.0 * std::f32::consts::TAU;
						(x + 8.0 * angle.cos(), y + 1.0 + 8.0 * angle.sin())
					})
					.collect();
				(
					vec![
						Mark::circle(x, y + 1.0, 9.0),
						Mark::line(x, y - 14.0, x, y - 9.0),
					],
					ring,
				)
			}
			Self::Box => {
				let outline = [
					(x - 10.0, y - 6.0),
					(x + 10.0, y - 6.0),
					(x + 10.0, y + 9.0),
					(x - 10.0, y + 9.0),
				];
				(
					vec![
						Mark::path(&outline, true),
						Mark::line(x - 11.0, y - 1.0, x + 11.0, y - 1.0),
					],
					outline.to_vec(),
				)
			}
			Self::Blade => {
				let outline = [
					(x - 9.0, y + 9.0),
					(x + 8.0, y - 10.0),
					(x + 10.0, y - 8.0),
					(x - 7.0, y + 11.0),
				];
				(
					vec![
						Mark::path(&outline, true),
						Mark::line(x - 11.0, y + 4.0, x - 3.0, y + 12.0),
					],
					outline.to_vec(),
				)
			}
			Self::Book => {
				let outline = [
					(x - 11.0, y - 7.0),
					(x, y - 4.0),
					(x + 11.0, y - 7.0),
					(x + 11.0, y + 8.0),
					(x, y + 10.0),
					(x - 11.0, y + 8.0),
				];
				(
					vec![
						Mark::path(&outline, true),
						Mark::line(x, y - 4.0, x, y + 10.0),
					],
					outline.to_vec(),
				)
			}
			Self::Crack => {
				let ring: Vec<(f32, f32)> = (0..16)
					.map(|step| {
						let angle = step as f32 / 16.0 * std::f32::consts::TAU;
						(x + 10.0 * angle.cos(), y + 12.0 * angle.sin())
					})
					.collect();
				(
					vec![
						Mark::path(
							&[
								(x - 2.0, y - 12.0),
								(x + 4.0, y - 4.0),
								(x - 3.0, y + 1.0),
								(x + 3.0, y + 11.0),
							],
							false,
						),
						Mark::ellipse(x, y, 11.0, 13.0),
					],
					ring,
				)
			}
		}
	}
}

/// One place on the tab bar.
pub struct Tab {
	pub icon: TabIcon,
	pub label: String,
	pub test_id: String,
	/// Whether it is the place the page is.
	pub active: bool,
	/// How it prints: at rest it answers the hand.
	pub state: State,
	/// Where it goes.
	pub open: Action,
}

/// One tab: responsive width (`min-w-[44px] max-w-[78px] flex-1`) by 56
/// points tall so five tabs fill 390 pt cleanly without overflowing 360 pt
/// or 320 pt phones, with its spot underline always mathematically centred.
///
/// - **Inactive:** ash icon and label.
/// - **Active:** paper icon and label, spot hachure inside the icon, and a
///   centred spot underline 28 points long.
/// - **Pressed:** the hachure prints at once, held.
/// - **Focused:** inset crop marks (`[role="navigation"] button:focus-visible::after`).
fn tab(tab: Tab, spot: Rgb, seed: u32) -> Element {
	let Tab {
		icon,
		label: text,
		test_id,
		active,
		state,
		open,
	} = tab;
	let colour = if active { PAPER } else { ASH };
	let (strokes, outline) = icon.marks();
	let hachure = Recipe::once(Mark::hatch(&outline, 2.6, 60), seed.wrapping_add(9));
	let mut plate = Plate::new(ICON, ICON).stroke(&hachure, Ink::Current, 1.4);
	for (index, mark) in strokes.into_iter().enumerate() {
		plate = plate.stroke(
			&Recipe::twice(mark, seed.wrapping_add(index as u32 * 13)),
			colour,
			stroke::ICON,
		);
	}
	let hachure_ink = if active || state == State::Pressed {
		format!("text-[{}]", spot.hex())
	} else {
		format!("text-[#00000000] active:text-[{}]", spot.hex())
	};
	let mut cell = Pressable(text.clone())
		.class(format!(
			"relative flex-1 min-w-[{}px] max-w-[{}px] h-[{}px] items-center justify-start pt-1 {hachure_ink} {}",
			space::TARGET,
			space::TAB_WIDTH,
			space::TAB_HEIGHT,
			tab_ground(Surface::Vigil, active)
		))
		.test_id(test_id)
		.child(plate.sized())
		.child(label(&text, Step::S1.size(), colour));
	if active {
		cell = cell.aria_current(Current::Page).child(
			View()
				.class("absolute left-0 right-0 bottom-0 items-center")
				.aria_hidden(true)
				.child(
					View().class("relative w-[28px] h-[4px]").child(
						Plate::new(28.0, 4.0)
							.stroke(
								&Recipe::once(
									Mark::line(0.5, 2.4, 27.5, 1.8),
									seed.wrapping_add(5),
								),
								spot,
								stroke::EMPHASIS,
							)
							.over(),
					),
				),
		);
	}
	if state == State::Focused {
		cell = cell.child(crop_marks_on(Surface::Vigil));
	}
	if state.takes_presses() {
		cell.on_press(with_tap(open))
	} else {
		cell
	}
}

/// The tab bar: a rough raised rule over five tabs, in the spot of the
/// bound reaper's light, padded clear of the home indicator.
pub fn tab_bar(tabs: Vec<Tab>, spot: Rgb) -> Element {
	let words = crate::app::messages();
	// Keep the five targets contiguous on phones. On wider screens their
	// centres divide the same measure as the ledger above them.
	let width = space::COLUMN as f32;
	let rule = Plate::new(width, 4.0).stroke(
		&Recipe::once(Mark::line(0.0, 2.0, width, 2.4), 7701),
		RAISED,
		stroke::TAB_RULE,
	);
	let mut row = View().class(format!("w-full max-w-[{width}px] flex-row justify-around"));
	for (index, entry) in tabs.into_iter().enumerate() {
		row = row.child(tab(entry, spot, 7710 + index as u32 * 101));
	}
	View()
		.class("w-full items-center pb-safe")
		.role(Role::Navigation)
		.accessibility_label(words.nav_primary())
		.child(
			View()
				.class(format!("relative w-full max-w-[{width}px] h-[4px]"))
				.aria_hidden(true)
				.child(rule.over()),
		)
		.child(row)
}

/// The persistent five-tab bar shared across Sanctum, Vault, Armory, Codex,
/// and Rifts. Moving from Sanctum pushes onto the back stack; moving among
/// sibling tabs replaces so Back returns cleanly to the Sanctum.
pub fn app_tabs(active: TabIcon, spot: Rgb) -> Element {
	let words = crate::app::messages();
	let entry = |icon: TabIcon, text: &str, id: &str, route: Route| {
		let is_active = icon == active;
		let from_sanctum = active == TabIcon::Lamp;
		Tab {
			icon,
			label: text.to_owned(),
			test_id: id.to_owned(),
			active: is_active,
			state: State::Rest,
			open: Box::new(move || {
				if is_active {
					return;
				}
				if icon == TabIcon::Lamp {
					crate::screens::home();
				} else if from_sanctum {
					crate::screens::open(route.clone());
				} else if let Some(nav) = crate::screens::navigation() {
					nav.replace(route.clone());
				}
			}),
		}
	};
	tab_bar(
		vec![
			entry(
				TabIcon::Lamp,
				words.sanctum_overline(),
				"sanctum-tab",
				Route::Index,
			),
			entry(
				TabIcon::Box,
				words.sanctum_vault(),
				"sanctum-vault",
				Route::Vault,
			),
			entry(
				TabIcon::Blade,
				words.sanctum_armory(),
				"sanctum-armory",
				Route::Armory,
			),
			entry(
				TabIcon::Book,
				words.sanctum_codex(),
				"sanctum-codex",
				Route::Codex,
			),
			entry(
				TabIcon::Crack,
				words.sanctum_rifts(),
				"sanctum-rifts",
				Route::Rifts,
			),
		],
		spot,
	)
}

/// One tab inside an in-page [`sub_tabs`] strip (Vault filters, Armory
/// categories, Studio modes).
pub struct SubTab {
	pub label: String,
	pub test_id: String,
	pub active: bool,
	pub open: Action,
}

impl SubTab {
	pub fn new(
		label: impl Into<String>,
		test_id: impl Into<String>,
		active: bool,
		open: impl Fn() + Send + Sync + 'static,
	) -> Self {
		Self {
			label: label.into(),
			test_id: test_id.into(),
			active,
			open: Box::new(open),
		}
	}
}

/// A WAI-ARIA `Role::TabList` strip of in-page tabs: each tab keeps a 44 pt
/// target height, prints in neutral ink (never small text in spot light),
/// and underlines the active tab with a two-point spot stroke on vigil (or
/// key ink on paper so contrast never dips on cream stock).
pub fn sub_tabs(tabs: Vec<SubTab>, spot: Rgb, surface: Surface, accessible_label: &str) -> Element {
	let (active_ink, inactive_ink, underline_ink) = match surface {
		Surface::Vigil => (PAPER, ASH, spot),
		Surface::Paper => (KEY, RAISED, KEY),
	};
	let mut strip = View()
		.class("w-full flex-row flex-wrap items-stretch gap-x-2 gap-y-1")
		.role(Role::TabList)
		.accessibility_label(accessible_label.to_owned());
	for entry in tabs {
		let seed = seed_for(&entry.test_id);
		let ink = if entry.active {
			active_ink
		} else {
			inactive_ink
		};
		let mut button = Pressable(entry.label.clone())
			.class(format!(
				"relative flex-auto min-w-[68px] max-w-full min-h-[{target}px] items-center justify-center px-1 py-2 {}",
				tab_ground(surface, entry.active),
				target = space::TARGET
			))
			.role(Role::Tab)
			.aria_selected(entry.active)
			.test_id(entry.test_id)
			.on_press(with_tap(entry.open))
			.child(label(&entry.label, Step::S2.size(), ink).class("text-center"));
		if entry.active {
			button = button.child(
				View()
					.class("absolute left-2 right-2 bottom-0 h-[4px]")
					.aria_hidden(true)
					.child(
						Plate::new(64.0, 4.0)
							.stroke(
								&Recipe::once(Mark::line(0.5, 2.2, 63.5, 1.8), seed),
								underline_ink,
								stroke::EMPHASIS,
							)
							.over(),
					),
			);
		}
		strip = strip.child(button);
	}
	View()
		.class("w-full")
		.child(strip)
		.child(divider_on(surface, seed_for(accessible_label)))
}
