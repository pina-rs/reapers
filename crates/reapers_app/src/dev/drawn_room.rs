//! A room drawn by hand, played in on a simulator or a desk
//! (`REAPERS_DRAWN_ROOM`): `reapers_world`'s kitchen with a stool at its
//! counter, read as if the platform saw it, and drawn where the camera's
//! picture would be.

use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_world::Block;
use reapers_world::DepthFrame;
use reapers_world::DrawnRoom;
use reapers_world::RoomGridBuilder;
use reapers_world::RoomSurvey;
use reapers_world::Shot;

use crate::hunt::overlay::Lens;
use crate::hunt::overlay::Sketch;
use crate::theme::PAPER;

/// A stool at the counter, 40 cm square and 45 cm high, off to the right
/// where the floor in front of it is outside the ring kept clear round the
/// player: a husk too small to leap onto the counter from the floor gets up
/// by way of it, as a penguin does.
const STOOL: Block = Block {
	left: 0.95,
	right: 1.35,
	near: 1.75,
	far: 2.15,
	height: 0.45,
};

/// The pictures the room's grid is read from: ten round the arc ahead,
/// from a standing eye, as a sigil traced over the floor takes them.
/// `reapers_world`'s own tests read their rooms from the same ten.
const GRID_YAWS: [f64; 5] = [-60.0, -30.0, 0.0, 30.0, 60.0];
const GRID_PITCHES: [f64; 2] = [-40.0, -15.0];
/// How many pictures one pass over the arc takes.
pub const PICTURES: usize = GRID_YAWS.len() * GRID_PITCHES.len();

/// The size a drawn room's pictures are taken at: 180 by 360, a little over
/// half the camera's 252 by 448 pixels, which finds the floor, the counter
/// and the stool. A tenth of the camera's size lost the table. One picture
/// this size is small enough to take in a single tick, so a hunt reads the
/// ten across ten ticks rather than all at once in the callback that opens
/// it, which exhausted the Wasm guest's fuel on a phone.
fn scan_shot() -> Shot {
	Shot {
		width: 180,
		height: 360,
		..Shot::default()
	}
}

/// The ten pictures the room is read from, one pass over the arc ahead,
/// taken lazily from the scan's own copy of the room so a hunt can keep it
/// between ticks and take one picture at a time.
pub struct Scan {
	room: DrawnRoom,
	shot: Shot,
	next: usize,
}

impl Scan {
	/// Whether every picture has been taken.
	pub const fn is_done(&self) -> bool {
		self.next >= PICTURES
	}
}

impl Iterator for Scan {
	type Item = DepthFrame;

	fn next(&mut self) -> Option<Self::Item> {
		let index = self.next;

		if index >= PICTURES {
			return None;
		}
		self.next += 1;
		let pitch = GRID_PITCHES[index / GRID_YAWS.len()];
		let yaw = GRID_YAWS[index % GRID_YAWS.len()];

		Some(self.room.picture_with(yaw, pitch, &self.shot))
	}
}

/// The ten pictures the room is read from, one pass over the arc ahead.
pub fn scan(room: &DrawnRoom) -> Scan {
	Scan {
		room: room.clone(),
		shot: scan_shot(),
		next: 0,
	}
}

/// The room hunts are played in with `REAPERS_DRAWN_ROOM`.
pub fn room() -> Option<DrawnRoom> {
	crate::config::BuildFlags::current()
		.drawn_room
		.then(kitchen)
}

/// The drawn kitchen: a counter across the room ahead, and a stool at it.
pub fn kitchen() -> DrawnRoom {
	let mut room = DrawnRoom::kitchen();
	room.blocks.push(STOOL);
	room
}

/// Reads `room` into `grid` cell by cell, as a phone tracing a sigil in it
/// would.
pub fn read_grid(room: &DrawnRoom, grid: &mut RoomGridBuilder) {
	for picture in scan(room) {
		grid.add_frame(&picture);
	}
}

