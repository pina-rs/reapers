//! The room a hunt is drawn in where there is no camera to look through: a
//! printed place rather than a dark screen. A floor under a horizon the view
//! finds wherever it is pointed, stones and bare trees standing round the
//! whole of it, the floor's hatch, a moon in its sky, and drifting specks.
//!
//! Everything in it is fixed in the hunt's space, so it slides across the
//! screen as the view turns: that is what tells the player they are turning
//! at all. It stays in the darks, vigil, scrim and key, so a husk and the
//! paper slips over it always read; its few specks are its only paper. It is
//! a handful of flat paths with no texture and no pass of its own, and a
//! still view always draws the same picture.

use std::f64::consts::PI;
use std::f64::consts::TAU;
use std::sync::LazyLock;

use leptoskit::native::vector::PathCommand;
use leptoskit::native::vector::Point;
use reapers_rules::SeededRandom;
use reapers_rules::Vec3;

use super::overlay::Lens;
use super::overlay::Sketch;
use super::overlay::colour;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::SCRIM;

/// How high the eye stands over the drawn floor, in metres.
const EYE: f64 = 1.5;
/// How many things stand round the room, and how far below the horizon the
/// nearest and furthest of them meet the floor, in radians.
const STANDING: usize = 42;
const FEET: (f64, f64) = (0.035, 0.015);
/// The radii of the floor's hatch, in metres, and how many strokes each
/// holds.
const FLOOR: [(f64, usize); 5] = [(1.3, 16), (2.2, 24), (3.6, 30), (6.0, 34), (11.0, 40)];
/// How high each band of mist and cloud hangs, in radians, and how many strokes it
/// holds: up to the point over the player's head.
const CLOUD: [(f64, usize); 10] = [
	(0.028, 34),
	(0.06, 30),
	(0.105, 26),
	(0.24, 18),
	(0.46, 18),
	(0.72, 16),
	(0.98, 12),
	(1.2, 10),
	(1.36, 8),
	(1.48, 5),
];
/// The two rings of the circle the reaper stands in, as radii in metres and
/// how many strokes each is drawn in, and how many marks stand between them.
const CIRCLE: [(f64, u32); 2] = [(0.5, 18), (0.74, 24)];
const CIRCLE_MARKS: u32 = 13;
/// The moon: where it hangs, as a yaw and a pitch, and its radius.
const MOON: (f64, f64, f64) = (-0.13, 0.3, 0.1);
/// The specks' sizes, in points, and how strongly each is printed.
const SPECKS: [(f64, f64); 2] = [(0.8, 0.28), (1.5, 0.5)];
const SPECK_COUNT: usize = 80;
/// How heavy the room's line is, and its second, finer pass.
const LINE: f64 = 2.0;
const FINE: f64 = 1.1;

/// Directions joined into a line, or, filled, into a shape.
type Run = Vec<Vec3>;

/// The room, as directions from the eye.
struct Room {
	/// Stones and slabs: shapes filled and lined.
	stones: Vec<Run>,
	/// The bare trees' trunks and branches, and the grass: lines.
	strokes: Vec<Run>,
	/// The floor's hatch.
	hatch: Vec<Run>,
	/// The shading on the stones, and the moon's: a finer line.
	shading: Vec<Run>,
	moon: Run,
	/// The mist at the horizon, the thin cloud over it and the circle on the
	/// floor: lines lighter than their ground.
	cloud: Vec<Run>,
	specks: [Vec<Vec3>; 2],
}

/// A point `across` and `up`, in radians, from a thing's foot.
fn off(yaw: f64, foot: f64, across: f64, up: f64) -> Vec3 {
	Vec3::from_angles(yaw + across, -foot + up)
}

