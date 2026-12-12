//! The room's grid drawn over the fight (`REAPERS_ROOM_OVERLAY`): the
//! surfaces a husk can stand on, outlined at their own heights and
//! coloured by level, the part of each a body fits on, the leaps between
//! them as the arcs a husk's feet would follow, and the places it picks to
//! perch, peek, hide and stand in the open. It is how a real desk is
//! checked to have become a surface on the phone.
//!
//! It is worked out once, when the fight begins, from the same
//! [`RoomNav`] the hunt's husk walks; each render only places the points
//! the view can see on the screen, as a handful of paths: one for every pen
//! and colour, so that a room of a thousand spots costs a frame no more
//! than a few lines. What is drawn is split into layers small enough for
//! one native node, since the guest refuses props over 64 KiB. Like the
//! drawn room, it has no words.

use std::collections::BTreeMap;

use leptoskit::native::vector::PathCommand;
use leptoskit::native::vector::Point;
use leptoskit::prelude::Color;
use reapers_rules::HuntRules;
use reapers_rules::RoomGrid;
use reapers_rules::RoomNav;
use reapers_rules::RoomSpotKind;
use reapers_rules::Vec3;
use reapers_rules::Vessel;

use crate::hunt::overlay::Lens;
use crate::hunt::overlay::Sketch;
use crate::hunt::overlay::colour;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Rgb;

/// Each level's colour, from the floor up: the floor in ash, the rest in
/// colours that stand apart from each other and from the room's own lines.
const LEVELS: [Rgb; 5] = [
	ASH,
	Rgb::from_hex(0x00F2_B84B),
	Rgb::from_hex(0x0055_D6C2),
	Rgb::from_hex(0x00E8_6FA8),
	Rgb::from_hex(0x009B_8CF2),
];
/// A leap's colour.
const LEAP: Rgb = Rgb::from_hex(0x00F4_EBD0);
/// The longest piece a line is drawn in, in metres, so that a line running
/// past the player is drawn wherever it is in front.
const PIECE: f64 = 0.4;
/// How far over a surface its outline is drawn, so it is not lost in it.
const RAISE: f64 = 0.01;
/// How many pieces a leap's arc is drawn in.
const ARC_PIECES: usize = 8;

/// How a line of the overlay is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pen {
	/// The edge of a surface.
	Surface,
	/// The edge of the part of a surface a body fits on.
	Footing,
	/// A leap's arc.
	Leap,
}

impl Pen {
	const fn alpha(self) -> f64 {
		match self {
			Self::Surface => 0.8,
			Self::Footing => 0.45,
			Self::Leap => 0.55,
		}
	}

	const fn width(self) -> f64 {
		match self {
			Self::Surface => 1.6,
			Self::Footing => 1.0,
			Self::Leap => 1.2,
		}
	}
}

/// Every line drawn with one pen in one colour, drawn as one path: the
/// points of each line in the hunt's frame, with a gap between one line
/// and the next.
#[derive(Clone, Debug, PartialEq)]
struct Stroke {
	pen: Pen,
	tint: Rgb,
	points: Vec<Option<Vec3>>,
}

/// The room's grid as a husk of one vessel reads it, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomOverlay {
	strokes: Vec<Stroke>,
	/// The spots of each colour.
	spots: Vec<(Rgb, Vec<Vec3>)>,
}

impl RoomOverlay {
	/// The overlay of `grid` for a husk of `vessel`, read as the hunt
	/// reads it.
	pub fn new(grid: RoomGrid, vessel: Vessel) -> Self {
		let profile = vessel.locomotion();
		let nav = RoomNav::for_hunt(
			grid,
			profile,
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		);
		let grid = &nav.grid;
		let floor = -f64::from(grid.eye_height_centimetres) / 100.0;
		let mut overlay = Self {
			strokes: Vec::new(),
			spots: Vec::new(),
		};
		for region in &nav.regions {
			let tint = LEVELS[usize::from(region.level_index) % LEVELS.len()];
			let height = floor + region.height_metres() + RAISE;
			let surface = overlay.stroke(Pen::Surface, tint);
			outline(grid, &region.cells, height, surface);
			let footing = overlay.stroke(Pen::Footing, tint);
			outline(grid, &region.standable_cells, height, footing);
		}
		// A leap is drawn where the feet go, half a body under its middle.
		let feet = Vec3::new(0.0, -profile.half_height(), 0.0);
		let leaps = overlay.stroke(Pen::Leap, LEAP);
		for link in &nav.links {
			let seconds = link.leap.flight_seconds();
			leaps.extend((0..=ARC_PIECES).map(|piece| {
				let at = seconds * piece as f64 / ARC_PIECES as f64;
				Some(link.leap.position_at_seconds(at) + feet)
			}));
			leaps.push(None);
		}
		for spot in &nav.spots {
			let tint = match spot.kind {
				RoomSpotKind::Perch => LEVELS[1],
				RoomSpotKind::Peek => LEVELS[2],
				RoomSpotKind::Hide => LEVELS[3],
				RoomSpotKind::Open => PAPER,
			};
			match overlay.spots.iter_mut().find(|(each, _)| *each == tint) {
				Some((_, points)) => points.push(spot.point),
				None => overlay.spots.push((tint, vec![spot.point])),
			}
		}
		overlay
	}

