//! The marks printed flat over a fight, as the art bible sets them out
//! (§11, §12.2): the burst at the pistol's muzzle and the smear of its kick,
//! which stand in for the flash the pistol once drew in light, printed with
//! the splats of its blows ([`super::blow`]) and the sight over them.
//!
//! Each is a function of the frame it is asked about, counted at sixty a
//! second from the first frame shown after its event ([`frames_since`]),
//! and of where it falls on the screen, in the view's own points. Nothing
//! reads a clock and nothing is remembered, so the same frame prints the
//! same marks: a bench can step through them and a test can hold them to
//! the bible's tables. The viewmodel seam works out where they fall and
//! prints them ([`crate::seams::viewmodel_marks`]).

use std::f64::consts::PI;
use std::f64::consts::TAU;

use leptoskit::native::vector::PathCommand;
use leptoskit::native::vector::Point;
use leptoskit::prelude::*;
use reapers_rules::SeededRandom;

use super::blow::Plates;
use super::blow::Splat;
use super::blow::splat;
use super::overlay::Sight;
use super::overlay::Sketch;
use super::overlay::colour;
use super::overlay::crosshair;
use crate::ink;
use crate::theme::Rgb;

/// A place on the screen, in points from its top left.
pub type At = (f64, f64);

/// How far round the sight nothing printed for a shot may come, in points
/// (§6.5, §11.4).
pub const CLEAR: f64 = 60.0;

/// The sixty-a-second frame `shown`, a tick of the hunt's clock as the
/// display shows it, is in, counted from the first frame shown after an
/// event on the rules' `tick`. An event is heard once its tick is past, so
/// its first frame is the one at `tick + 1`. Negative before then.
pub fn frames_since(shown: f64, tick: i64) -> i64 {
	(shown - tick as f64 - 1.0 + 1.0e-6).floor() as i64
}

/// The muzzle burst's star: how many tips, and the radii of its tips and of
/// the notches between them, with its key edge (§11.6).
const BURST_TIPS: usize = 10;
const BURST_OUTER: f64 = 17.0;
const BURST_INNER: f64 = 6.0;
const BURST_EDGE: f64 = 1.8;
/// How far past the pistol's muzzle, along its barrel, the burst's middle
/// is printed: clear of the barrel's flared mouth, so the star is seen
/// whole rather than half over the iron.
pub const BURST_AHEAD: f64 = 18.0;
/// The smear's edge in paper (§11.4), and how wide it is from the muzzle
/// back along the three frames before, each side of its middle: about the
/// barrel's width at the muzzle, about 3 pt across at its tail.
const SMEAR_EDGE: f64 = 1.25;
const SMEAR_WIDTHS: [f64; 4] = [12.0, 8.5, 5.0, 1.5];

/// Whether a shot's burst is printed on its `frame`: the first two (§11.6),
/// or only the first for a player who asks for less motion (§14).
pub const fn burst_shows(frame: i64, lively: bool) -> bool {
	frame == 0 || (lively && frame == 1)
}

/// Whether the smear of a shot's kick is printed on its `frame`: the first
/// (§11.4), and never for a player who asks for less motion (§14).
pub const fn smear_shows(frame: i64, lively: bool) -> bool {
	lively && frame == 0
}