static ROOM: LazyLock<Room> = LazyLock::new(|| {
	let mut random = SeededRandom::new(0x7E11);
	let mut room = Room {
		stones: Vec::new(),
		strokes: Vec::new(),
		hatch: Vec::new(),
		shading: Vec::new(),
		moon: Vec::new(),
		cloud: Vec::new(),
		specks: [Vec::new(), Vec::new()],
	};
	for index in 0..STANDING {
		let step = TAU / STANDING as f64;
		let yaw = -PI + step * (index as f64 + random.next_range(0.15, 0.85));
		let foot = random.next_range(FEET.1, FEET.0);
		let size = random.next_range(0.75, 1.3);
		match index % 5 {
			0 | 2 => stone(&mut room, &mut random, yaw, foot, size),
			1 => tree(&mut room, &mut random, yaw, foot, size),
			3 => obelisk(&mut room, &mut random, yaw, foot, size),
			_ => grass(&mut room, &mut random, yaw, foot),
		}
	}
	for (radius, count) in FLOOR {
		let pitch = -(EYE / radius).atan();
		for index in 0..count {
			let span = TAU / count as f64;
			let yaw = span * (index as f64 + random.next_range(0.0, 0.5));
			let long = span * random.next_range(0.25, 0.6);
			let sag = random.next_range(-0.006, 0.006);
			room.hatch.push(
				[(0.0, 0.0), (0.5, sag), (1.0, 0.0)]
					.into_iter()
					.map(|(t, bow)| Vec3::from_angles(yaw + long * t, pitch + bow))
					.collect(),
			);
		}
	}
	for (pitch, count) in CLOUD {
		for index in 0..count {
			let span = TAU / count as f64;
			let yaw = span * (index as f64 + random.next_range(0.0, 0.6));
			let long = span * random.next_range(0.2, 0.55);
			let drift = random.next_range(-0.15, 0.15) * pitch.min(0.2);
			let bow = random.next_range(0.04, 0.1) * pitch.min(0.14);
			room.cloud.push(
				[(0.0, 0.0), (0.5, bow), (1.0, 0.0)]
					.into_iter()
					.map(|(t, lift)| Vec3::from_angles(yaw + long * t, pitch + drift + lift))
					.collect(),
			);
		}
	}
	// The circle the reaper stands in, seen by looking down: two rings of
	// short strokes, and marks between them.
	for (radius, count) in CIRCLE {
		let pitch = -(EYE / radius).atan();
		for index in 0..count {
			let span = TAU / f64::from(count);
			let yaw = span * (f64::from(index) + random.next_range(0.0, 0.1));
			let long = span * random.next_range(0.7, 0.86);
			room.cloud.push(
				[0.0, 0.5, 1.0]
					.map(|t| Vec3::from_angles(yaw + long * t, pitch))
					.to_vec(),
			);
		}
	}
	let [(inner, _), (outer, _)] = CIRCLE;
	for mark in 0..CIRCLE_MARKS {
		let yaw = TAU * (f64::from(mark) + random.next_range(0.2, 0.8)) / f64::from(CIRCLE_MARKS);
		let at = |share: f64, turn: f64| {
			let radius = inner + (outer - inner) * share;
			Vec3::from_angles(yaw + turn, -(EYE / radius).atan())
		};
		room.cloud.push(vec![at(0.2, 0.0), at(0.8, 0.0)]);
		let side = if mark % 2 == 0 { 0.07 } else { -0.07 };
		room.cloud.push(vec![at(0.5, 0.0), at(0.75, side)]);
	}
	let (yaw, pitch, radius) = MOON;
	for step in 0..36 {
		let angle = TAU * f64::from(step) / 36.0;
		let wobble = radius * random.next_range(0.985, 1.015);
		room.moon.push(off(
			yaw,
			-pitch,
			wobble * angle.cos() / pitch.cos(),
			wobble * angle.sin(),
		));
	}
	// The moon's shade: hatch down its left, at the bible's 60°.
	for step in 1..9 {
		let t = -1.0 + f64::from(step) * 0.16;
		let reach = (1.0 - t * t).sqrt() * 0.92;
		let (along, across) = (60_f64.to_radians(), 150_f64.to_radians());
		let at = |share: f64| {
			let x = -t * across.cos() * radius + share * radius * along.cos();
			let y = -t * across.sin() * radius + share * radius * along.sin();
			off(yaw, -pitch, x / pitch.cos(), y)
		};
		room.shading.push(vec![
			at(-reach),
			at(-reach + reach * 2.0 * (0.75 + 0.2 * t)),
		]);
	}
	for index in 0..SPECK_COUNT {
		let yaw = random.next_range(-PI, PI);
		let pitch = random.next_range(-0.3, 0.95).asin();
		room.specks[usize::from(index % 4 == 0)].push(Vec3::from_angles(yaw, pitch));
	}
	room
});