	/// The points of the stroke drawn with `pen` in `tint`, begun if there
	/// is none yet.
	fn stroke(&mut self, pen: Pen, tint: Rgb) -> &mut Vec<Option<Vec3>> {
		let index = self
			.strokes
			.iter()
			.position(|stroke| stroke.pen == pen && stroke.tint == tint)
			.unwrap_or_else(|| {
				self.strokes.push(Stroke {
					pen,
					tint,
					points: Vec::new(),
				});
				self.strokes.len() - 1
			});
		&mut self.strokes[index].points
	}

	/// The overlay as the layers it is drawn in, each a `Sketch` whose
	/// paths stay inside one native node's property budget: only the marks
	/// the view can see are kept, and they are cut into as many drawings as
	/// their size needs.
	pub fn layers(&self, lens: &Lens) -> Vec<Sketch> {
		let mut layers = Layers::new(lens);
		for stroke in &self.strokes {
			layers.stroke(
				&stroke.points,
				lens,
				colour(stroke.tint, stroke.pen.alpha()),
				stroke.pen.width(),
			);
		}
		for (tint, points) in &self.spots {
			layers.circles(
				points.iter().filter_map(|&point| lens.place_point(point)),
				DOT_RADIUS,
				colour(*tint, 0.9),
			);
		}
		layers.finish()
	}
}

/// The native guest refuses a node whose serialized props pass 64 KiB. A
/// layer keeps this much of its drawing, leaving the drawing's own
/// envelope and the node's classes room under the limit.
const LAYER_BYTES: usize = 48 * 1024;
/// What a path costs beyond its geometry: its data's quotes, its fill or
/// stroke, and the braces around them.
const PATH_BYTES: usize = 192;
/// How far past the view a mark is kept before it is clipped away, so a
/// line leaving the frame ends on a short coordinate rather than a far
/// one.
const CLIP_MARGIN: f64 = 16.0;
/// How wide a spot is drawn.
const DOT_RADIUS: f64 = 2.5;

/// The view's screen rectangle, with [`CLIP_MARGIN`] round it, and how many
/// bytes a coordinate clipped to it can take in a path's text.
#[derive(Clone, Copy, Debug)]
struct Bounds {
	left: f64,
	top: f64,
	right: f64,
	bottom: f64,
	/// A space, a sign and the digits a rounded coordinate may need.
	scalar: usize,
}

impl Bounds {
	/// The bounds of `lens`, wide enough for every mark the view can show.
	fn around(lens: &Lens) -> Self {
		let left = -CLIP_MARGIN;
		let top = -CLIP_MARGIN;
		let right = lens.width.max(1.0) + CLIP_MARGIN;
		let bottom = lens.height.max(1.0) + CLIP_MARGIN;
		let far = right.max(bottom).max(-left).max(-top);
		let mut digits = 1;
		let mut limit = 10.0;
		while far >= limit && digits < 9 {
			digits += 1;
			limit *= 10.0;
		}
		Self {
			left,
			top,
			right,
			bottom,
			scalar: digits + 2,
		}
	}

	/// Whether a dot of `radius` at `at` can show any part of itself in the
	/// view. The clip bounds stand [`CLIP_MARGIN`] outside it.
	fn shows(&self, at: (f64, f64), radius: f64) -> bool {
		at.0 + radius >= self.left + CLIP_MARGIN
			&& at.0 - radius <= self.right - CLIP_MARGIN
			&& at.1 + radius >= self.top + CLIP_MARGIN
			&& at.1 - radius <= self.bottom - CLIP_MARGIN
	}
}