/// How wide a stab's smear is at its widest, each side of its middle, how
/// far back it goes at most, the shares of that and the bows, in points, it
/// may be drawn with, and the steps it is drawn in.
const STAB_WIDTH: f64 = 15.0;
const STAB_LENGTH: f64 = 300.0;
const STAB_SHARES: [f64; 4] = [1.0, 0.75, 0.55, 0.4];
const STAB_BOWS: [f64; 6] = [24.0, 40.0, 56.0, 72.0, 88.0, 104.0];
const STAB_STEPS: usize = 16;
/// A stab's speed lines (§11.3): paper on a wider key, how many, how long at
/// the least and most, and how far to either side of the blade's path the
/// nearest and furthest run.
const LINE_PAPER: f64 = 2.2;
const LINE_KEY: f64 = 4.8;
const LINES: usize = 6;
const LINE_LENGTH: (f64, f64) = (40.0, 90.0);
const LINE_ASIDE: (f64, f64) = (26.0, 84.0);
/// The star a stab that strikes bursts in at its point: how many tips, the
/// least and most of them along the thrust, and the notches between them.
const STRIKE_TIPS: usize = 9;
const STRIKE_OUTER: (f64, f64) = (26.0, 52.0);
const STRIKE_INNER: f64 = 11.0;
const STRIKE_EDGE: f64 = 2.4;
/// The lines a crane slammed shut rings with: how many, and how far from the
/// drum's middle they begin and end.
const CLACK_LINES: usize = 7;
const CLACK_REACH: (f64, f64) = (36.0, 58.0);
/// A mark's frames, counted from its first.
const CLACK_FRAMES: i64 = 2;

/// Whether a stab's smear and speed lines are printed on its `frame`: the
/// drive's two (§11.4), and never for a player who asks for less motion
/// (§14).
pub const fn stab_shows(frame: i64, lively: bool) -> bool {
	lively && matches!(frame, 0 | 1)
}

/// Whether the star of a stab that struck is printed on its `frame`: from
/// the one it lands on, held three with the arms, or only that one for a
/// player who asks for less motion.
pub const fn strike_shows(frame: i64, lively: bool) -> bool {
	frame == 1 || (lively && matches!(frame, 2 | 3))
}

/// Whether the ring of a crane slammed shut on an action's `slammed` frame
/// is printed on its `frame`.
pub const fn clack_shows(frame: i64, slammed: i64, lively: bool) -> bool {
	lively && frame >= slammed && frame < slammed + CLACK_FRAMES
}

/// A stab as it is printed: the knife's point, the way the blade points
/// across the screen as it lands, as a unit vector, and what its marks are
/// turned by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stab {
	pub tip: At,
	pub heading: At,
	pub seed: i64,
	/// Where the point was, now and the three frames before, while its smear
	/// and its speed lines show.
	pub trail: Option<[At; 4]>,
	/// Whether the star of its strike shows.
	pub struck: bool,
}

/// What is printed over a fight on one frame, in the view's points.
#[derive(Clone, Debug, PartialEq)]
pub struct Print {
	/// The view's width and height.
	pub view: At,
	/// The reaper's spot: the second ink.
	pub spot: Rgb,
	/// The splats of the blows that struck, oldest first.
	pub splats: Vec<Splat>,
	/// The burst at the muzzle, and the seed that turns it.
	pub burst: Option<(At, i64)>,
	/// The smear of the pistol's kick: the muzzle now, then where it was the
	/// three frames before.
	pub smear: Option<[At; 4]>,
	/// The knife's stab.
	pub stab: Option<Stab>,
	/// The ring of a crane slammed shut round the drum, and its seed.
	pub clack: Option<(At, i64)>,
	/// The sight at the middle of the view, while there is one: what a press
	/// would do, and how far its arms stand out.
	pub sight: Option<(Sight, f64)>,
}

impl Print {
	/// Nothing printed, on a view `view` big.
	pub const fn blank(view: At, spot: Rgb) -> Self {
		Self {
			view,
			spot,
			splats: Vec::new(),
			burst: None,
			smear: None,
			stab: None,
			clack: None,
			sight: None,
		}
	}

	/// Whether nothing is printed.
	pub const fn is_blank(&self) -> bool {
		self.splats.is_empty()
			&& self.burst.is_none()
			&& self.smear.is_none()
			&& self.stab.is_none()
			&& self.clack.is_none()
			&& self.sight.is_none()
	}
}

/// The marks of `print`, filling their parent: the splats on the husk, the
/// smear and the burst at the muzzle, and the sight over them all.
pub fn print_view(print: &Print) -> Element {
	sketch(print).into_view(print.view.0, print.view.1)
}