/// A headstone leaning a little, round-shouldered, hatched down one side.
fn stone(room: &mut Room, random: &mut SeededRandom, yaw: f64, foot: f64, size: f64) {
	let (half, tall) = (0.045 * size, 0.135 * size);
	let lean = random.next_range(-0.14, 0.14);
	let at = |x: f64, y: f64| off(yaw, foot, x + lean * y, y);
	let mut shape = vec![at(-half, 0.0), at(-half, tall * 0.68)];
	for step in 1..9 {
		let angle = PI - PI * f64::from(step) / 9.0;
		shape.push(at(
			half * angle.cos(),
			tall * (0.68 + 0.32 * angle.sin()) * random.next_range(0.985, 1.015),
		));
	}
	shape.extend([at(half, tall * 0.68), at(half * 1.03, 0.0)]);
	room.stones.push(shape);
	for line in 0..4 {
		let x = half * (0.9 - 0.3 * f64::from(line));
		let top = tall * (0.62 - 0.1 * f64::from(line)) * random.next_range(0.85, 1.0);
		room.shading
			.push(vec![at(x, tall * 0.06), at(x - half * 0.16, top)]);
	}
}

/// A slender broken column.
fn obelisk(room: &mut Room, random: &mut SeededRandom, yaw: f64, foot: f64, size: f64) {
	let (half, tall) = (0.026 * size, 0.21 * size);
	let lean = random.next_range(-0.08, 0.08);
	let at = |x: f64, y: f64| off(yaw, foot, x + lean * y, y);
	room.stones.push(vec![
		at(-half * 1.9, 0.0),
		at(-half * 1.8, tall * 0.09),
		at(-half, tall * 0.1),
		at(-half * 0.75, tall * 0.94),
		at(0.0, tall * 0.88),
		at(half * 0.35, tall),
		at(half * 0.75, tall * 0.9),
		at(half, tall * 0.1),
		at(half * 1.8, tall * 0.09),
		at(half * 1.9, 0.0),
	]);
	for line in 0..3 {
		let x = half * (0.8 - 0.4 * f64::from(line));
		room.shading.push(vec![
			at(x, tall * 0.14),
			at(x * 0.8, tall * random.next_range(0.5, 0.8)),
		]);
	}
}

/// A bare tree: a trunk, and branches that fork once.
fn tree(room: &mut Room, random: &mut SeededRandom, yaw: f64, foot: f64, size: f64) {
	let tall = 0.34 * size;
	let lean = random.next_range(-0.06, 0.06);
	let at = |x: f64, y: f64| off(yaw, foot, x + lean * y, y);
	let root = 0.016 * size;
	room.stones.push(vec![
		at(-root * 1.6, 0.0),
		at(-root * 0.7, tall * 0.2),
		at(-root * 0.5, tall * 0.55),
		at(0.0, tall),
		at(root * 0.4, tall * 0.5),
		at(root * 0.8, tall * 0.18),
		at(root * 1.8, 0.0),
	]);
	for branch in 0..5 {
		let side = if branch % 2 == 0 { 1.0 } else { -1.0 };
		let from = tall * (0.36 + 0.12 * f64::from(branch));
		let reach = tall * random.next_range(0.18, 0.34);
		let elbow = (side * reach * 0.55, from + reach * 0.32);
		let tip = (side * reach, from + reach * random.next_range(0.55, 0.95));
		room.strokes
			.push(vec![at(0.0, from), at(elbow.0, elbow.1), at(tip.0, tip.1)]);
		room.strokes.push(vec![
			at(elbow.0, elbow.1),
			at(
				side * reach * random.next_range(0.75, 1.05),
				from + reach * 0.3,
			),
		]);
	}
}

/// A tuft of dry grass.
fn grass(room: &mut Room, random: &mut SeededRandom, yaw: f64, foot: f64) {
	for blade in 0..7 {
		let x = 0.011 * (f64::from(blade) - 3.0);
		let tall = random.next_range(0.018, 0.045);
		room.strokes
			.push(vec![off(yaw, foot, x, 0.0), off(yaw, foot, x * 1.7, tall)]);
	}
}