/// The layers of one overlay, begun when their size says so.
struct Layers {
	done: Vec<Sketch>,
	current: Sketch,
	/// The geometry and paths `current` holds, by the estimate below.
	used: usize,
	bounds: Bounds,
}

impl Layers {
	fn new(lens: &Lens) -> Self {
		Self {
			done: Vec::new(),
			current: Sketch::default(),
			used: 0,
			bounds: Bounds::around(lens),
		}
	}

	fn finish(mut self) -> Vec<Sketch> {
		self.flush();
		self.done
	}

	fn flush(&mut self) {
		if !self.current.is_empty() {
			self.done.push(std::mem::take(&mut self.current));
		}
		self.used = 0;
	}

	/// The bytes a command with `points` coordinate pairs takes: its letter,
	/// each pair with a space and a sign, and the space before the next.
	fn geometry(&self, points: usize) -> usize {
		1 + points * 2 * self.bounds.scalar + usize::from(points > 0)
	}

	/// Draws one stroke's run, split wherever the next layer has to begin.
	/// The join point is repeated as the next run's move, so no gap shows.
	fn polyline(&mut self, points: &[(f64, f64)], paint: Color, width: f64) {
		if points.len() < 2 {
			return;
		}
		let mut start = 0;
		while start + 1 < points.len() {
			let line = self.geometry(1);
			let mut bytes = self.geometry(1) + line;
			let mut end = start + 1;
			while end + 1 < points.len() {
				if bytes + line + PATH_BYTES > LAYER_BYTES {
					break;
				}
				bytes += line;
				end += 1;
			}
			if self.used > 0 && self.used + bytes + PATH_BYTES > LAYER_BYTES {
				self.flush();
			}
			let mut commands = Vec::with_capacity(end - start + 1);
			commands.push(PathCommand::MoveTo(screen_point(points[start])));
			commands.extend(
				points[start + 1..=end]
					.iter()
					.map(|&point| PathCommand::LineTo(screen_point(point))),
			);
			self.push(commands, bytes, None, Some((paint, width)));
			start = end;
		}
	}

	/// Draws circles at `centres`, in paths of as many as one layer holds.
	fn circles(&mut self, centres: impl Iterator<Item = (f64, f64)>, radius: f64, paint: Color) {
		let circle = self.geometry(1) + 4 * self.geometry(3) + self.geometry(0);
		let mut commands = Vec::new();
		let mut bytes = 0;
		for at in centres {
			if !self.bounds.shows(at, radius) {
				continue;
			}
			if !commands.is_empty() && self.used + bytes + circle + PATH_BYTES > LAYER_BYTES {
				self.push(std::mem::take(&mut commands), bytes, Some(paint), None);
				bytes = 0;
			}
			Sketch::append_circle(&mut commands, at.0, at.1, radius);
			bytes += circle;
		}
		self.push(commands, bytes, Some(paint), None);
	}

	fn push(
		&mut self,
		commands: Vec<PathCommand>,
		bytes: usize,
		fill: Option<Color>,
		stroke: Option<(Color, f64)>,
	) {
		if commands.is_empty() {
			return;
		}
		let bytes = bytes + PATH_BYTES;
		if self.used > 0 && self.used + bytes > LAYER_BYTES {
			self.flush();
		}
		self.used += bytes;
		self.current.push_commands(commands, fill, stroke);
	}

	/// Draws a stroke's points, keeping the marks the view shows and the
	/// runs between them, and starting a new run where the line leaves the
	/// frame.
	fn stroke(&mut self, points: &[Option<Vec3>], lens: &Lens, paint: Color, width: f64) {
		let mut run: Vec<(f64, f64)> = Vec::new();
		let mut previous: Option<(f64, f64)> = None;
		for point in points {
			let Some(at) = point.and_then(|point| lens.place_point(point)) else {
				self.flush_run(&mut run, paint, width);
				previous = None;
				continue;
			};
			if let Some(from) = previous {
				match clip_line(&self.bounds, from, at) {
					Some((from, to)) => {
						push_screen(&mut run, from);
						push_screen(&mut run, to);
					}
					None => self.flush_run(&mut run, paint, width),
				}
			}
			previous = Some(at);
		}
		self.flush_run(&mut run, paint, width);
	}

