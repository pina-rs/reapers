//! The graveyard's own terrain, for a hunt with no camera to read a room:
//! a stone altar 75 cm high, and the 40 cm step that gets a penguin onto
//! it.
//!
//! The altar is one definition in whole 10 cm cells. The grid a walker
//! crosses and the stone drawn over the printed graveyard both come from
//! those cells, so the tabletop on the screen is the one the husk stands
//! on, to the pixel. The grid keeps the plan's floor and is turned by
//! `grid_yaw` to the plan's actual centre, so the lane the husk walks and
//! the stone it leaps onto are one room whichever way the sigil was hung.
//!
//! Only hunts without a camera picture use it: a real picture, or a room
//! read from one, always wins. The stone is printed in the graveyard's
//! own darks, has no texture and no pass of its own, and is cut at the
//! near plane so nothing behind the player is ever drawn.

use std::f64::consts::TAU;

use leptoskit::native::vector::PathCommand;
use leptoskit::native::vector::Point;
use reapers_rules::HuntPlan;
use reapers_rules::RoomCell;
use reapers_rules::RoomGrid;
use reapers_rules::Vec3;

use super::overlay::Lens;
use super::overlay::Sketch;
use super::overlay::colour;
use crate::theme::KEY;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::SCRIM;

/// The grid's side, in cells: four metres either way around the player.
const SIDE: u8 = 81;
/// The player's cell: the middle of the grid.
const PLAYER: u8 = SIDE / 2;
/// How near the eye a shape is cut, in metres. Anything nearer is behind
/// the lens and is not drawn at all.
const NEAR: f64 = 0.05;
/// How far apart the hatch strokes on a stone top lie, in metres.
const HATCH: f64 = 0.1;
/// The hatch runs at the art bible's 60°.
const HATCH_ANGLE: f64 = 60.0 * std::f64::consts::PI / 180.0;
/// How heavy a stone's edge is, and its hatch.
const LINE: f64 = 2.0;
const FINE: f64 = 1.0;
/// The lightest ink a stone top can be filled with. A raised face reads
/// against the scrim floor; its sides go a step darker.
const TOP: Rgb = RAISED;
const SIDE_INK: Rgb = SCRIM;

/// One stone of the graveyard, in whole 10 cm cells from the player's own
/// cell: `left`..`right` to the right and `near`..`far` ahead, with its
/// top at `top_centimetres` above the floor.
///
/// This is the one definition the grid and the drawing share.
#[derive(Clone, Copy, Debug)]
struct Block {
	left: i64,
	right: i64,
	near: i64,
	far: i64,
	top_centimetres: u8,
}

/// The altar first, then the step in front of it: the order they are
/// drawn in, so the nearer stone prints over the farther one.
const BLOCKS: [Block; 2] = [
	// The altar: 1.3 m across, 0.6 m deep, its tabletop 75 cm up.
	Block {
		left: 10,
		right: 22,
		near: 26,
		far: 31,
		top_centimetres: 75,
	},
	// The step: 0.9 m across, 0.4 m deep, 40 cm up, two cells before the
	// altar. A penguin jumps 50 cm, so it goes up by the step and not
	// straight onto the tabletop.
	Block {
		left: 12,
		right: 20,
		near: 20,
		far: 23,
		top_centimetres: 40,
	},
];

/// The graveyard's playable room, and the stone drawn from it.
#[derive(Clone, Debug, PartialEq)]
pub struct VirtualRoom {
	grid: RoomGrid,
}

impl VirtualRoom {
	/// The room for a hunt whose plan is centred `plan.centre()`: the
	/// plan's floor under the eye, the stone in whole cells, and the grid
	/// turned to the plan's own centre.
	pub fn for_plan(plan: &HuntPlan) -> Self {
		Self {
			grid: grid_for(plan, &BLOCKS),
		}
	}

	/// The grid a husk walks, already turned and snapped.
	pub const fn grid(&self) -> &RoomGrid {
		&self.grid
	}

	/// Puts this room on `plan`: the plan and the grid agree about the
	/// floor, and a walker moves through the stone.
	pub fn attach(&self, plan: &mut HuntPlan) {
		plan.eye_centimetres = i32::from(self.grid.eye_height_centimetres);
		plan.room = Some(self.grid.clone());
	}