/// The marks of `print`, as [`print_view`] shows them.
pub(crate) fn sketch(print: &Print) -> Sketch {
	let mut sketch = Sketch::default();
	let centre = (print.view.0 / 2.0, print.view.1 / 2.0);
	if let Some(stab) = &print.stab {
		drive(&mut sketch, stab, centre, print.spot);
	}
	let mut plates = Plates::default();
	for each in &print.splats {
		splat(&mut plates, each);
	}
	plates.print(&mut sketch, print.spot);
	if let Some(trail) = print.smear {
		smear(&mut sketch, trail, centre);
	}
	if let Some((at, seed)) = print.clack {
		clack(&mut sketch, at, seed, centre);
	}
	if let Some((at, seed)) = print.burst {
		burst(&mut sketch, at, seed, print.spot);
	}
	if let Some((sight, out)) = print.sight {
		crosshair(&mut sketch, centre, sight, out);
	}
	sketch
}

/// `at`, as a point of a path.
pub(super) fn point(at: At) -> Point {
	Point::new(at.0 as f32, at.1 as f32)
}

/// A closed shape through `corners`, added to `commands`.
pub(super) fn outline(commands: &mut Vec<PathCommand>, corners: &[At]) {
	let Some((first, rest)) = corners.split_first() else {
		return;
	};
	commands.push(PathCommand::MoveTo(point(*first)));
	commands.extend(rest.iter().map(|at| PathCommand::LineTo(point(*at))));
	commands.push(PathCommand::Close);
}

/// `at`, moved straight out from `centre` to the edge of the clear circle
/// if it was inside.
pub(super) fn clear_of(at: At, centre: At) -> At {
	kept_out(at, centre, CLEAR)
}

/// `at`, moved straight out from `centre` until it is `reach` from it, if it
/// was nearer.
fn kept_out(at: At, centre: At, reach: f64) -> At {
	let (dx, dy) = (at.0 - centre.0, at.1 - centre.1);
	let distance = dx.hypot(dy);
	if distance >= reach {
		return at;
	}
	if distance < 1.0e-9 {
		return (centre.0, centre.1 + reach);
	}
	(
		centre.0 + dx / distance * reach,
		centre.1 + dy / distance * reach,
	)
}

/// The burst of a shot at `at`, the muzzle: a ten-point star in the
/// reaper's `spot`, edged in key, turned by `seed`.
pub fn burst(sketch: &mut Sketch, at: At, seed: i64, spot: Rgb) {
	let turn = SeededRandom::new(seed).next_range(0.0, TAU / BURST_TIPS as f64);
	let corners: Vec<At> = (0..BURST_TIPS * 2)
		.map(|corner| {
			let radius = if corner % 2 == 0 {
				BURST_OUTER
			} else {
				BURST_INNER
			};
			let angle = turn + corner as f64 * PI / BURST_TIPS as f64;
			(at.0 + radius * angle.cos(), at.1 + radius * angle.sin())
		})
		.collect();
	let mut commands = Vec::with_capacity(corners.len() + 1);
	outline(&mut commands, &corners);
	sketch.push_commands(
		commands,
		Some(colour(spot, 1.0)),
		Some((colour(ink::KEY, 1.0), BURST_EDGE)),
	);
}

/// The marks of `stab`: the star it strikes in, the smear of the blade and
/// the lines of its speed, kept out of the sight's clear circle round
/// `centre`.
pub fn drive(sketch: &mut Sketch, stab: &Stab, centre: At, spot: Rgb) {
	if stab.struck {
		strike(sketch, stab, centre, spot);
	}
	if let Some(trail) = stab.trail {
		speed_lines(sketch, stab, centre);
		slash(sketch, trail, centre);
	}
}