	fn flush_run(&mut self, run: &mut Vec<(f64, f64)>, paint: Color, width: f64) {
		if run.len() >= 2 {
			self.polyline(run, paint, width);
		}
		run.clear();
	}
}

/// A projected point rounded to the whole screen unit a path is written in.
fn screen_point((x, y): (f64, f64)) -> Point {
	Point::new(pixel(x), pixel(y))
}

fn pixel(value: f64) -> f32 {
	value.round() as f32
}

/// Adds `at` to `run` unless it rounds to the point already there.
#[allow(
	clippy::float_cmp,
	reason = "both coordinates are rounded to whole units first"
)]
fn push_screen(run: &mut Vec<(f64, f64)>, at: (f64, f64)) {
	let same = run
		.last()
		.is_some_and(|last| pixel(last.0) == pixel(at.0) && pixel(last.1) == pixel(at.1));
	if !same {
		run.push(at);
	}
}

/// The part of the screen-space line from `from` to `to` inside `bounds`,
/// or `None` when it lies wholly outside them.
fn clip_line(
	bounds: &Bounds,
	from: (f64, f64),
	to: (f64, f64),
) -> Option<((f64, f64), (f64, f64))> {
	let (dx, dy) = (to.0 - from.0, to.1 - from.1);
	let (mut low, mut high) = (0.0_f64, 1.0_f64);
	for (direction, distance) in [
		(-dx, from.0 - bounds.left),
		(dx, bounds.right - from.0),
		(-dy, from.1 - bounds.top),
		(dy, bounds.bottom - from.1),
	] {
		if direction == 0.0 {
			if distance < 0.0 {
				return None;
			}
		} else {
			let share = distance / direction;
			if direction < 0.0 {
				low = low.max(share);
			} else {
				high = high.min(share);
			}
			if low > high {
				return None;
			}
		}
	}
	Some((
		(from.0 + dx * low, from.1 + dy * low),
		(from.0 + dx * high, from.1 + dy * high),
	))
}

/// Outlines the cells of `cells` at `height` into `stroke`: every side of
/// a cell whose neighbour is not among them, joined into straight runs and
/// cut into pieces no longer than [`PIECE`].
fn outline(grid: &RoomGrid, cells: &[usize], height: f64, stroke: &mut Vec<Option<Vec3>>) {
	if cells.is_empty() {
		return;
	}
	let mut inside = vec![false; grid.cell_count()];
	for &cell in cells {
		if let Some(slot) = inside.get_mut(cell) {
			*slot = true;
		}
	}
	let member = |x: i64, z: i64| grid.contains(x, z) && inside[grid.index_of(x, z)];
	// The sides that face out, by the line they lie on: rows of sides
	// along x at each z, and columns along z at each x, both on the
	// doubled grid so a side between cells has a whole number.
	let mut rows: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
	let mut columns: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
	for &cell in cells {
		let (x, z) = (grid.x_of(cell), grid.z_of(cell));
		for (dz, row) in [(-1, 2 * z - 1), (1, 2 * z + 1)] {
			if !member(x, z + dz) {
				rows.entry(row).or_default().push(x);
			}
		}
		for (dx, column) in [(-1, 2 * x - 1), (1, 2 * x + 1)] {
			if !member(x + dx, z) {
				columns.entry(column).or_default().push(z);
			}
		}
	}
	let point = |x: f64, z: f64| {
		let at = grid.world_direction(Vec3::new(
			(x - f64::from(grid.player_x)) * RoomGrid::CELL_METRES,
			0.0,
			(z - f64::from(grid.player_z)) * RoomGrid::CELL_METRES,
		));
		Vec3::new(at.x, height, at.z)
	};
	let mut add = |from: Vec3, to: Vec3| {
		let pieces = ((to - from).length() / PIECE).ceil().max(1.0) as usize;
		stroke.extend(
			(0..=pieces).map(|piece| Some(from + (to - from) * (piece as f64 / pieces as f64))),
		);
		stroke.push(None);
	};
	for (row, mut xs) in rows {
		let z = row as f64 / 2.0;
		for (first, last) in runs(&mut xs) {
			add(point(first as f64 - 0.5, z), point(last as f64 + 0.5, z));
		}
	}
	for (column, mut zs) in columns {
		let x = column as f64 / 2.0;
		for (first, last) in runs(&mut zs) {
			add(point(x, first as f64 - 0.5), point(x, last as f64 + 0.5));
		}
	}
}