/// Reads `room` once into both `survey` and `grid` (when it has one): the
/// whole pass at once, for the tests and benches that want the room in hand.
pub fn read_room(
	room: &DrawnRoom,
	survey: &mut RoomSurvey,
	mut grid: Option<&mut RoomGridBuilder>,
) {
	for picture in scan(room) {
		survey.add_with_grid(&picture, grid.as_deref_mut());
	}
}

/// The room read into a survey for `vessel` alone, one whole pass over its
/// pictures.
pub fn survey_room(room: &DrawnRoom, vessel: Vessel) -> RoomSurvey {
	let mut survey = RoomSurvey::new(vessel);

	read_room(room, &mut survey, None);

	survey
}

/// The room's edges, where they fall on the screen: the floor's outline at
/// the walls, a few lines across the floor, and every block's edges.
pub fn draw(sketch: &mut Sketch, lens: &Lens, room: &DrawnRoom) {
	let floor = -room.eye_height;
	let wall = room.wall;
	let line = |sketch: &mut Sketch, from: Vec3, to: Vec3, alpha: f64, width: f64| {
		// Split, so that a line that runs past the player is drawn only
		// where it is in front.
		let points: Vec<_> = (0..=16)
			.map(|step| {
				let t = f64::from(step) / 16.0;
				lens.place_point(from * (1.0 - t) + to * t)
			})
			.collect();
		sketch.line_through(&points, PAPER, alpha, width);
	};
	let corners = [
		Vec3::new(-wall, floor, -wall),
		Vec3::new(wall, floor, -wall),
		Vec3::new(wall, floor, wall),
		Vec3::new(-wall, floor, wall),
	];
	for index in 0..4 {
		let (from, to) = (corners[index], corners[(index + 1) % 4]);
		line(sketch, from, to, 0.35, 1.2);
		let up = Vec3::new(0.0, 1.0 + room.eye_height, 0.0);
		line(sketch, from, from + up, 0.2, 1.0);
	}
	for step in 1..8 {
		let z = f64::from(step) * 0.6;
		line(
			sketch,
			Vec3::new(-wall, floor, z),
			Vec3::new(wall, floor, z),
			0.1,
			1.0,
		);
	}
	for block in &room.blocks {
		let top = floor + block.height;
		let box_corner = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
		let (l, r, n, f) = (block.left, block.right, block.near, block.far);
		for (y, alpha) in [(floor, 0.4), (top, 0.75)] {
			line(sketch, box_corner(l, y, n), box_corner(r, y, n), alpha, 1.6);
			line(sketch, box_corner(r, y, n), box_corner(r, y, f), alpha, 1.6);
			line(sketch, box_corner(r, y, f), box_corner(l, y, f), alpha, 1.6);
			line(sketch, box_corner(l, y, f), box_corner(l, y, n), alpha, 1.6);
		}
		for (x, z) in [(l, n), (r, n), (r, f), (l, f)] {
			line(
				sketch,
				box_corner(x, floor, z),
				box_corner(x, top, z),
				0.6,
				1.6,
			);
		}
	}
}

#[cfg(test)]
mod tests {
	use std::f64::consts::PI;

	use reapers_rules::Difficulty;
	use reapers_rules::HuntInput;
	use reapers_rules::HuntLoadout;
	use reapers_rules::HuntRules;
	use reapers_rules::HuntSim;
	use reapers_rules::HuntStats;
	use reapers_rules::HuskMotionState;
	use reapers_rules::HuskPose;
	use reapers_rules::RoomGrid;
	use reapers_rules::RoomNav;
	use reapers_rules::Vessel;
	use reapers_rules::market_listings;
	use reapers_rules::radians;

	use super::*;
	use crate::hunt::arena::hidden_by;

	fn grid() -> RoomGrid {
		let mut grid = RoomGridBuilder::new();
		read_grid(&kitchen(), &mut grid);
		grid.finish()
	}