	/// Draws the altar and its step as they stand in the room, cut at the
	/// near plane: only the faces the eye can see, and only the part of
	/// them in front of the lens.
	pub fn draw(&self, sketch: &mut Sketch, lens: &Lens) {
		if !self.grid.is_well_formed() {
			return;
		}

		for block in BLOCKS {
			self.block(sketch, lens, block);
		}
	}

	/// One stone: the faces looking at the eye, filled and edged, then its
	/// top and that top's hatch.
	fn block(&self, sketch: &mut Sketch, lens: &Lens, block: Block) {
		let (left, right) = (
			(block.left as f64 - 0.5) * RoomGrid::CELL_METRES,
			(block.right as f64 + 0.5) * RoomGrid::CELL_METRES,
		);
		let (near, far) = (
			(block.near as f64 - 0.5) * RoomGrid::CELL_METRES,
			(block.far as f64 + 0.5) * RoomGrid::CELL_METRES,
		);
		let top = f64::from(block.top_centimetres) / 100.0;
		let eye = f64::from(self.grid.eye_height_centimetres) / 100.0;

		if near > 0.0 {
			Self::face(
				sketch,
				lens,
				[
					self.world(left, 0.0, near),
					self.world(right, 0.0, near),
					self.world(right, top, near),
					self.world(left, top, near),
				],
				SIDE_INK,
			);
		}

		if far < 0.0 {
			Self::face(
				sketch,
				lens,
				[
					self.world(right, 0.0, far),
					self.world(left, 0.0, far),
					self.world(left, top, far),
					self.world(right, top, far),
				],
				SIDE_INK,
			);
		}

		if left > 0.0 {
			Self::face(
				sketch,
				lens,
				[
					self.world(left, 0.0, near),
					self.world(left, 0.0, far),
					self.world(left, top, far),
					self.world(left, top, near),
				],
				SIDE_INK,
			);
		}

		if right < 0.0 {
			Self::face(
				sketch,
				lens,
				[
					self.world(right, 0.0, far),
					self.world(right, 0.0, near),
					self.world(right, top, near),
					self.world(right, top, far),
				],
				SIDE_INK,
			);
		}

		if eye <= top {
			return;
		}

		Self::face(sketch, lens, self.top_corners(block), TOP);
		self.hatch(sketch, lens, (left, right, near, far), top);
	}

	/// A flat face of the stone, filled and edged in the graveyard's ink.
	fn face(sketch: &mut Sketch, lens: &Lens, corners: [Vec3; 4], ink: Rgb) {
		let Some(points) = clip_near(lens, &corners) else {
			return;
		};
		let mut commands = Vec::with_capacity(points.len() + 1);

		for (index, &(x, y)) in points.iter().enumerate() {
			let point = Point::new(x.round() as f32, y.round() as f32);
			commands.push(if index == 0 {
				PathCommand::MoveTo(point)
			} else {
				PathCommand::LineTo(point)
			});
		}

		commands.push(PathCommand::Close);
		sketch.push_commands(
			commands,
			Some(colour(ink, 1.0)),
			Some((colour(KEY, 1.0), LINE)),
		);
	}

	/// The hatch across a stone's top, cut to its own rectangle before it
	/// is lifted into the room.
	fn hatch(
		&self,
		sketch: &mut Sketch,
		lens: &Lens,
		(left, right, near, far): (f64, f64, f64, f64),
		top: f64,
	) {
		let (sine, cosine) = HATCH_ANGLE.sin_cos();
		let across = [(left, near), (right, near), (right, far), (left, far)];
		let offsets = across.map(|(x, z)| -x * sine + z * cosine);
		let low = offsets.iter().copied().fold(f64::INFINITY, f64::min);
		let high = offsets.iter().copied().fold(f64::NEG_INFINITY, f64::max);
		let count = ((high - low) / HATCH).ceil().max(0.0) as i64;

		for step in 0..=count {
			let offset = low + step as f64 * HATCH;
			let (x0, z0) = (-offset * sine, offset * cosine);

			let Some((from_x, from_z, to_x, to_z)) =
				clip_to_rectangle((left, right, near, far), (x0, z0), (cosine, sine))
			else {
				continue;
			};

			Self::segment(
				sketch,
				lens,
				self.world(from_x, top, from_z),
				self.world(to_x, top, to_z),
			);
		}

		// The altar's slab is read by one line across its front lip:
		// enough to say it is a made thing, not a drift of rock.
		Self::segment(
			sketch,
			lens,
			self.world(left, top, near),
			self.world(right, top, near),
		);
	}