/// The unbroken runs of `values`, as their first and last.
fn runs(values: &mut [i64]) -> Vec<(i64, i64)> {
	values.sort_unstable();
	let mut runs: Vec<(i64, i64)> = Vec::new();
	for &value in values.iter() {
		match runs.last_mut() {
			Some((_, last)) if value <= *last + 1 => *last = value.max(*last),
			_ => runs.push((value, value)),
		}
	}
	runs
}

#[cfg(test)]
mod tests {
	use leptoskit::prelude::Vector;
	use leptoskit::prelude::ViewBox;
	use reapers_world::ArPose;

	use super::*;

	fn grid() -> reapers_rules::RoomGrid {
		let mut grid = reapers_world::RoomGridBuilder::new();
		let room = crate::dev::drawn_room::kitchen();
		crate::dev::drawn_room::read_grid(&room, &mut grid);
		grid.finish()
	}

	/// The lens of a phone held upright in a fight, seeing the room ahead.
	fn phone() -> Lens {
		Lens {
			width: 390.0,
			height: 844.0,
			pose: ArPose::AHEAD,
			fov: crate::hunt::arena::HUNT_FOV,
			eye: Vec3::ZERO,
		}
	}

	/// Every point a path command draws.
	fn command_points(command: &PathCommand) -> Vec<Point> {
		match *command {
			PathCommand::MoveTo(point) | PathCommand::LineTo(point) => vec![point],
			PathCommand::QuadTo { control, to } => vec![control, to],
			PathCommand::CubicTo {
				control1,
				control2,
				to,
			} => vec![control1, control2, to],
			PathCommand::Close => Vec::new(),
		}
	}

	/// The props a native `Vector` sends for `paths`: what the guest holds
	/// to its per-node property limit.
	fn props_bytes(paths: Vec<leptoskit::native::vector::VectorPath>, lens: &Lens) -> usize {
		let view_box =
			ViewBox::new(0.0, 0.0, lens.width as f32, lens.height as f32).expect("the view's box");
		let element = Vector(view_box).paths(paths);
		serde_json::to_vec(&element.props)
			.expect("props serialize")
			.len()
	}

	/// The most a layer's props may take: the native guest's 64 KiB node
	/// limit, with room for the node's own style and classes.
	const NODE_BUDGET: usize = 60 * 1024;

	/// A real Seeker crashed on this overlay in a virtual graveyard: the
	/// whole room was one `Vector`, and its props passed the 64 KiB a
	/// native node takes. Every layer now sent must stay under it, keep
	/// its points on the phone, and still show the room's lines and culled
	/// spots.
	#[test]
	fn every_layer_of_a_phones_overlay_fits_one_native_node() {
		let plan = reapers_rules::HuntPlan::between(
			-reapers_rules::radians(60.0),
			reapers_rules::radians(60.0),
		);
		let graveyard = crate::hunt::virtual_room::VirtualRoom::for_plan(&plan);
		let mut graveyard_lens = phone();
		graveyard_lens.pose = ArPose::from_angles(plan.centre(), -0.25, 0.0);
		let mut floor_lens = phone();
		floor_lens.pose = ArPose::from_angles(plan.centre(), -0.9, 0.0);
		let graveyard_grid = graveyard.grid().clone();
		for (name, grid, lens) in [
			("the drawn kitchen", grid(), phone()),
			(
				"the virtual graveyard",
				graveyard_grid.clone(),
				graveyard_lens,
			),
			("the virtual graveyard floor", graveyard_grid, floor_lens),
		] {
			let overlay = RoomOverlay::new(grid, Vessel::Penguin);
			let spots: usize = overlay.spots.iter().map(|(_, points)| points.len()).sum();
			let layers = overlay.layers(&lens);
			assert!(!layers.is_empty(), "{name}: nothing is drawn");
			let mut dots = 0;
			let mut lines = false;
			for layer in layers {
				let paths = layer.into_paths();
				dots += paths
					.iter()
					.filter(|path| path.fill_color().is_some() && path.stroke_style().is_none())
					.map(|path| path.data().commands().len() / 6)
					.sum::<usize>();
				lines |= paths.iter().any(|path| path.stroke_style().is_some());
				for path in &paths {
					for command in path.data().commands() {
						for point in command_points(command) {
							assert!(
								f64::from(point.x) >= -CLIP_MARGIN - DOT_RADIUS - 1.0
									&& f64::from(point.x)
										<= lens.width + CLIP_MARGIN + DOT_RADIUS + 1.0
									&& f64::from(point.y) >= -CLIP_MARGIN - DOT_RADIUS - 1.0
									&& f64::from(point.y)
										<= lens.height + CLIP_MARGIN + DOT_RADIUS + 1.0,
								"{name}: {point:?} is outside the phone"
							);
						}
					}
				}
				let bytes = props_bytes(paths, &lens);
				assert!(
					bytes < NODE_BUDGET,
					"{name}: a layer's props are {bytes} bytes, over the 60 KiB this leaves under the node limit"
				);
			}
			assert!(lines, "{name}: the surfaces and leaps are not drawn");
			assert!(dots > 0, "{name}: no spot is drawn");
			assert!(dots < spots, "{name}: nothing is culled from {spots} spots");
		}
	}

