//! The marks (§8): what a screen counts and measures with. The drawn arrows,
//! disclosure mark, class mark, rarity & rating pips, tally of the taken,
//! level stamp, soul dial, lamp, and meter.

use leptoskit::native::Role;
use leptoskit::prelude::*;
use reapers_rules::CaptureRules;

use super::Surface;
use super::steady;
use crate::l10n::Messages as _;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::display_width;
use crate::theme::fit_display_line;
use crate::theme::stroke;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::text::display_words;
use crate::ui::text::figure;
use crate::ui::text::label;
use crate::ui::text::wound_words;

/// The horizontal advance of one five-stroke gate in [`tally`], in points.
/// Callers sizing a tally container read this constant so the newest spot
/// stroke is never clipped.
pub const TALLY_GATE: f32 = 29.0;

/// An arrow drawn by hand, pointing right, for "2 nearby →": a shaft and
/// an open head, in the icons' stroke (§8, "Arrows and swap marks are drawn").
pub fn arrow(colour: Rgb, seed: u32) -> Element {
	Plate::new(16.0, 12.0)
		.stroke(
			&Recipe::twice(Mark::line(1.5, 6.0, 14.0, 6.2), seed),
			colour,
			stroke::ICON,
		)
		.stroke(
			&Recipe::once(
				Mark::path(&[(9.5, 1.8), (14.4, 6.1), (9.5, 10.4)], false),
				seed.wrapping_add(1),
			),
			colour,
			stroke::ICON,
		)
		.sized()
}

/// A left-pointing hand-drawn arrow for [`super::BackButton`], matching
/// [`arrow`]'s stroke and weight.
pub fn back_arrow(colour: Rgb, seed: u32) -> Element {
	Plate::new(16.0, 12.0)
		.stroke(
			&Recipe::twice(Mark::line(14.5, 6.0, 2.0, 6.2), seed),
			colour,
			stroke::ICON,
		)
		.stroke(
			&Recipe::once(
				Mark::path(&[(6.5, 1.8), (1.6, 6.1), (6.5, 10.4)], false),
				seed.wrapping_add(1),
			),
			colour,
			stroke::ICON,
		)
		.sized()
}

/// A hand-drawn disclosure mark: points right when closed and down when
/// open, for collapsible rows (codex sets, hunt briefing guide).
pub fn disclosure_mark(open: bool, colour: Rgb, seed: u32) -> Element {
	let points: [(f32, f32); 3] = if open {
		[(2.5, 4.5), (7.0, 9.8), (11.5, 4.5)]
	} else {
		[(4.5, 2.5), (9.8, 7.0), (4.5, 11.5)]
	};
	Plate::new(14.0, 14.0)
		.stroke(
			&Recipe::twice(Mark::path(&points, false), seed),
			colour,
			stroke::ICON,
		)
		.sized()
}

/// A registration mark: a circle of `radius` crossed by a hair `span` long.
fn registration(radius: f32, span: f32, colour: Rgb, width: f32, seed: u32) -> Element {
	let side = span + 2.0;
	let centre = side / 2.0;
	Plate::new(side, side)
		.stroke(
			&Recipe::once(Mark::circle(centre, centre, radius), seed),
			colour,
			width,
		)
		.stroke(
			&Recipe::once(
				Mark::line(1.0, centre, side - 1.0, centre),
				seed.wrapping_add(1),
			),
			colour,
			width,
		)
		.stroke(
			&Recipe::once(
				Mark::line(centre, 1.0, centre, side - 1.0),
				seed.wrapping_add(2),
			),
			colour,
			width,
		)
		.sized()
}

/// The class mark: a registration mark in the spot, a circle of 6 points
/// crossed by an 18-point hair (§8).
pub fn class_mark(spot: Rgb, seed: u32) -> Element {
	registration(6.0, 18.0, spot, stroke::MARK, seed)
}