/// The smear of a stab: a crescent from the knife's point back toward where
/// it was three frames before, bowed round the clear circle, and as long as
/// that lets it be. A point that has not moved leaves none.
fn slash(sketch: &mut Sketch, trail: [At; 4], centre: At) {
	let reach = CLEAR + SMEAR_EDGE + STAB_WIDTH;
	let tip = kept_out(trail[0], centre, reach);
	let (dx, dy) = (trail[3].0 - tip.0, trail[3].1 - tip.1);
	let length = dx.hypot(dy);
	if length < 1.5 {
		return;
	}
	let Some(path) = STAB_SHARES.into_iter().find_map(|share| {
		let share = share * STAB_LENGTH.min(length) / length;
		let tail = kept_out((tip.0 + dx * share, tip.1 + dy * share), centre, reach);
		bowed(tip, tail, centre, reach)
	}) else {
		return;
	};
	// One only just begun is a sliver, not a blob.
	let widest = STAB_WIDTH.min(length / 7.0);
	let width = |step: usize| {
		let t = step as f64 / STAB_STEPS as f64;
		widest * (PI * t.powf(0.6)).sin().max(0.0)
	};
	let mut near = Vec::with_capacity(path.len() * 2);
	let mut far = Vec::with_capacity(path.len());
	for (step, at) in path.iter().enumerate() {
		let from = path[step.saturating_sub(1)];
		let to = path[(step + 1).min(STAB_STEPS)];
		let (dx, dy) = (to.0 - from.0, to.1 - from.1);
		let run = dx.hypot(dy).max(1.0e-9);
		let aside = (-dy / run * width(step), dx / run * width(step));
		near.push((at.0 + aside.0, at.1 + aside.1));
		far.push((at.0 - aside.0, at.1 - aside.1));
	}
	near.extend(far.into_iter().rev());
	let mut commands = Vec::with_capacity(near.len() + 1);
	outline(&mut commands, &near);
	sketch.push_commands(
		commands,
		Some(colour(ink::KEY, 1.0)),
		Some((colour(ink::PAPER, 1.0), SMEAR_EDGE)),
	);
}

/// The curve from `tip` to `tail`, bowed as little as keeps it `reach` from
/// `centre`, if [`STAB_BOWS`] has enough.
fn bowed(tip: At, tail: At, centre: At, reach: f64) -> Option<Vec<At>> {
	let middle = (tip.0.midpoint(tail.0), tip.1.midpoint(tail.1));
	let (x, y) = (middle.0 - centre.0, middle.1 - centre.1);
	let far = x.hypot(y);
	// Away from the sight, or, through its middle, below it.
	let out = if far < 1.0 {
		(0.0, 1.0)
	} else {
		(x / far, y / far)
	};
	STAB_BOWS
		.into_iter()
		.map(|bow| {
			let control = (middle.0 + out.0 * bow, middle.1 + out.1 * bow);
			(0..=STAB_STEPS)
				.map(|step| {
					let t = step as f64 / STAB_STEPS as f64;
					let at = |from: f64, by: f64, to: f64| {
						(1.0 - t) * (1.0 - t) * from + 2.0 * t * (1.0 - t) * by + t * t * to
					};
					(at(tip.0, control.0, tail.0), at(tip.1, control.1, tail.1))
				})
				.collect::<Vec<At>>()
		})
		.find(|path| {
			path.iter()
				.all(|at| (at.0 - centre.0).hypot(at.1 - centre.1) >= reach - 0.5)
		})
}

/// The star a stab strikes in: jagged, longest along the thrust, in the
/// reaper's `spot` and edged in key.
fn strike(sketch: &mut Sketch, stab: &Stab, centre: At, spot: Rgb) {
	let mut random = SeededRandom::new(stab.seed);
	let heading = stab.heading.1.atan2(stab.heading.0);
	let step = PI / STRIKE_TIPS as f64;
	let corners: Vec<At> = (0..STRIKE_TIPS * 2)
		.map(|corner| {
			let angle = heading + corner as f64 * step;
			let (angle, radius) = if corner % 2 == 0 {
				let along = (angle - heading).cos().abs();
				let reach = STRIKE_OUTER.0 + (STRIKE_OUTER.1 - STRIKE_OUTER.0) * along;
				let jag = random.next_range(0.75, 1.1);
				(angle + random.next_range(-0.12, 0.12), reach * jag)
			} else {
				(angle, STRIKE_INNER)
			};
			clear_of(
				(
					stab.tip.0 + radius * angle.cos(),
					stab.tip.1 + radius * angle.sin(),
				),
				centre,
			)
		})
		.collect();
	let mut commands = Vec::with_capacity(corners.len() + 1);
	outline(&mut commands, &corners);
	sketch.push_commands(
		commands,
		Some(colour(spot, 1.0)),
		Some((colour(ink::KEY, 1.0), STRIKE_EDGE)),
	);
}