	/// A line of the stone, cut at the near plane and printed at the fine
	/// weight.
	fn segment(sketch: &mut Sketch, lens: &Lens, from: Vec3, to: Vec3) {
		let Some((from, to)) = clip_segment(lens, from, to) else {
			return;
		};
		let (Some(from), Some(to)) = (lens.place_point(from), lens.place_point(to)) else {
			return;
		};

		sketch.line(from, to, colour(KEY, 1.0), FINE);
	}

	/// The plan's floor is the eye's zero, so a point `up` metres above the
	/// floor is that much below the eye, in the room's own turn.
	fn world(&self, across: f64, up: f64, ahead: f64) -> Vec3 {
		let origin = Vec3::new(
			0.0,
			-f64::from(self.grid.eye_height_centimetres) / 100.0,
			0.0,
		);

		origin + self.grid.world_direction(Vec3::new(across, up, ahead))
	}

	/// The corners of a stone's top, in the hunt's frame, in drawing order.
	fn top_corners(&self, block: Block) -> [Vec3; 4] {
		let (left, right) = (
			(block.left as f64 - 0.5) * RoomGrid::CELL_METRES,
			(block.right as f64 + 0.5) * RoomGrid::CELL_METRES,
		);
		let (near, far) = (
			(block.near as f64 - 0.5) * RoomGrid::CELL_METRES,
			(block.far as f64 + 0.5) * RoomGrid::CELL_METRES,
		);
		let top = f64::from(block.top_centimetres) / 100.0;

		[
			self.world(left, top, near),
			self.world(right, top, near),
			self.world(right, top, far),
			self.world(left, top, far),
		]
	}
}

/// The heights the stone stands at, the floor first.
fn levels_for(blocks: &[Block]) -> Vec<u8> {
	let mut levels = vec![0];

	for block in blocks {
		if !levels.contains(&block.top_centimetres) {
			levels.push(block.top_centimetres);
		}
	}

	levels.sort_unstable();
	levels
}

/// A grid of the graveyard's floor with `blocks` standing on it, in whole
/// cells and turned to the plan's centre.
fn grid_for(plan: &HuntPlan, blocks: &[Block]) -> RoomGrid {
	let eye = plan.eye_centimetres.clamp(30, 300) as u16;
	let levels = levels_for(blocks);
	let side = usize::from(SIDE);
	let mut cells = vec![RoomCell::walkable(0).byte(); side * side];

	for block in blocks {
		let Some(level) = levels
			.iter()
			.position(|&centimetres| centimetres == block.top_centimetres)
		else {
			continue;
		};

		for ahead in block.near..=block.far {
			for across in block.left..=block.right {
				let x = i64::from(PLAYER) + across;
				let z = i64::from(PLAYER) + ahead;

				if x < 0 || z < 0 || x >= i64::from(SIDE) || z >= i64::from(SIDE) {
					continue;
				}

				let index = (z as usize) * side + x as usize;
				cells[index] = RoomCell::walkable(level as u8).byte();
			}
		}
	}

	RoomGrid::new(
		eye,
		0,
		yaw_steps(plan.centre()),
		SIDE,
		SIDE,
		PLAYER,
		PLAYER,
		levels,
		cells,
	)
}

/// The plan's centre in the grid's 1/256-turn steps. The grid is a whole
/// number of cells and half a step can move a corner by a centimetre at
/// the far edge, so the drawn stone uses this turn too.
fn yaw_steps(centre: f64) -> u8 {
	let steps = (centre / TAU * 256.0).round() as i64;
	steps.rem_euclid(256) as u8
}

/// How far in front of the eye `point` is, along the lens's own forward.
fn depth(lens: &Lens, point: Vec3) -> f64 {
	(point - lens.eye).dot(lens.pose.forward)
}