/// Rarity pips on `surface`: `count` registration marks beside a name, one
/// for common up to four for epic, in paper on vigil or key on paper (§8).
/// There is no rarity colour.
pub fn pips_on(count: u8, surface: Surface, seed: u32) -> Element {
	let colour = match surface {
		Surface::Vigil => PAPER,
		Surface::Paper => KEY,
	};
	(0..count.clamp(1, 4)).fold(
		View()
			.class("flex-row items-center gap-1")
			.aria_hidden(true),
		|row, index| {
			row.child(registration(
				3.6,
				11.0,
				colour,
				1.1,
				seed.wrapping_add(u32::from(index) * 17),
			))
		},
	)
}

/// Rarity pips on the dark vigil page.
pub fn pips(count: u8, seed: u32) -> Element {
	pips_on(count, Surface::Vigil, seed)
}

/// A compact state-carrying status dot (`14×14`): a filled `spot` disc inside
/// a key ring when active, or an ash outline ring (4.83:1 on Vigil) when
/// inactive. Shared across Vault, Armory, Codex, and Soul.
pub fn status_dot(active: bool, spot: Rgb, seed: u32) -> Element {
	let plate = if active {
		Plate::new(14.0, 14.0)
			.fill(&Recipe::once(Mark::waxing(7.0, 7.0, 4.8, 1.0), 0), spot)
			.stroke(
				&Recipe::once(Mark::circle(7.0, 7.0, 5.2), seed),
				KEY,
				stroke::DIVIDER,
			)
	} else {
		Plate::new(14.0, 14.0).stroke(
			&Recipe::once(Mark::circle(7.0, 7.0, 4.8), seed),
			ASH,
			stroke::DIVIDER,
		)
	};
	View()
		.class("shrink-0 w-[14px] h-[14px] items-center justify-center")
		.aria_hidden(true)
		.child(plate.sized())
}

/// A discrete stat rating (`filled` of `total`) drawn as rough circular
/// marks — filled discs in `spot` with key rings for earned pips, bare
/// ash/raised rings for unfilled (≥ 4.83:1 on Vigil, 7.97:1 on Paper) —
/// paired with a numeric figure and proper `Role::Meter` semantics.
pub fn rating_pips(
	name: &str,
	filled: u8,
	total: u8,
	spot: Rgb,
	surface: Surface,
	seed: u32,
) -> Element {
	let total = total.max(1);
	let filled = filled.min(total);
	let (name_ink, value_ink, empty_ring, filled_ring) = match surface {
		Surface::Vigil => (ASH, PAPER, ASH, KEY),
		Surface::Paper => (RAISED, KEY, RAISED, KEY),
	};
	let mut marks = View()
		.class("flex-row items-center gap-1")
		.aria_hidden(true);
	for index in 0..total {
		let pip_seed = seed.wrapping_add(u32::from(index) * 23);
		let mut plate = Plate::new(14.0, 14.0);
		if index < filled {
			plate = plate
				.fill(&Recipe::once(Mark::waxing(7.0, 7.0, 4.5, 1.0), 0), spot)
				.stroke(
					&Recipe::once(Mark::circle(7.0, 7.0, 4.8), pip_seed),
					filled_ring,
					1.3,
				);
		} else {
			plate = plate.stroke(
				&Recipe::once(Mark::circle(7.0, 7.0, 4.5), pip_seed),
				empty_ring,
				1.3,
			);
		}
		marks = marks.child(plate.sized());
	}
	View()
		.class("w-full flex-row items-center justify-between gap-3 py-1")
		.role(Role::Meter)
		.accessibility_label(name.to_owned())
		.aria_value_now(f64::from(filled))
		.aria_value_min(0.0)
		.aria_value_max(f64::from(total))
		.aria_value_text(format!("{filled} / {total}"))
		.child(label(name, Step::S2.size(), name_ink).aria_hidden(true))
		.child(
			View()
				.class("flex-row items-center gap-2 shrink-0")
				.child(marks)
				.child(
					figure(format!("{filled}/{total}"), Step::S2.size(), value_ink)
						.aria_hidden(true),
				),
		)
}