	fn nav(vessel: Vessel) -> RoomNav {
		RoomNav::for_hunt(
			grid(),
			vessel.locomotion(),
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		)
	}

	/// The largest region a body can stand on whose top is `height` metres
	/// off the floor, give or take 5 cm, by its place among the regions.
	fn region_at(nav: &RoomNav, height: f64) -> usize {
		nav.regions
			.iter()
			.enumerate()
			.filter(|(_, region)| {
				region.is_standable() && (region.height_metres() - height).abs() < 0.05
			})
			.max_by_key(|(_, region)| region.standable_cells.len())
			.map_or_else(
				|| panic!("nothing to stand on {height} m up"),
				|(index, _)| index,
			)
	}

	fn leaps(nav: &RoomNav, from: usize, to: usize) -> bool {
		nav.links
			.iter()
			.any(|link| link.from_region == from && link.to_region == to)
	}

	/// A penguin of the size it hunts at, standing `top` metres off the
	/// kitchen's floor at `x`, `z`.
	fn penguin_on(x: f64, top: f64, z: f64) -> HuskPose {
		let vessel = Vessel::Penguin;
		let scale = vessel.locomotion().body_height / (2.0 * vessel.half_height());
		let floor = -kitchen().eye_height;
		HuskPose {
			scale,
			..HuskPose::new(
				vessel,
				Vec3::new(x, floor + top + vessel.half_height() * scale, z),
				PI,
			)
		}
	}

	#[test]
	fn the_drawn_room_is_read_in_one_pass_of_ten_small_pictures() {
		let room = kitchen();
		let mut survey = RoomSurvey::new(Vessel::Penguin);
		let mut grid = RoomGridBuilder::new();

		read_room(&room, &mut survey, Some(&mut grid));

		let taken = GRID_YAWS.len() * GRID_PITCHES.len();
		assert_eq!(survey.pictures(), taken, "the survey takes one pass");
		assert_eq!(grid.frames(), taken, "the grid shares the same pictures");
		assert!(
			scan_shot().width < 252 && scan_shot().height < 448,
			"a drawn room is read below the camera's own picture size"
		);
	}

	#[test]
	fn the_scan_is_lazy_and_carries_its_own_room() {
		// The room is dropped before the first picture is asked for, as a
		// hunt's state outlives the call that opened it.
		let scan = {
			let room = kitchen();
			scan(&room)
		};
		let mut taken = 0;

		for picture in scan {
			assert_eq!((picture.width, picture.height), (180, 360));
			taken += 1;
		}
		assert_eq!(taken, PICTURES, "one picture for each of the ten poses");
	}

	#[test]
	fn the_kitchen_reads_into_a_floor_a_stool_and_a_counter() {
		let grid = grid();
		assert!(grid.is_well_formed());
		for height in [0_u8, 45, 92] {
			assert!(
				grid.levels_centimetres
					.iter()
					.any(|&level| level.abs_diff(height) <= 5),
				"no level at {height} cm in {:?}",
				grid.levels_centimetres,
			);
		}
	}

	#[test]
	fn a_penguin_gets_onto_the_counter_by_way_of_the_stool() {
		let penguin = nav(Vessel::Penguin);
		let (floor, stool, counter) = (
			region_at(&penguin, 0.0),
			region_at(&penguin, 0.45),
			region_at(&penguin, 0.92),
		);
		assert!(leaps(&penguin, floor, stool));
		assert!(leaps(&penguin, stool, counter));
		assert!(
			!leaps(&penguin, floor, counter),
			"a penguin cannot jump 92 cm"
		);
		assert!(penguin.reachable_from(floor)[counter]);
		// A llama jumps 90 cm, just short of the counter, and an ape a
		// metre, which clears it.
		let llama = nav(Vessel::Llama);
		assert!(!leaps(
			&llama,
			region_at(&llama, 0.0),
			region_at(&llama, 0.92)
		));
		let ape = nav(Vessel::Ape);
		assert!(leaps(&ape, region_at(&ape, 0.0), region_at(&ape, 0.92)));
	}