/// Projects the part of `points` in front of the near plane, or nothing
/// when the whole shape is behind it.
fn clip_near(lens: &Lens, points: &[Vec3]) -> Option<Vec<(f64, f64)>> {
	let mut cut = Vec::with_capacity(points.len() + 2);

	for (index, &from) in points.iter().enumerate() {
		let to = points[(index + 1) % points.len()];
		let (from_depth, to_depth) = (depth(lens, from), depth(lens, to));
		let from_in = from_depth >= NEAR;
		let to_in = to_depth >= NEAR;

		if from_in {
			cut.push(from);
		}

		if from_in != to_in {
			let share = (NEAR - from_depth) / (to_depth - from_depth);
			cut.push(from + (to - from) * share);
		}
	}

	if cut.len() < 3 {
		return None;
	}

	cut.into_iter()
		.map(|point| lens.place_point(point))
		.collect()
}

/// Cuts a line at the near plane, or nothing when both ends are behind it.
fn clip_segment(lens: &Lens, from: Vec3, to: Vec3) -> Option<(Vec3, Vec3)> {
	let (from_depth, to_depth) = (depth(lens, from), depth(lens, to));

	match (from_depth >= NEAR, to_depth >= NEAR) {
		(true, true) => Some((from, to)),
		(false, false) => None,
		(true, false) => {
			let share = (NEAR - from_depth) / (to_depth - from_depth);
			Some((from, from + (to - from) * share))
		}
		(false, true) => {
			let share = (NEAR - from_depth) / (to_depth - from_depth);
			Some((from + (to - from) * share, to))
		}
	}
}

/// The part of the infinite line from `origin` along `direction` inside
/// `rect` (left, right, near, far), as its two ends, or nothing when it
/// misses.
fn clip_to_rectangle(
	(left, right, near, far): (f64, f64, f64, f64),
	(x, z): (f64, f64),
	(dx, dz): (f64, f64),
) -> Option<(f64, f64, f64, f64)> {
	let mut low = f64::NEG_INFINITY;
	let mut high = f64::INFINITY;

	for (origin, direction, least, most) in [(x, dx, left, right), (z, dz, near, far)] {
		if direction.abs() < 1.0e-12 {
			if origin < least || origin > most {
				return None;
			}
		} else {
			let one = (least - origin) / direction;
			let other = (most - origin) / direction;
			low = low.max(one.min(other));
			high = high.min(one.max(other));
		}
	}

	(low < high).then_some((x + dx * low, z + dz * low, x + dx * high, z + dz * high))
}

#[cfg(test)]
mod tests {
	use reapers_rules::Difficulty;
	use reapers_rules::HuntLoadout;
	use reapers_rules::HuntRules;
	use reapers_rules::HuntSim;
	use reapers_rules::HuntStats;
	use reapers_rules::HuskMotion;
	use reapers_rules::HuskMotionState;
	use reapers_rules::MotionPace;
	use reapers_rules::RoomNav;
	use reapers_rules::SeededRandom;
	use reapers_rules::Vessel;
	use reapers_rules::market_listings;
	use reapers_rules::radians;
	use reapers_world::ArPose;

	use super::*;
	use crate::hunt::arena::HUNT_FOV;

	fn plan() -> HuntPlan {
		HuntPlan::between(-radians(60.0), radians(60.0))
	}

	fn room() -> VirtualRoom {
		VirtualRoom::for_plan(&plan())
	}

	fn lens(centre: f64, pitch: f64) -> Lens {
		Lens {
			width: 390.0,
			height: 844.0,
			pose: ArPose::from_angles(centre, pitch, 0.0),
			fov: HUNT_FOV,
			eye: Vec3::ZERO,
		}
	}

	/// A standable cell in the middle of a stone's top, in hunt metres.
	fn top_middle(grid: &RoomGrid, block: Block) -> Vec3 {
		let across = i64::from(PLAYER) + i64::midpoint(block.left, block.right);
		let ahead = i64::from(PLAYER) + i64::midpoint(block.near, block.far);

		grid.centre_of(across, ahead)
	}

	/// The top's corners read back through the grid's own cell centres, so
	/// the drawing is held to the cells a husk stands on.
	fn grid_corners(grid: &RoomGrid, block: Block) -> [Vec3; 4] {
		let near_left = grid.centre_of(
			i64::from(PLAYER) + block.left,
			i64::from(PLAYER) + block.near,
		);
		let half = RoomGrid::CELL_METRES / 2.0;
		let across = (block.right - block.left) as f64 * RoomGrid::CELL_METRES + half;
		let ahead = (block.far - block.near) as f64 * RoomGrid::CELL_METRES + half;
		let offset = |x: f64, z: f64| grid.world_direction(Vec3::new(x, 0.0, z));

		[
			near_left + offset(-half, -half),
			near_left + offset(across, -half),
			near_left + offset(across, ahead),
			near_left + offset(-half, ahead),
		]
	}

