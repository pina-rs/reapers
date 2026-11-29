//! Wall-assisted escapes in a room read from pictures: the wall the phone
//! measured becomes a face a husk can plant on, and an ordinary hunt uses
//! it.

use reapers_rules::Difficulty;
use reapers_rules::HuntInput;
use reapers_rules::HuntLoadout;
use reapers_rules::HuntPlan;
use reapers_rules::HuntSim;
use reapers_rules::HuntStats;
use reapers_rules::Rarity;
use reapers_rules::RoomCellKind;
use reapers_rules::RoomGrid;
use reapers_rules::RoomNav;
use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_rules::WallKick;
use reapers_rules::WallKickRules;
use reapers_world::DrawnRoom;
use reapers_world::RoomGridBuilder;
use reapers_world::Shot;

/// The yaws and pitches every drawn room is read from: ten pictures
/// around a 120° arc, from a standing eye.
const YAWS: [f64; 5] = [-60.0, -30.0, 0.0, 30.0, 60.0];
const PITCHES: [f64; 2] = [-40.0, -15.0];

/// Reads `room` from the ten pictures of a survey.
fn read(room: &DrawnRoom) -> RoomGrid {
	let mut builder = RoomGridBuilder::new();

	for pitch in PITCHES {
		for yaw in YAWS {
			builder.add_frame(&room.picture_with(yaw, pitch, &Shot::default()));
		}
	}

	assert!(builder.frames() > 0, "the survey was charted");

	builder.finish()
}

/// The navigation a husk of `vessel` gets in a hunt: never nearer the
/// reaper than 1.5 m, and no farther out than 3.5.
fn hunt_nav(grid: &RoomGrid, vessel: Vessel) -> RoomNav {
	RoomNav::for_hunt(grid.clone(), vessel.locomotion(), 3.5, 1.5)
}

/// How high the floor is under the player, in the hunt's frame.
fn floor_of(grid: &RoomGrid) -> f64 {
	grid.height_at(i64::from(grid.player_x), i64::from(grid.player_z))
}

/// The cell of the measured wall a plant is on: half a cell back from the
/// face, along the way the wall faces.
fn wall_cell_of(grid: &RoomGrid, contact: Vec3, normal: Vec3) -> (i64, i64) {
	let wall = contact - normal * RoomGrid::CELL_METRES / 2.0;

	(
		grid.cell_x_at(wall.x, wall.z),
		grid.cell_z_at(wall.x, wall.z),
	)
}

#[test]
fn a_measured_wall_gives_a_husk_a_face_to_plant_on() {
	let grid = read(&DrawnRoom::walled(4.0));
	let nav = hunt_nav(&grid, Vessel::Ape);
	let walls = (0..grid.cell_count())
		.filter(|&cell| grid.cell_at(grid.x_of(cell), grid.z_of(cell)).kind == RoomCellKind::Wall)
		.count();

	assert!(walls > 0, "the pictures chart the room's walls");

	// Standing 2 m ahead of the player, with the wall 4 m out.
	let ape = Vessel::Ape.locomotion();
	let at = Vec3::new(0.0, floor_of(&grid) + ape.half_height(), 2.0);
	let kick: WallKick = nav
		.wall_kick(at)
		.expect("the measured wall is a face to plant on");

	// The plant is on a wall cell the pictures read, facing back into the
	// room, with the body's feet clear of it.
	let (wall_x, wall_z) = wall_cell_of(&grid, kick.contact, kick.normal);

	assert_eq!(grid.cell_at(wall_x, wall_z).kind, RoomCellKind::Wall);
	assert!(kick.normal.z < 0.0, "the wall is ahead of the player");
	assert!((kick.plant_height - WallKickRules::PLANT_SHARE * ape.body_height).abs() < 1e-9);
	assert!(kick.gap_metres >= WallKickRules::MIN_GAP_METRES - 1e-9);

	// The landing is open floor the scan can stand on, and the flight
	// clears every wall on the way.
	let landing = kick.landing();

	assert!(nav.is_standable(kick.to_cell));
	assert_eq!(nav.level_of(kick.to_cell), 0);
	assert!(!grid.hides(landing));

	for tick in 0..=kick.ticks() {
		let at = kick.leap.position_at(tick);
		let (x, z) = (grid.cell_x_at(at.x, at.z), grid.cell_z_at(at.x, at.z));

		assert!(grid.contains(x, z), "the flight leaves the grid");
		assert_ne!(grid.cell_at(x, z).kind, RoomCellKind::Wall);
	}
}