/// The lines of a stab's speed, along the blade to either side of it, back
/// past the hand. One that would cross the clear circle is left out.
fn speed_lines(sketch: &mut Sketch, stab: &Stab, centre: At) {
	let mut random = SeededRandom::new(stab.seed);
	let heading = stab.heading;
	let across = (-heading.1, heading.0);
	let mut commands = Vec::with_capacity(LINES * 2);
	for line in 0..LINES {
		let side = if line % 2 == 0 { 1.0 } else { -1.0 };
		let aside = side * random.next_range(LINE_ASIDE.0, LINE_ASIDE.1);
		let length = random.next_range(LINE_LENGTH.0, LINE_LENGTH.1);
		let back = random.next_range(10.0, 110.0);
		let end = (
			stab.tip.0 + across.0 * aside - heading.0 * back,
			stab.tip.1 + across.1 * aside - heading.1 * back,
		);
		let start = (end.0 - heading.0 * length, end.1 - heading.1 * length);
		if nearest(start, end, centre) >= CLEAR + LINE_KEY / 2.0 {
			commands.push(PathCommand::MoveTo(point(start)));
			commands.push(PathCommand::LineTo(point(end)));
		}
	}
	struck_lines(sketch, &commands);
}

/// The ring of a crane slammed shut: short lines out from the drum, at
/// `at`, turned by `seed`. One that would cross the clear circle round
/// `centre` is left out.
fn clack(sketch: &mut Sketch, at: At, seed: i64, centre: At) {
	let turn = SeededRandom::new(seed).next_range(0.0, TAU / CLACK_LINES as f64);
	let mut commands = Vec::with_capacity(CLACK_LINES * 2);
	for line in 0..CLACK_LINES {
		let angle = turn + line as f64 * TAU / CLACK_LINES as f64;
		let reach = |out: f64| (at.0 + out * angle.cos(), at.1 + out * angle.sin());
		let (start, end) = (reach(CLACK_REACH.0), reach(CLACK_REACH.1));
		if nearest(start, end, centre) >= CLEAR + LINE_KEY / 2.0 {
			commands.push(PathCommand::MoveTo(point(start)));
			commands.push(PathCommand::LineTo(point(end)));
		}
	}
	struck_lines(sketch, &commands);
}

/// Lines in paper on a wider key, if there are any.
fn struck_lines(sketch: &mut Sketch, commands: &[PathCommand]) {
	if commands.is_empty() {
		return;
	}
	for (tint, width) in [(ink::KEY, LINE_KEY), (ink::PAPER, LINE_PAPER)] {
		sketch.push_commands(commands.to_vec(), None, Some((colour(tint, 1.0), width)));
	}
}

/// How near the line from `start` to `end` comes to `to`.
fn nearest(start: At, end: At, to: At) -> f64 {
	let (dx, dy) = (end.0 - start.0, end.1 - start.1);
	let along = ((to.0 - start.0) * dx + (to.1 - start.1) * dy) / (dx * dx + dy * dy).max(1.0e-9);
	let along = along.clamp(0.0, 1.0);
	(start.0 + dx * along - to.0).hypot(start.1 + dy * along - to.1)
}