	#[test]
	fn the_one_definition_makes_the_grid_and_the_tabletop() {
		let plan = plan();
		let room = VirtualRoom::for_plan(&plan);
		let grid = room.grid();
		assert!(grid.is_well_formed());
		assert_eq!(grid.levels_centimetres, vec![0, 40, 75]);
		assert_eq!(grid.eye_height_centimetres, 145);

		let top = |across: i64, ahead: i64| {
			grid.top_centimetres_at(i64::from(PLAYER) + across, i64::from(PLAYER) + ahead)
		};
		assert_eq!(top(14, 26), 75, "the altar's tabletop");
		assert_eq!(top(14, 21), 40, "the step");
		assert_eq!(top(0, 0), 0, "the player's own cell");
		for ahead in 10..=30 {
			assert_eq!(top(0, ahead), 0, "the central lane is clear at {ahead}");
		}

		let mut attached = plan.clone();
		room.attach(&mut attached);
		assert_eq!(
			attached.eye_centimetres,
			i32::from(grid.eye_height_centimetres),
			"the plan and the grid share the floor"
		);
		assert_eq!(attached.room.as_ref(), Some(grid));

		// The stone is turned to the plan's actual centre, not the hunt's
		// own axes: a sigil hung off to the right puts its lane there.
		let turned = HuntPlan::between(radians(20.0), radians(80.0));
		let turned_room = VirtualRoom::for_plan(&turned);
		let grid_yaw = f64::from(turned_room.grid().grid_yaw) * TAU / 256.0;
		let error = (grid_yaw - turned.centre())
			.abs()
			.min(TAU - (grid_yaw - turned.centre()).abs());
		assert!(
			error <= TAU / 512.0 + 1.0e-9,
			"grid yaw {grid_yaw} is not the plan centre {}",
			turned.centre()
		);
	}

	/// The tabletop the player sees is the top the grid gives a foot, to
	/// the pixel: the drawing reads its corners back out of the cells.
	#[test]
	fn the_tabletop_is_projected_from_the_cells_it_stands_on() {
		let room = room();
		let grid = room.grid();
		let lens = lens(plan().centre(), -0.3);

		for block in BLOCKS {
			let drawn = room.top_corners(block);
			let cells = grid_corners(grid, block);
			for (one, other) in drawn.iter().zip(cells) {
				assert!(
					(*one - other).length() < 1.0e-9,
					"{one:?} is not the grid's {other:?}"
				);
			}
			for corner in cells {
				assert!(
					lens.place_point(corner).is_some(),
					"a tabletop corner is behind the lens"
				);
			}
		}

		let mut sketch = Sketch::default();
		room.draw(&mut sketch, &lens);
		let paths = sketch.into_paths();
		let top = paths
			.iter()
			.find(|path| path.fill_color() == Some(colour(TOP, 1.0)))
			.expect("the altar's filled tabletop is drawn");
		let points: Vec<(f64, f64)> = top
			.data()
			.commands()
			.iter()
			.filter_map(|command| {
				match command {
					PathCommand::MoveTo(point) | PathCommand::LineTo(point) => {
						Some((f64::from(point.x), f64::from(point.y)))
					}
					_ => None,
				}
			})
			.collect();
		let expected: Vec<(f64, f64)> = grid_corners(grid, BLOCKS[0])
			.into_iter()
			.filter_map(|corner| lens.place_point(corner))
			.map(|(x, y)| (x.round(), y.round()))
			.collect();
		assert_eq!(points, expected, "the drawn slab is the cells' slab");
	}