/// Adds `run` to `commands` where any of it can be seen. A shape is drawn
/// whole or not at all: one that runs behind the player is off the screen.
fn add(commands: &mut Vec<PathCommand>, lens: &Lens, run: &[Vec3], closed: bool) {
	let mut points = Vec::with_capacity(run.len());
	for &direction in run {
		let Some(point) = lens.place(direction) else {
			return;
		};
		points.push(point);
	}
	let seen = |value: fn(&(f64, f64)) -> f64, far: f64| {
		points.iter().any(|point| value(point) >= -10.0)
			&& points.iter().any(|point| value(point) <= far + 10.0)
	};
	if !seen(|point| point.0, lens.width) || !seen(|point| point.1, lens.height) {
		return;
	}
	for (index, (x, y)) in points.into_iter().enumerate() {
		let point = Point::new(x.round() as f32, y.round() as f32);
		commands.push(if index == 0 {
			PathCommand::MoveTo(point)
		} else {
			PathCommand::LineTo(point)
		});
	}
	if closed {
		commands.push(PathCommand::Close);
	}
}

fn gather(lens: &Lens, runs: &[Run], closed: bool) -> Vec<PathCommand> {
	let mut commands = Vec::with_capacity(96);
	for run in runs {
		add(&mut commands, lens, run, closed);
	}
	commands
}

/// A point of the screen.
type OnScreen = (f64, f64);

/// The part of the screen under the horizon, as a shape, and the two points
/// where the horizon crosses the screen's edge.
///
/// A level direction projects to a straight line on the screen however the
/// phone is held, so the floor is the screen cut by one line: all of it when
/// the view looks down at the floor, and none of it looking up.
fn floor(lens: &Lens) -> (Vec<OnScreen>, Vec<OnScreen>) {
	let pose = lens.pose;
	let half_height = (lens.fov / 2.0).tan();
	let half_width = half_height * lens.width / lens.height;
	// How far over the horizon the direction through a point looks.
	let over = |(x, y): (f64, f64)| {
		pose.forward.y
			+ (x / lens.width * 2.0 - 1.0) * half_width * pose.right.y
			+ (1.0 - y / lens.height * 2.0) * half_height * pose.up.y
	};
	// A little past the edges, so the horizon's line has no ends on screen.
	let (left, top) = (-8.0, -8.0);
	let (right, bottom) = (lens.width + 8.0, lens.height + 8.0);
	let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
	let mut under = Vec::with_capacity(6);
	let mut edge = Vec::with_capacity(2);
	for (index, &from) in corners.iter().enumerate() {
		let to = corners[(index + 1) % corners.len()];
		let (a, b) = (over(from), over(to));
		if a < 0.0 {
			under.push(from);
		}
		if (a < 0.0) != (b < 0.0) {
			let t = a / (a - b);
			let cross = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
			under.push(cross);
			edge.push(cross);
		}
	}
	(under, edge)
}

/// The horizon's line, drawn by hand: short pulls that wander off it by the
/// same little amounts every time, and lift where they join.
fn horizon(sketch: &mut Sketch, edge: &[OnScreen]) {
	const PULLS: usize = 7;
	let &[from, to] = edge else {
		return;
	};
	for (pass, width) in [(0_u32, LINE), (1, FINE)] {
		let mut random = SeededRandom::new(0x40_21 + i64::from(pass));
		let mut commands = Vec::with_capacity(PULLS * 2);
		for pull in 0..PULLS {
			let mut at = |t: f64, lift: f64| {
				let t = t / PULLS as f64;
				let wander = random.next_range(-lift, lift);
				Point::new(
					(from.0 + (to.0 - from.0) * t).round() as f32,
					(from.1 + (to.1 - from.1) * t + wander + f64::from(pass) * 2.5) as f32,
				)
			};
			commands.push(PathCommand::MoveTo(at(pull as f64 + 0.02, 0.8)));
			commands.push(PathCommand::LineTo(at(pull as f64 + 0.94, 1.1)));
		}
		sketch.push_commands(commands, None, Some((colour(KEY, 1.0), width)));
	}
}