/// The smear of the pistol's kick: a ribbon from the muzzle, `trail[0]`,
/// back through where it was the three frames before, its widths spaced
/// evenly along it, filled key and edged in paper, kept out of the sight's
/// clear circle round `centre`. A muzzle that has not moved leaves none.
pub fn smear(sketch: &mut Sketch, trail: [At; 4], centre: At) {
	let (dx, dy) = (trail[0].0 - trail[3].0, trail[0].1 - trail[3].1);
	let length = dx.hypot(dy);
	if length < 1.5 {
		return;
	}
	let trail = spaced(trail);
	let across = (-dy / length, dx / length);
	let side = |sign: f64| {
		trail
			.iter()
			.zip(SMEAR_WIDTHS)
			.map(move |(at, width)| {
				clear_of(
					(
						at.0 + across.0 * width * sign,
						at.1 + across.1 * width * sign,
					),
					centre,
				)
			})
			.collect::<Vec<At>>()
	};
	let mut corners = side(1.0);
	corners.extend(side(-1.0).into_iter().rev());
	let mut commands = Vec::with_capacity(corners.len() + 1);
	outline(&mut commands, &corners);
	sketch.push_commands(
		commands,
		Some(colour(ink::KEY, 1.0)),
		Some((colour(ink::PAPER, 1.0), SMEAR_EDGE)),
	);
}