/// The tally of the taken: gates of five rough paper strokes, the newest
/// stroke in the spot at 2.2 points (§8). At most `gates` gates are drawn;
/// the figure beside the tally always says the whole count.
pub fn tally(count: u32, gates: u32, spot: Rgb, seed: u32) -> Element {
	const STROKE: f32 = 5.2;
	const HEIGHT: f32 = 24.0;
	let shown = count.min(gates.max(1) * 5);
	let drawn_gates = shown.div_ceil(5).max(1);
	let width = drawn_gates as f32 * TALLY_GATE;
	let mut plate = Plate::new(width, HEIGHT);
	for index in 0..shown {
		let gate = index / 5;
		let place = index % 5;
		let left = gate as f32 * TALLY_GATE + 2.0;
		let newest = index + 1 == shown;
		let (colour, width) = if newest {
			(spot, stroke::EMPHASIS)
		} else {
			(PAPER, stroke::TALLY)
		};
		let mark = if place == 4 {
			// The fifth closes the gate, across the other four.
			Mark::line(left - 2.0, HEIGHT - 6.0, left + 3.0 * STROKE + 3.0, 6.0)
		} else {
			let x = left + place as f32 * STROKE;
			Mark::line(x, 2.0, x + 0.6, HEIGHT - 2.0)
		};
		plate = plate.stroke(
			&Recipe::once(mark, seed.wrapping_add(index * 31)),
			colour,
			width,
		);
	}
	plate.sized()
}

/// The level stamp on `surface`, a chop: a rough ring of two passes and a
/// broken inner ring, turned −6 to −9° by `seed`, round "Level" and the
/// Roman numeral in Display (§8, §9). Wide numerals like "XXVIII" scale to
/// fit inside the ring and step onto paper/key ink below s5 so contrast
/// holds for every class light including cobalt (§15.1).
pub fn stamp_on(numeral: &str, spot: Rgb, surface: Surface, seed: u32) -> Element {
	const SIDE: f32 = 72.0;
	const INNER_SPAN: f32 = 48.0;
	let words = crate::app::messages();
	let turn = 6 + seed % 4;
	let centre = SIDE / 2.0;
	let (ring_ink, label_ink) = match surface {
		Surface::Vigil => (spot, PAPER),
		Surface::Paper => (KEY, KEY),
	};
	let ring = Plate::new(SIDE, SIDE)
		.stroke(
			&Recipe::twice(Mark::circle(centre, centre, 33.0), seed),
			ring_ink,
			stroke::STAMP,
		)
		.stroke(
			&Recipe::once(
				Mark::arc(centre, centre, 28.0, 2.3, 7.6),
				seed.wrapping_add(1),
			),
			ring_ink,
			1.1,
		);
	let em = display_width(numeral).max(0.5);
	let fitted = fit_display_line(numeral, INNER_SPAN, Step::S6);
	let (size, numeral_ink) = if em * fitted as f32 <= INNER_SPAN {
		let ink = match surface {
			Surface::Vigil => spot,
			Surface::Paper => KEY,
		};
		(fitted, ink)
	} else {
		// Numerals such as "XVIII" or "XXVIII" exceed 48pt even at s5 (22pt).
		// Scale to fit the ring cleanly and print in high-contrast neutral ink
		// so cobalt never prints below Step::SPOT_MINIMUM.
		let compact = ((INNER_SPAN / em).floor() as u32).clamp(14, Step::S5.size() - 1);
		let ink = match surface {
			Surface::Vigil => PAPER,
			Surface::Paper => KEY,
		};
		(compact, ink)
	};
	let press = if steady() {
		String::new()
	} else {
		"starting:scale-[1.15] transition-transform duration-[166ms] ease-out".to_owned()
	};
	View()
		.class(format!(
			"relative shrink-0 w-[{SIDE}px] h-[{SIDE}px] items-center justify-center -rotate-[{turn}deg] {press}"
		))
		.accessibility_label(format!("{} {numeral}", words.common_level()))
		.child(ring.over())
		.child(
			label(words.common_level(), Step::S1.size(), label_ink)
				.class("mt-1")
				.aria_hidden(true),
		)
		.child(
			display_words(numeral, size, numeral_ink)
				.class("mt-0")
				.aria_hidden(true),
		)
}