	/// A draw denser than a phone's own room still leaves every node under
	/// the limit: the layers split where their bytes say, and every piece
	/// holds its own props.
	#[test]
	fn a_dense_draw_is_split_at_the_node_limit() {
		let lens = phone();
		let mut drawing = Layers::new(&lens);
		let points: Vec<(f64, f64)> = (0..6_000)
			.map(|index| {
				let step = f64::from(index);
				((step * 37.0) % lens.width, (step * 61.0) % lens.height)
			})
			.collect();
		drawing.polyline(&points, colour(ASH, 1.0), 1.0);
		let layers = drawing.finish();
		assert!(layers.len() > 1, "a dense draw is not split");
		for layer in layers {
			let bytes = props_bytes(layer.into_paths(), &lens);
			assert!(
				bytes < NODE_BUDGET,
				"a layer's props are {bytes} bytes, over the 60 KiB this leaves under the node limit"
			);
		}
	}

	#[test]
	fn the_kitchen_is_drawn_with_a_leap_for_every_link() {
		let grid = grid();
		let nav = RoomNav::for_hunt(
			grid.clone(),
			Vessel::Penguin.locomotion(),
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		);
		let overlay = RoomOverlay::new(grid, Vessel::Penguin);
		// Each line ends in a gap, so a pen draws as many lines as gaps.
		let lines = |pen: Pen| {
			overlay
				.strokes
				.iter()
				.filter(|stroke| stroke.pen == pen)
				.map(|stroke| stroke.points.iter().filter(|point| point.is_none()).count())
				.sum::<usize>()
		};
		assert_eq!(lines(Pen::Leap), nav.links.len());
		assert!(lines(Pen::Surface) > 0, "the surfaces are outlined");
		assert!(lines(Pen::Footing) > 0, "the footing is outlined");
		let spots: usize = overlay.spots.iter().map(|(_, points)| points.len()).sum();
		assert_eq!(spots, nav.spots.len());
		assert!(overlay.strokes.len() <= 2 * LEVELS.len() + 1);
	}

	#[test]
	fn runs_join_neighbours_and_break_at_gaps() {
		assert_eq!(runs(&mut [3, 1, 2, 7, 8, 5]), [(1, 3), (5, 5), (7, 8)]);
		assert_eq!(runs(&mut []), []);
	}

	#[test]
	fn the_grid_is_drawn_where_the_moved_eye_sees_it() {
		// The overlay's spots and lines are places in the room, drawn
		// through the lens from the eye that draws the scene. A player who
		// has moved since the room was charted still sees the grid on the
		// surfaces it names: aiming the phone at a spot from where they
		// stand puts it under the crosshair, which the direction from the
		// room's origin would miss by their step.
		let nav = RoomNav::for_hunt(
			grid(),
			Vessel::Penguin.locomotion(),
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		);
		let spot = nav.spots.first().expect("a spot to aim at").point;
		let eye = Vec3::new(0.4, 0.05, 0.3);
		let lens = Lens {
			width: 390.0,
			height: 844.0,
			pose: ArPose::looking((spot - eye).normalized(), 0.0),
			fov: crate::hunt::arena::HUNT_FOV,
			eye,
		};

		let (x, y) = lens.place_point(spot).unwrap();

		assert!((x - 195.0).abs() <= 1e-6 && (y - 422.0).abs() <= 1e-6);

		let (old_x, old_y) = lens.place(spot.normalized()).unwrap();

		assert!(
			(old_x - 195.0).hypot(old_y - 422.0) > 40.0,
			"the origin's direction misses the middle of the screen"
		);
	}
}