	#[test]
	fn a_penguin_goes_up_by_the_step_and_down_again() {
		let room = room();
		let grid = room.grid().clone();
		let nav = RoomNav::for_hunt(
			grid.clone(),
			Vessel::Penguin.locomotion(),
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		);
		let lane = grid.centre_of(i64::from(PLAYER), i64::from(PLAYER) + 18);
		let altar = top_middle(&grid, BLOCKS[0]);
		let mut motion = HuskMotion::new(&nav, SeededRandom::new(7), Some(lane), 0.0)
			.expect("a penguin fits in the lane");
		let mut stood = Vec::new();

		motion.go_to(altar, MotionPace::Walk);
		let mut ticks = 0;
		while !motion.is_idle() {
			motion.tick();
			ticks += 1;
			assert!(ticks < 60 * 30, "the penguin never reached the altar");

			if motion.state() != HuskMotionState::Air {
				let height = (motion.support_height() * 100.0).round() as i64;
				if stood.last() != Some(&height) {
					stood.push(height);
				}
			}
		}

		assert!(
			stood.contains(&-105),
			"the step is stood on on the way up: {stood:?}"
		);
		assert_eq!(
			stood.last(),
			Some(&-70),
			"the tabletop is where it stops: {stood:?}"
		);

		let mut down = Vec::new();
		motion.go_to(lane, MotionPace::Walk);
		ticks = 0;
		while !motion.is_idle() {
			motion.tick();
			ticks += 1;
			assert!(ticks < 60 * 30, "the penguin never came down");

			if motion.state() != HuskMotionState::Air {
				let height = (motion.support_height() * 100.0).round() as i64;
				if down.last() != Some(&height) {
					down.push(height);
				}
			}
		}
		assert_eq!(down.last(), Some(&-145), "back on the floor: {down:?}");
	}

	/// The altar is cover the way the printed stones are not: a body behind
	/// it is out of sight, and the body on its top is not.
	#[test]
	fn the_altar_hides_a_body_behind_it_and_never_one_on_it() {
		let room = room();
		let grid = room.grid();
		let behind = room.world(1.6, 0.24, 3.3);
		let on_top = room.world(1.6, 0.75 + 0.24, 2.7);
		let lane = room.world(0.0, 0.24, 2.7);

		assert!(
			grid.hides_from(Vec3::ZERO, behind),
			"a floor body behind the altar is covered"
		);
		assert!(
			!grid.hides_from(Vec3::ZERO, on_top),
			"a body on the tabletop is above its own cover"
		);
		assert!(
			!grid.hides_from(Vec3::ZERO, lane),
			"the central lane is open"
		);
	}

	#[test]
	fn the_stone_is_not_drawn_behind_the_camera() {
		let room = room();
		let mut behind = Sketch::default();
		room.draw(
			&mut behind,
			&lens(plan().centre() + std::f64::consts::PI, -0.3),
		);
		assert!(behind.is_empty(), "the stone is behind the player");

		// Turned until one corner is at the eye: what is left is cut at
		// the near plane, never a line run back through the player.
		let mut partly = Sketch::default();
		room.draw(&mut partly, &lens(plan().centre() + 0.7, -0.05));
		assert!(!partly.is_empty(), "the stone in front is still drawn");
		for path in partly.into_paths() {
			for command in path.data().commands() {
				let point = match command {
					PathCommand::MoveTo(point) | PathCommand::LineTo(point) => Some(point),
					_ => None,
				};
				if let Some(point) = point {
					assert!(point.x.is_finite() && point.y.is_finite());
					assert!(point.x.abs() < 1.0e6 && point.y.abs() < 1.0e6);
				}
			}
		}
	}

	/// A ground hunt in the graveyard walks the same grid the view draws,
	/// and its sim agrees with the plan it was given.
	#[test]
	fn a_ground_hunt_walks_the_graveyard() {
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel().gait() == reapers_rules::Gait::Ground)
			.expect("a walker on the market");
		let room = room();
		let mut plan = plan();
		room.attach(&mut plan);
		let sim = HuntSim::new(
			7,
			nft.collection.vessel(),
			nft.rarity(),
			nft.rarity().ward(),
			&HuntStats::derive(&HuntLoadout::BORROWED, 1.0).unwrap(),
			plan.clone(),
			Difficulty::default(),
		)
		.expect("a hunt in the graveyard");
		assert_eq!(sim.plan(), &plan);
		assert!(sim.pose().locomotion.is_some(), "the husk walks the grid");
		assert_eq!(
			sim.pose().locomotion.unwrap().support_height,
			-1.45,
			"it starts on the floor, not on the stone"
		);
	}
}