/// The level stamp on the dark vigil page.
pub fn stamp(numeral: &str, spot: Rgb, seed: u32) -> Element {
	stamp_on(numeral, spot, Surface::Vigil, seed)
}

/// The soul dial round the orb (§8): a ring of 7.5 points in key under the
/// spot's arc of what is held, and a paper notch at 40, an orb's cost.
/// Under 40 the arc prints in ash and the dial says what it needs at s2
/// (12pt, the hunt's floor).
pub fn soul_dial(soul: f64, spot: Rgb, seed: u32) -> Element {
	const SIDE: f32 = 72.0;
	const RADIUS: f32 = 26.0;
	let words = crate::app::messages();
	let centre = SIDE / 2.0;
	let soul = soul.clamp(0.0, CaptureRules::SOUL_MAX);
	let ready = soul >= CaptureRules::COST;
	// Kept to whole hundredths, so the dial draws at most a hundred arcs.
	let share = (soul / CaptureRules::SOUL_MAX * 100.0).round() as f32 / 100.0;
	let start = -std::f32::consts::FRAC_PI_2;
	let tau = std::f32::consts::TAU;
	let notch = start + tau * (CaptureRules::COST / CaptureRules::SOUL_MAX) as f32;
	let (cos, sin) = (notch.cos(), notch.sin());
	let mut plate = Plate::new(SIDE, SIDE).stroke(
		&Recipe::once(Mark::circle(centre, centre, RADIUS), seed),
		KEY,
		7.5,
	);
	if share >= 0.995 {
		plate = plate.stroke(
			&Recipe::twice(Mark::circle(centre, centre, RADIUS), seed.wrapping_add(1)),
			if ready { spot } else { ASH },
			4.0,
		);
	} else if share > 0.0 {
		plate = plate.stroke(
			&Recipe::twice(
				Mark::arc(centre, centre, RADIUS, start, start + tau * share),
				seed.wrapping_add(1),
			),
			if ready { spot } else { ASH },
			4.0,
		);
	}
	plate = plate.stroke(
		&Recipe::once(
			Mark::line(
				centre + cos * (RADIUS - 6.0),
				centre + sin * (RADIUS - 6.0),
				centre + cos * (RADIUS + 6.0),
				centre + sin * (RADIUS + 6.0),
			),
			seed.wrapping_add(2),
		),
		PAPER,
		stroke::EMPHASIS,
	);
	let figure_text = format!("{}", soul.floor() as i64);
	let value_text = format!("{figure_text} / {}", CaptureRules::SOUL_MAX as i64);
	let mut dial = View()
		.class("items-center gap-1")
		.role(Role::Meter)
		.accessibility_label(words.dial_soul())
		.aria_value_now(soul)
		.aria_value_min(0.0)
		.aria_value_max(CaptureRules::SOUL_MAX)
		.aria_value_text(value_text)
		.child(
			View()
				.class(format!(
					"relative w-[{SIDE}px] h-[{SIDE}px] items-center justify-center"
				))
				.child(plate.over())
				.child(figure(figure_text, Step::S3.size(), PAPER).aria_hidden(true)),
		);
	if !ready {
		dial = dial.child(
			label(
				&words.dial_needs(CaptureRules::COST as i64),
				Step::S2.size(),
				ASH,
			)
			.aria_hidden(true),
		);
	}
	dial
}

/// The lamp (§8): experience to the next level as a waxing disc of
/// `radius` points, the earned part solid spot, the rest a spot halftone,
/// inside a rough two-pass ring. Full, the ring doubles.
pub fn lamp(radius: f32, fraction: f64, spot: Rgb, seed: u32) -> Element {
	let side = 2.0 * radius + 16.0;
	let centre = side / 2.0;
	let full = fraction >= 1.0;
	let mut plate = Plate::new(side, side)
		.fill(
			&Recipe::once(Mark::halftone(centre, centre, radius), 0),
			spot,
		)
		.fill(
			&Recipe::once(Mark::waxing(centre, centre, radius, fraction), 0),
			spot,
		)
		.stroke(
			&Recipe::twice(Mark::circle(centre, centre, radius + 3.0), seed),
			spot,
			1.4,
		);
	if full {
		plate = plate.stroke(
			&Recipe::twice(
				Mark::circle(centre, centre, radius + 6.5),
				seed.wrapping_add(1),
			),
			spot,
			1.4,
		);
	}
	plate.sized()
}