/// `trail`, its two middle points moved along it so that all four stand
/// evenly spaced by length, its ends kept. A kick that snaps on its own
/// frame leaves the three frames before at one place, where the ribbon
/// would end in a block three widths deep; spaced, it tapers to its tail.
fn spaced(trail: [At; 4]) -> [At; 4] {
	let lengths = [0, 1, 2].map(|from| {
		let to = from + 1;
		(trail[to].0 - trail[from].0).hypot(trail[to].1 - trail[from].1)
	});
	let total: f64 = lengths.iter().sum();
	let mut spaced = trail;
	for (index, point) in spaced.iter_mut().enumerate().take(3).skip(1) {
		let mut left = total * index as f64 / 3.0;
		for (from, length) in lengths.iter().enumerate() {
			if left <= *length || from == 2 {
				let part = if *length > 0.0 {
					(left / length).min(1.0)
				} else {
					0.0
				};
				let (start, end) = (trail[from], trail[from + 1]);
				*point = (
					start.0 + (end.0 - start.0) * part,
					start.1 + (end.1 - start.1) * part,
				);
				break;
			}
			left -= length;
		}
	}
	spaced
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_first_frame_after_an_event_is_its_frame_zero() {
		assert_eq!(frames_since(100.0, 100), -1, "not heard yet");
		assert_eq!(frames_since(101.0, 100), 0);
		assert_eq!(frames_since(101.5, 100), 0, "a second frame at 120 Hz");
		assert_eq!(frames_since(102.0, 100), 1);
		// A clock that shows its ticks a rounding short still counts them.
		assert_eq!(frames_since(101.999_999_9, 100), 1);
	}

	#[test]
	fn the_burst_and_the_smear_keep_to_the_bibles_frames() {
		let burst: Vec<i64> = (-2..10).filter(|frame| burst_shows(*frame, true)).collect();
		assert_eq!(burst, [0, 1], "f0–f1");
		let smear: Vec<i64> = (-2..10).filter(|frame| smear_shows(*frame, true)).collect();
		assert_eq!(smear, [0], "one frame");
		// With less motion: a burst of one frame, and no smear.
		let burst: Vec<i64> = (-2..10)
			.filter(|frame| burst_shows(*frame, false))
			.collect();
		assert_eq!(burst, [0]);
		assert!((-2..10).all(|frame| !smear_shows(frame, false)));
	}

	#[test]
	fn the_burst_is_one_path_and_the_smear_stays_out_of_the_sights_circle() {
		let mut sketch = Sketch::default();
		burst(&mut sketch, (230.0, 560.0), 9, ink::LANTERN);
		assert_eq!(sketch.into_paths().len(), 1);
		let mut sketch = Sketch::default();
		let centre = (195.0, 422.0);
		smear(
			&mut sketch,
			[
				(200.0, 470.0),
				(205.0, 500.0),
				(210.0, 530.0),
				(215.0, 560.0),
			],
			centre,
		);
		assert_eq!(sketch.into_paths().len(), 1);
		for at in [(200.0, 470.0), (195.0, 430.0), (195.0, 422.0)] {
			let kept = clear_of(at, centre);
			assert!((kept.0 - centre.0).hypot(kept.1 - centre.1) >= CLEAR - 1.0e-9);
		}
		let mut still = Sketch::default();
		smear(&mut still, [(230.0, 560.0); 4], centre);
		assert!(
			still.is_empty(),
			"a muzzle that has not moved leaves no smear"
		);
	}

	#[test]
	fn a_stabs_marks_keep_to_the_bibles_frames() {
		let shown = |shows: fn(i64, bool) -> bool, lively| {
			(-2..12)
				.filter(|frame| shows(*frame, lively))
				.collect::<Vec<i64>>()
		};
		assert_eq!(shown(stab_shows, true), [0, 1], "two frames");
		assert_eq!(shown(strike_shows, true), [1, 2, 3], "from its contact");
		// With less motion: the star for one frame, and no smear or lines.
		assert_eq!(shown(stab_shows, false), [] as [i64; 0]);
		assert_eq!(shown(strike_shows, false), [1]);
		assert!((-2..99).all(|frame| !clack_shows(frame, 73, false)));
		let clack: Vec<i64> = (0..99)
			.filter(|frame| clack_shows(*frame, 73, true))
			.collect();
		assert_eq!(clack, [73, 74]);
	}

	#[test]
	fn a_stabs_marks_stay_out_of_the_sights_circle_wherever_it_is_driven() {
		let centre = (195.0, 422.0);
		let mut random = SeededRandom::new(7);
		for seed in 0..200 {
			let mut place = || {
				(
					random.next_range(0.0, 390.0),
					random.next_range(150.0, 844.0),
				)
			};
			let trail = [place(), place(), place(), place()];
			let angle = f64::from(seed as i32);
			let stab = Stab {
				tip: trail[0],
				heading: (angle.cos(), angle.sin()),
				seed,
				trail: Some(trail),
				struck: true,
			};
			let mut sketch = Sketch::default();
			drive(&mut sketch, &stab, centre, ink::LANTERN);
			assert!(!sketch.is_empty());
			for path in sketch.into_paths() {
				let mut from = centre;
				for command in path.data().commands() {
					if let PathCommand::MoveTo(at) | PathCommand::LineTo(at) = command {
						let at = (f64::from(at.x), f64::from(at.y));
						let distance = (at.0 - centre.0).hypot(at.1 - centre.1);
						assert!(
							distance >= CLEAR - 0.6,
							"{stab:?} prints {distance} pt from the sight, at {at:?} after {from:?}"
						);
						from = at;
					}
				}
			}
		}
	}

	#[test]
	fn a_kick_that_snaps_on_its_frame_still_leaves_a_tapered_smear() {
		// The whole kick is on the shot's own frame, so the three frames
		// before left the muzzle at rest, all at one place.
		let mut sketch = Sketch::default();
		smear(
			&mut sketch,
			[
				(230.0, 520.0),
				(230.0, 565.0),
				(230.0, 565.0),
				(230.0, 565.0),
			],
			(195.0, 422.0),
		);
		let paths = sketch.into_paths();
		let corners: Vec<(f32, f32)> = paths[0]
			.data()
			.commands()
			.iter()
			.filter_map(|command| {
				match command {
					PathCommand::MoveTo(at) | PathCommand::LineTo(at) => Some((at.x, at.y)),
					_ => None,
				}
			})
			.collect();
		// One side, from the muzzle to the tail: each corner further down the
		// kick and nearer its middle, so the ribbon tapers to its tail rather
		// than ending in a block of three widths at the rest.
		let side = &corners[..4];
		for pair in side.windows(2) {
			assert!(
				pair[1].1 > pair[0].1 + 10.0 && pair[1].0 < pair[0].0,
				"{side:?}"
			);
		}
	}
}