#[test]
fn a_room_no_picture_saw_has_no_face_to_plant_on() {
	let grid = RoomGridBuilder::new().finish();

	assert!(grid.is_well_formed());
	assert!((0..grid.cell_count()).all(|cell| {
		grid.cell_at(grid.x_of(cell), grid.z_of(cell)).kind == RoomCellKind::Unknown
	}));

	let nav = hunt_nav(&grid, Vessel::Ape);
	let at = Vec3::new(0.0, floor_of(&grid) + 0.3, 1.0);

	assert!(nav.wall_kick(at).is_none());
}

#[test]
fn a_husk_bolts_off_a_wall_the_pictures_measured() {
	let grid = read(&DrawnRoom::walled(4.0));
	let plan = HuntPlan {
		room: Some(grid.clone()),
		..HuntPlan::new(0, 6000)
	};
	let stats = HuntStats::derive(&HuntLoadout::BORROWED, 1.0).unwrap();
	let found = (0..32).find_map(|seed| {
		let mut sim = HuntSim::new(
			seed,
			Vessel::Ape,
			Rarity::Common,
			Rarity::Common.ward(),
			&stats,
			plan.clone(),
			Difficulty::Normal,
		)
		.ok()?;

		for _ in 0..9000 {
			if sim.is_over() {
				break;
			}

			sim.step(&HuntInput::still(Vec3::new(0.0, 0.0, 1.0), 0.0));

			let pose = sim.pose();

			if let Some(contact) = pose.wall {
				return Some((seed, contact, pose));
			}
		}

		None
	});

	let (seed, contact, pose) = found.expect("a husk that plants on a wall the pictures read");
	let (wall_x, wall_z) = wall_cell_of(&grid, contact.point, contact.normal);

	assert_eq!(
		grid.cell_at(wall_x, wall_z).kind,
		RoomCellKind::Wall,
		"seed {seed} planted on nothing"
	);
	assert_eq!(pose.wall, Some(contact));
	assert!(contact.height > 0.0);
	assert!(
		pose.position.y > contact.point.y - 1e-9,
		"it is below the foot it planted"
	);
}

#[test]
fn a_wall_read_from_a_model_estimate_is_still_a_face() {
	// The Seeker has no depth of its own: a model reads it from the
	// camera's picture, a little long, a little noisy and smeared across
	// silhouettes. The wall it finds is still a wall.
	let room = DrawnRoom::walled(4.0);
	let mut builder = RoomGridBuilder::new();

	for pitch in PITCHES {
		for yaw in YAWS {
			builder.add_estimated(&room.picture_with(
				yaw,
				pitch,
				&Shot {
					stretch: 1.03,
					noise: 0.008,
					flying: 1,
					..Shot::default()
				},
			));
		}
	}

	assert!(builder.frames() > 0, "the estimates were charted");

	let grid = builder.finish();
	let walls = (0..grid.cell_count())
		.filter(|&cell| grid.cell_at(grid.x_of(cell), grid.z_of(cell)).kind == RoomCellKind::Wall)
		.count();

	assert!(walls > 0, "an estimated wall is still a wall");

	let nav = hunt_nav(&grid, Vessel::Ape);
	let ape = Vessel::Ape.locomotion();
	let at = Vec3::new(0.0, floor_of(&grid) + ape.half_height(), 2.0);
	let kick = nav
		.wall_kick(at)
		.expect("an estimated wall is a face to plant on");
	let (wall_x, wall_z) = wall_cell_of(&grid, kick.contact, kick.normal);

	assert_eq!(grid.cell_at(wall_x, wall_z).kind, RoomCellKind::Wall);
	assert!(nav.is_standable(kick.to_cell));
	assert!(kick.gap_metres >= WallKickRules::MIN_GAP_METRES - 1e-9);
}