/// A labelled meter (§8) on `surface`: a paper strip with a key outline,
/// what remains hatched in key at 60°, what is gone bare paper, and the
/// figure beside it. When the meter is a loss (resolve) and under 15%,
/// the figure is struck in wound and `warning` says so in words at s2
/// (12pt, the hunt's floor); a husk's ward is never struck.
pub fn meter_with(
	accessible_name: &str,
	fraction: f64,
	figure_text: &str,
	warning: Option<&str>,
	width: f32,
	surface: Surface,
	seed: u32,
) -> Element {
	const HEIGHT: f32 = 12.0;
	let fraction = fraction.clamp(0.0, 1.0);
	// Kept to whole percents, so a draining meter draws at most a hundred
	// hatches.
	let remaining = ((fraction * 100.0).round() / 100.0) as f32 * width;
	let mut plate = Plate::new(width, HEIGHT).flood(0.0, 0.0, width, HEIGHT, PAPER);
	if remaining > 1.0 {
		plate = plate.stroke(
			&Recipe::once(
				Mark::hatch_box(0.0, 0.0, remaining, HEIGHT, 2.4, 60),
				seed.wrapping_add(1),
			),
			KEY,
			1.0,
		);
	}
	plate = plate.stroke(
		&Recipe::once(Mark::frame(width, HEIGHT, 1.5), seed),
		KEY,
		stroke::METER,
	);
	let critical = fraction < 0.15;
	let (figure_ink, warning_ink) = match surface {
		Surface::Vigil => (PAPER, PAPER),
		Surface::Paper => (KEY, WOUND),
	};
	let mut reading = View()
		.class("relative shrink-0")
		.child(figure(figure_text.to_owned(), Step::S2.size(), figure_ink).aria_hidden(true));
	let mut row = View()
		// The warning goes under the bar when the line is too short for it.
		.class("flex-row flex-wrap items-center gap-x-3 gap-y-2")
		.role(Role::Meter)
		.accessibility_label(accessible_name.to_owned())
		.aria_value_now(fraction * 100.0)
		.aria_value_min(0.0)
		.aria_value_max(100.0)
		.aria_value_text(figure_text.to_owned())
		.child(
			View()
				.class(format!("relative w-[{width}px] h-[{HEIGHT}px] shrink-0"))
				.aria_hidden(true)
				.child(plate.over()),
		);
	match warning {
		Some(words) if critical => {
			reading = reading.child(
				View()
					.class("absolute left-[-2px] right-[-2px] top-[7px] h-[4px]")
					.aria_hidden(true)
					.child(
						Plate::new(40.0, 4.0)
							.stroke(
								&Recipe::once(
									Mark::line(0.5, 2.6, 39.5, 1.6),
									seed.wrapping_add(2),
								),
								WOUND,
								stroke::EMPHASIS,
							)
							.over(),
					),
			);
			row = row.child(reading).child(wound_words(
				label(words, Step::S2.size(), warning_ink),
				Step::S2.size(),
			));
		}
		_ => row = row.child(reading),
	}
	row
}

/// A meter on the vigil page whose accessible name is its `warning` or
/// `figure_text`. Prefer [`meter_with`] when a distinct label exists.
pub fn meter(
	fraction: f64,
	figure_text: &str,
	warning: Option<&str>,
	width: f32,
	seed: u32,
) -> Element {
	let name = warning.unwrap_or(figure_text);
	meter_with(
		name,
		fraction,
		figure_text,
		warning,
		width,
		Surface::Vigil,
		seed,
	)
}