	#[test]
	fn a_top_does_not_hide_the_husk_on_it_and_hides_the_one_behind_it() {
		let room = kitchen();
		let survey = survey_room(&room, Vessel::Penguin);
		let occlusion = survey.occlusion();
		assert!(!hidden_by(
			occlusion,
			&penguin_on(0.0, 0.92, 2.5),
			Vec3::ZERO
		));
		assert!(!hidden_by(
			occlusion,
			&penguin_on(-1.2, 0.92, 2.6),
			Vec3::ZERO
		));
		assert!(!hidden_by(
			occlusion,
			&penguin_on(0.8, 0.45, 2.0),
			Vec3::ZERO
		));
		// The stool's own middle: a top never hides the husk standing on it.
		assert!(!hidden_by(
			occlusion,
			&penguin_on(1.15, 0.45, 1.95),
			Vec3::ZERO
		));
		assert!(hidden_by(occlusion, &penguin_on(0.0, 0.0, 3.4), Vec3::ZERO));
	}

	#[test]
	fn cover_is_read_from_the_eye_that_looks_not_the_eye_that_charted() {
		// A desk 1.2 m across, 2.5 m ahead: from where the room was charted
		// it hides a husk standing behind it, and from a pace to the side —
		// where the player can be by the time the fight begins — the line
		// of sight passes outside it.
		let room = DrawnRoom::with(&[Block {
			left: -0.6,
			right: 0.6,
			near: 2.5,
			far: 3.1,
			height: 0.75,
		}]);
		let survey = survey_room(&room, Vessel::Penguin);
		let occlusion = survey.occlusion();
		let husk = HuskPose::new(
			Vessel::Penguin,
			Vec3::new(0.0, -1.45 + 0.30, 3.4),
			std::f64::consts::PI,
		);

		assert!(
			hidden_by(occlusion, &husk, Vec3::ZERO),
			"behind the desk from where the room was charted"
		);
		assert!(
			!hidden_by(occlusion, &husk, Vec3::new(1.2, 0.0, 0.0)),
			"the desk no longer covers the line of sight from a pace to the side"
		);
	}

	#[test]
	fn a_hunt_in_the_kitchen_walks_the_grid_it_was_read_into() {
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == Vessel::Penguin)
			.expect("a penguin on the market");
		let mut plan = survey_room(&kitchen(), Vessel::Penguin).plan_within(0.0, radians(80.0));
		plan.room = Some(grid());
		let mut sim = HuntSim::new(
			7,
			Vessel::Penguin,
			nft.rarity(),
			nft.rarity().ward(),
			&HuntStats::derive(&HuntLoadout::BORROWED, 1.0).unwrap(),
			plan,
			Difficulty::default(),
		)
		.expect("a hunt in the kitchen");
		let floor = -kitchen().eye_height;
		let mut tops = Vec::new();
		let mut walked = 0.0;
		let mut last = sim.pose().position;
		for _ in 0..60 * 40 {
			sim.step(&HuntInput::still(sim.pose().direction(), 0.0));
			let pose = sim.pose();
			walked += (pose.position - last).length();
			last = pose.position;
			let locomotion = pose.locomotion.expect("a walker's pose");
			if locomotion.state != HuskMotionState::Air {
				let top = ((locomotion.support_height - floor) * 100.0).round() as i64;
				if !tops.contains(&top) {
					tops.push(top);
				}
			}
		}
		assert_ne!(tops, Vec::<i64>::new());
		assert!(
			tops.iter()
				.all(|&top| [0, 45, 92].iter().any(|level| (top - level).abs() <= 5)),
			"stood at {tops:?} cm",
		);
		// A husk that only gathered support heights could have stood still.
		assert!(walked > 0.5, "the walker covered {walked:.2} m");
	}
}