/// Draws the room, over the vigil ground the frame is filled with.
pub fn room(sketch: &mut Sketch, lens: &Lens) {
	let room = &*ROOM;
	let (under, edge) = floor(lens);
	sketch.patch(&under, colour(SCRIM, 1.0));
	sketch.push_commands(
		gather(lens, &room.cloud, false),
		None,
		Some((colour(RAISED, 1.0), LINE)),
	);
	let moon = gather(lens, std::slice::from_ref(&room.moon), true);
	sketch.push_commands(
		moon,
		Some(colour(RAISED, 1.0)),
		Some((colour(KEY, 1.0), LINE)),
	);
	for (specks, (size, strength)) in room.specks.iter().zip(SPECKS) {
		let centres = specks.iter().filter_map(|&speck| {
			lens.place(speck)
				.filter(|(x, y)| (0.0..=lens.width).contains(x) && (0.0..=lens.height).contains(y))
		});
		sketch.dots(centres, size, colour(PAPER, strength));
	}
	sketch.push_commands(
		gather(lens, &room.hatch, false),
		None,
		Some((colour(KEY, 1.0), LINE)),
	);
	horizon(sketch, &edge);
	sketch.push_commands(
		gather(lens, &room.stones, true),
		Some(colour(SCRIM, 1.0)),
		Some((colour(KEY, 1.0), LINE)),
	);
	sketch.push_commands(
		gather(lens, &room.strokes, false),
		None,
		Some((colour(KEY, 1.0), LINE)),
	);
	sketch.push_commands(
		gather(lens, &room.shading, false),
		None,
		Some((colour(KEY, 1.0), FINE)),
	);
}

#[cfg(test)]
mod tests {
	use reapers_world::ArPose;

	use super::*;

	fn lens(yaw: f64, pitch: f64) -> Lens {
		Lens {
			width: 390.0,
			height: 844.0,
			pose: ArPose::looking(Vec3::from_angles(yaw, pitch), 0.0),
			fov: super::super::arena::HUNT_FOV,
			eye: Vec3::ZERO,
		}
	}

	fn drawn(lens: &Lens) -> Vec<leptoskit::prelude::VectorPath> {
		let mut sketch = Sketch::default();
		room(&mut sketch, lens);
		sketch.into_paths()
	}

	/// Every way the phone can point shows a place: the room is never a bare
	/// screen, level, straight up at its sky or down at its floor, and it is
	/// the same handful of flat paths each time.
	#[test]
	fn the_room_is_drawn_whichever_way_the_phone_points() {
		for step in 0..24 {
			let yaw = TAU * f64::from(step) / 24.0;
			for pitch in [-1.5, -0.9, -0.4, 0.0, 0.4, 0.9, 1.5] {
				let lens = lens(yaw, pitch);
				let paths = drawn(&lens);
				assert!(paths.len() <= 11, "{} paths", paths.len());
				let commands: usize = paths.iter().map(|path| path.data().commands().len()).sum();
				assert!(
					(12..700).contains(&commands),
					"yaw {yaw:.2} pitch {pitch}: {commands} commands"
				);
				assert_eq!(paths, drawn(&lens), "a still view is a still picture");
			}
		}
	}

	#[test]
	fn the_floor_is_under_the_horizon_however_the_phone_is_held() {
		let (under, edge) = floor(&lens(0.7, 0.0));
		assert_eq!(edge.len(), 2);
		assert!(edge.iter().all(|point| (point.1 - 422.0).abs() < 1.0e-6));
		assert!(under.iter().all(|point| point.1 >= 422.0 - 1.0e-6));
		assert!(floor(&lens(0.0, 1.4)).0.is_empty(), "all sky");
		assert_eq!(floor(&lens(0.0, -1.4)).1.len(), 0, "all floor");
		// Rolled a quarter turn, the floor is one side of the screen.
		let mut rolled = lens(0.0, 0.0);
		(rolled.pose.right, rolled.pose.up) = (rolled.pose.up, rolled.pose.right * -1.0);
		let (_, edge) = floor(&rolled);
		assert!(edge.iter().all(|point| (point.0 - 195.0).abs() < 1.0e-6));
	}

	/// Nothing in the room is see-through: a stroke laid over another keeps
	/// its ink, and no band of grey stands where nothing was drawn. Only the
	/// specks are thinned, and they are dots.
	#[test]
	fn the_room_is_printed_in_flat_darks() {
		for path in drawn(&lens(MOON.0, 0.2)) {
			let stroke = path.stroke_style();
			if let Some(stroke) = stroke {
				assert!(
					[KEY, RAISED]
						.map(|ink| colour(ink, 1.0))
						.contains(&stroke.color())
				);
				assert!(stroke.width() <= LINE as f32);
			}
			if let Some(fill) = path.fill_color() {
				let specks = SPECKS.map(|(_, strength)| colour(PAPER, strength));
				assert!(
					[colour(SCRIM, 1.0), colour(RAISED, 1.0)].contains(&fill)
						|| specks.contains(&fill),
					"{fill:?}"
				);
			}
		}
	}
}
