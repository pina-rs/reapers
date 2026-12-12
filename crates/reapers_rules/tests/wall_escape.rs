//! Wall-assisted escapes: the face a husk plants on, the push-off from it,
//! the landing, and the same run every time.

#![allow(clippy::float_cmp, reason = "these are compared exactly")]

mod support;

use reapers_rules::EscapeCause;
use reapers_rules::Eye;
use reapers_rules::HuntDeeds;
use reapers_rules::HuntEnd;
use reapers_rules::HuntLog;
use reapers_rules::HuntLogError;
use reapers_rules::HuntLogRules;
use reapers_rules::HuntOutcome;
use reapers_rules::HuntRules;
use reapers_rules::HuskMotion;
use reapers_rules::HuskMotionState;
use reapers_rules::LeapRules;
use reapers_rules::MotionPace;
use reapers_rules::RoomCellKind;
use reapers_rules::RoomGrid;
use reapers_rules::RoomNav;
use reapers_rules::SeededRandom;
use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_rules::WallContact;
use reapers_rules::WallKick;
use reapers_rules::WallKickRules;
use reapers_rules::radians;
use support::SimFor;
use support::idle;
use support::room;
use support::room::heights;

/// The walkers a wall may be planted on by.
const WALKERS: [Vessel; 4] = [Vessel::Ape, Vessel::Penguin, Vessel::Llama, Vessel::Robot];

/// The face of the arena room's far wall: its row stands 4 m ahead of the
/// player, so the face is half a cell short of that row's middle.
fn arena_face() -> f64 {
	4.0 - RoomGrid::CELL_METRES / 2.0
}

/// A body of `vessel` standing `metres` in front of the player, on the
/// arena's floor.
fn standing(vessel: Vessel, metres: f64) -> Vec3 {
	Vec3::new(
		0.0,
		room::floor_height() + vessel.locomotion().half_height(),
		metres,
	)
}

/// A wall kick off the nearest measured wall in the arena.
fn arena_kick(nav: &RoomNav, vessel: Vessel, metres: f64) -> WallKick {
	nav.wall_kick(standing(vessel, metres))
		.unwrap_or_else(|| panic!("{vessel:?} finds the wall {metres} m out"))
}

/// The arena's navigation, for as long as a motion needs to borrow it.
fn arena_nav(vessel: Vessel) -> &'static RoomNav {
	Box::leak(Box::new(room::nav_for(room::arena_room(), vessel)))
}

#[test]
fn a_measured_wall_gives_a_face_a_plant_and_a_landing() {
	// The wall 3 m ahead of the player, close enough that even a penguin's
	// short push-off lands inside the room it keeps to.
	for vessel in WALKERS {
		let nav = room::nav_for(room::walled_room(), vessel);
		let kick = nav
			.wall_kick(standing(vessel, 1.5))
			.unwrap_or_else(|| panic!("{vessel:?} finds the wall 3 m out"));
		let profile = vessel.locomotion();
		let face = 3.0 - RoomGrid::CELL_METRES / 2.0;

		// The plant is on the face, a hip's height up it, the foot's
		// radius out of the wall, and the level of the floor it stands on.
		assert!((kick.contact.z - face).abs() < 1e-9, "{vessel:?}: {kick:?}");
		assert!((kick.contact.y - (kick.support + kick.plant_height)).abs() < 1e-9);
		assert!(
			(kick.plant_height - WallKickRules::PLANT_SHARE * profile.body_height).abs() < 1e-9
		);
		assert!((kick.normal - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-9);
		assert!(
			(kick.launch().z - (face - profile.foot_radius - WallKickRules::STANDOFF_GAP)).abs()
				< 1e-9
		);
		assert!(
			(kick.launch().y - (kick.support + kick.plant_height + profile.half_height())).abs()
				< 1e-9
		);
		assert_eq!(kick.normal.y, 0.0);
		assert!((kick.support - room::floor_height()).abs() < 1e-9);
		assert_eq!(kick.level_index, 0);

		// It comes down in the open, away from the face, no faster than
		// its own widest leap.
		let out = face - kick.landing().z;
		let away = kick.direction().angle_to(kick.normal);

		assert!(
			out >= WallKickRules::min_landing(&profile) - 1e-9,
			"{vessel:?} lands {out} m out"
		);
		assert!(out < face, "it lands in front of the wall");
		assert!(
			away <= radians(WallKickRules::MAX_AWAY_DEGREES) + 1e-9,
			"{vessel:?} lands {away} rad off square"
		);
		assert!(
			kick.gap_metres >= WallKickRules::MIN_GAP_METRES - 1e-9
				&& kick.gap_metres <= WallKickRules::max_gap(&profile, kick.plant_height) + 1e-9,
			"{vessel:?} leaps {} m",
			kick.gap_metres
		);
		assert!(
			kick.leap.horizontal_speed() <= WallKickRules::launch_speed(&profile) + 1e-9,
			"{vessel:?} leaves the wall at {} m/s",
			kick.leap.horizontal_speed()
		);

		// It lands on its own feet, on open floor at the level it left.
		assert!(nav.is_standable(kick.to_cell));
		assert_eq!(nav.level_of(kick.to_cell), nav.level_of(kick.floor_cell));

		let grid = &nav.grid;
		let landing = grid.centre_of(grid.x_of(kick.to_cell), grid.z_of(kick.to_cell));

		assert_eq!(
			grid.cell_at(grid.x_of(kick.to_cell), grid.z_of(kick.to_cell))
				.kind,
			RoomCellKind::Walkable
		);
		assert!(!grid.hides(kick.landing()));

		// The plant is below the wall's top, so the body leans on its face
		// and never climbs over it.
		assert!(
			kick.launch().y + profile.half_height()
				< (RoomGrid::WALL_CENTIMETRES - i64::from(grid.eye_height_centimetres)) as f64
					/ 100.0
		);

		// Not one tick of the flight is inside a measured wall, and the
		// arc is the parabola gravity gives it.
		let fall = LeapRules::GRAVITY / (HuntRules::TICK_RATE * HuntRules::TICK_RATE) as f64;

		assert!((kick.leap.position_at(0) - kick.launch()).length() < 1e-9);
		assert!((kick.leap.position_at(kick.ticks()) - kick.landing()).length() < 1e-9);

		for tick in 0..=kick.ticks() {
			let at = kick.leap.position_at(tick);
			let (x, z) = (grid.cell_x_at(at.x, at.z), grid.cell_z_at(at.x, at.z));

			assert!(
				grid.contains(x, z),
				"{vessel:?} leaves the grid at tick {tick}"
			);
			assert_ne!(
				grid.cell_at(x, z).kind,
				RoomCellKind::Wall,
				"{vessel:?} flies through a wall at tick {tick}"
			);
		}

		for tick in 2..=kick.ticks() {
			let one = kick.leap.position_at(tick - 1) - kick.leap.position_at(tick - 2);
			let other = kick.leap.position_at(tick) - kick.leap.position_at(tick - 1);

			assert!((other.x - one.x).abs() < 1e-9);
			assert!((other.z - one.z).abs() < 1e-9);
			assert!((other.y - one.y + fall).abs() < 1e-9);
		}

		// The landing is the middle of the cell the kick names.
		assert!((landing.x - kick.landing().x).abs() < 1e-9);
		assert!((landing.z - kick.landing().z).abs() < 1e-9);
	}
}

#[test]
fn no_measured_wall_no_kick() {
	// Open floor with nothing standing in it is nothing to plant on.
	let nav = room::nav_for(room::empty_floor_room(), Vessel::Ape);

	assert!(nav.wall_kick(standing(Vessel::Ape, 1.0)).is_none());

	// A room nothing was seen in has no faces either, though the rules let
	// a body cross every cell of it.
	let mut unknown = room::DrawnRoom::new(&[heights::FLOOR]);
	unknown.unknown(0, 0, 80, 60);
	let nav = room::nav_for(unknown.build(), Vessel::Ape);

	assert!(nav.wall_kick(standing(Vessel::Ape, 1.0)).is_none());

	// The edge of the grid is not a wall: a floor that runs to the grid's
	// own bound offers nothing, and the run stops where the grid does.
	let small = room::DrawnRoom::sized(40, 20, &[heights::FLOOR])
		.with_player(20, 2)
		.build();
	let nav = room::nav_for(small, Vessel::Ape);

	assert!(nav.wall_kick(standing(Vessel::Ape, 1.0)).is_none());
}

#[test]
fn a_cover_top_is_not_a_wall() {
	// A counter top at 2.4 m, past the tallest thing a husk can stand on:
	// a top to hide behind, never a face to plant against.
	let mut drawn = room::DrawnRoom::sized(80, 80, &[heights::FLOOR]).with_player(40, 20);
	drawn.obstacle(0, 50, 80, 4, 240);
	let nav = room::nav_for(drawn.build(), Vessel::Ape);

	assert!(nav.wall_kick(standing(Vessel::Ape, 2.0)).is_none());
}

#[test]
fn a_wall_only_a_step_long_is_not_a_face() {
	let mut drawn = room::DrawnRoom::sized(80, 80, &[heights::FLOOR]).with_player(40, 20);
	drawn.wall(38, 46, 2, 1);
	let nav = room::nav_for(drawn.build(), Vessel::Ape);
	let at = Vec3::new(
		-0.15,
		room::floor_height() + Vessel::Ape.locomotion().half_height(),
		1.6,
	);

	assert!(nav.wall_kick(at).is_none());

	drawn.wall(37, 46, 3, 1);
	let nav = room::nav_for(drawn.build(), Vessel::Ape);

	assert!(nav.wall_kick(at).is_some());
}

#[test]
fn a_husk_too_near_or_too_far_from_the_wall_finds_nothing() {
	let nav = room::nav_for(room::arena_room(), Vessel::Ape);
	let at = standing(Vessel::Ape, 2.2);

	// Too near the face for the run to read as one: the body is already
	// within its own foot radius of the wall.
	let too_near = Vec3::new(0.0, at.y, arena_face() - 0.4);

	assert!(nav.wall_kick(too_near).is_none());

	// Too far: the middle of the arena is more than a run from any wall,
	// so there is nothing at hand to plant on.
	let middle = Vec3::new(-0.4, at.y, 0.4);

	assert!(nav.wall_kick(middle).is_none());
}

/// A wall too near the reaper to run at: the plant would be closer than
/// the husk ever comes.
#[test]
fn a_wall_beside_the_reaper_is_not_kicked_off() {
	let mut drawn = room::DrawnRoom::sized(80, 80, &[heights::FLOOR]).with_player(40, 20);
	drawn.wall(0, 25, 80, 1);
	let nav = room::nav_for(drawn.build(), Vessel::Ape);
	let at = Vec3::new(0.0, room::floor_height() + 0.3, 0.1);

	// 1.5 m out is where the husk keeps, so a wall half a metre ahead can
	// be run at from no farther out than that.
	assert!(nav.wall_kick(at).is_none());
}

/// What one run at a wall did, tick by tick.
struct Run {
	motion: HuskMotion<'static>,
	states: Vec<HuskMotionState>,
	positions: Vec<Vec3>,
	supports: Vec<f64>,
	contacts: Vec<Option<WallContact>>,
	ticks: i64,
}

impl Run {
	fn until_idle(motion: HuskMotion<'static>) -> Self {
		let mut run = Self {
			motion,
			states: Vec::new(),
			positions: Vec::new(),
			supports: Vec::new(),
			contacts: Vec::new(),
			ticks: 0,
		};

		while !run.motion.is_idle() && run.ticks < 4000 {
			run.motion.tick();
			run.states.push(run.motion.state());
			run.positions.push(run.motion.position());
			run.supports.push(run.motion.support_height());
			run.contacts.push(run.motion.wall_contact());
			run.ticks += 1;
		}

		run
	}

	fn first(&self, state: HuskMotionState) -> Option<usize> {
		self.states.iter().position(|found| *found == state)
	}
}

/// A motion of `vessel` standing `metres` in front of the arena's far
/// wall, and the kick it is sent at.
fn arena_motion(vessel: Vessel, seed: i64, metres: f64) -> (HuskMotion<'static>, WallKick) {
	let nav = arena_nav(vessel);
	let kick = arena_kick(nav, vessel, metres);
	let motion = HuskMotion::new(
		nav,
		SeededRandom::new(seed),
		Some(standing(vessel, metres)),
		0.0,
	)
	.expect("it stands on the floor");

	(motion, kick)
}

#[test]
fn a_run_at_the_wall_plants_and_pushes_off_into_the_open() {
	let (mut motion, kick) = arena_motion(Vessel::Ape, 11, 2.2);

	motion.go_to_wall_kick(kick, MotionPace::Run);

	let run = Run::until_idle(motion);
	let nav = run.motion.nav;

	assert!(run.motion.is_idle(), "it never settled");

	// Run, brace, air, land, recover: each in that order.
	let mut order: Vec<HuskMotionState> = Vec::new();

	for state in &run.states {
		if order.last() != Some(state) {
			order.push(*state);
		}
	}

	assert_eq!(
		order,
		[
			HuskMotionState::Run,
			HuskMotionState::Crouch,
			HuskMotionState::Air,
			HuskMotionState::Land,
			HuskMotionState::Recover,
			HuskMotionState::Idle,
		]
	);

	let brace = run.first(HuskMotionState::Crouch).expect("it plants");
	let air = run.first(HuskMotionState::Air).expect("it pushes off");

	// The foot is on the face from the moment it sets off until it lets
	// go, and nowhere after.
	for (tick, contact) in run.contacts.iter().enumerate() {
		if tick < air {
			let contact = contact.unwrap_or_else(|| panic!("no plant on tick {tick}"));

			assert!((contact.point - kick.contact).length() < 1e-9);
			assert!((contact.normal - kick.normal).length() < 1e-9);
			assert!((contact.height - kick.plant_height).abs() < 1e-9);
		} else {
			assert!(contact.is_none(), "a plant on tick {tick} after take-off");
		}
	}

	// It stands on the floor until it leaves it, from where the kick says,
	// touches down where the kick says, and keeps a little of its speed as
	// every leap does.
	let landing = kick.landing();
	let land = run.first(HuskMotionState::Land).expect("it comes down");

	assert!((run.positions[brace].x - kick.launch().x).abs() < 1e-9);
	assert!((run.positions[brace].z - kick.launch().z).abs() < 1e-9);
	assert!(
		(run.positions[brace].y - (kick.support + Vessel::Ape.locomotion().half_height())).abs()
			< 1e-9
	);
	assert!((run.positions[air] - kick.launch()).length() < 1e-9);
	assert!((run.positions[land] - landing).length() < 1e-9);
	assert!(
		run.supports[..air]
			.iter()
			.all(|&support| (support - kick.support).abs() < 1e-9)
	);
	assert!((run.motion.support_height() - kick.support).abs() < 1e-9);
	assert!((run.motion.position() - landing).length() < 0.4);
	assert!(nav.is_standable(run.motion.cell()));

	// The body's middle is never inside a measured wall, and never in the
	// air before the plant.
	for (tick, position) in run.positions.iter().enumerate() {
		let grid = &nav.grid;
		let (x, z) = (
			grid.cell_x_at(position.x, position.z),
			grid.cell_z_at(position.x, position.z),
		);

		assert_ne!(
			grid.cell_at(x, z).kind,
			RoomCellKind::Wall,
			"the body is in a wall on tick {tick}"
		);
		assert!(grid.contains(x, z));

		if tick < brace {
			// On the floor, and never higher than its feet.
			let stand = kick.support + Vessel::Ape.locomotion().half_height();

			assert!((position.y - stand).abs() < 1e-9, "it floats on the run");
		} else if tick < air {
			// Lifted onto the plant and sunk against it: it rises to the
			// foot it has put on the wall, never past the push-off.
			assert!(
				position.y <= kick.launch().y + 1e-9,
				"it floats on the brace"
			);
		}
	}

	// The brace is a gather, and the push-off a stretch: the body dips on
	// the plant, is lifted onto the foot, and holds the arc in the air.
	assert!(
		run.positions[brace..air]
			.iter()
			.any(|position| position.y < kick.support + Vessel::Ape.locomotion().half_height())
	);
	assert!(
		run.positions[brace..air]
			.iter()
			.any(|position| position.y > kick.support + Vessel::Ape.locomotion().half_height())
	);
	assert!(run.states[air..].contains(&HuskMotionState::Land));
}

#[test]
fn the_same_run_at_the_wall_is_the_same_every_time() {
	let one = {
		let (mut motion, kick) = arena_motion(Vessel::Llama, 5, 2.0);

		motion.go_to_wall_kick(kick, MotionPace::Run);
		Run::until_idle(motion)
	};
	let other = {
		let (mut motion, kick) = arena_motion(Vessel::Llama, 5, 2.0);

		motion.go_to_wall_kick(kick, MotionPace::Run);
		Run::until_idle(motion)
	};

	assert_eq!(one.states, other.states);
	assert_eq!(one.ticks, other.ticks);

	for (one, other) in one.positions.iter().zip(&other.positions) {
		assert_eq!(one.x.to_bits(), other.x.to_bits());
		assert_eq!(one.y.to_bits(), other.y.to_bits());
		assert_eq!(one.z.to_bits(), other.z.to_bits());
	}

	// And the seed moves the brace by the gather it draws, and nothing
	// else: the same run starts from the same place, leaves from the
	// same plant and comes down on the same cell.
	let (mut motion, kick) = arena_motion(Vessel::Llama, 6, 2.0);

	motion.go_to_wall_kick(kick, MotionPace::Run);

	let other = Run::until_idle(motion);

	assert_eq!(
		one.first(HuskMotionState::Air).is_some(),
		other.first(HuskMotionState::Air).is_some()
	);
	assert_eq!(one.states.last(), other.states.last());
	assert!((one.motion.position().x - other.motion.position().x).abs() < 1e-9);
	assert!((one.motion.position().z - other.motion.position().z).abs() < 1e-9);
}

#[test]
fn a_run_stopped_before_it_plants_never_plants() {
	let (mut motion, kick) = arena_motion(Vessel::Ape, 3, 2.2);

	motion.go_to_wall_kick(kick, MotionPace::Run);

	for _ in 0..4 {
		motion.tick();
	}

	assert_eq!(motion.state(), HuskMotionState::Run);
	assert!(motion.wall_contact().is_some());

	motion.halt();

	assert_eq!(motion.state(), HuskMotionState::Idle);
	assert!(motion.wall_contact().is_none());
	assert!(motion.is_idle());
}

#[test]
fn a_plant_already_made_pushes_off_whatever_stops_it() {
	let (mut motion, kick) = arena_motion(Vessel::Ape, 3, 2.2);

	motion.go_to_wall_kick(kick, MotionPace::Run);

	while motion.state() != HuskMotionState::Crouch {
		motion.tick();
	}

	motion.halt();

	let mut states = Vec::new();

	for _ in 0..300 {
		motion.tick();
		states.push(motion.state());
	}

	assert!(states.contains(&HuskMotionState::Air));
	assert!(states.contains(&HuskMotionState::Land));
	assert!(states.contains(&HuskMotionState::Recover));
	assert!(motion.is_idle());
}

// A hunt in the arena room, as an ordinary solo hunt plays it: the husk
// walks the grid and the reaper does nothing.

/// A plan around the arc ahead of the player, with `room` in it.
fn arena_plan(room: RoomGrid) -> reapers_rules::HuntPlan {
	reapers_rules::HuntPlan {
		room: Some(room),
		..reapers_rules::HuntPlan::new(0, 6000)
	}
}

fn arena_sim(seed: i64, room: RoomGrid) -> reapers_rules::HuntSim {
	let options = SimFor {
		seed,
		vessel: Vessel::Ape,
		..SimFor::default()
	};

	reapers_rules::HuntSim::new(
		seed,
		Vessel::Ape,
		reapers_rules::Rarity::Common,
		reapers_rules::Rarity::Common.ward(),
		&options.stats(),
		arena_plan(room),
		reapers_rules::Difficulty::Normal,
	)
	.unwrap()
}

/// Replays a log for the arena's ape, as the server would.
fn arena_replay(seed: i64, log: &reapers_rules::HuntLog) -> Option<reapers_rules::HuntOutcome> {
	let options = SimFor {
		seed,
		vessel: Vessel::Ape,
		..SimFor::default()
	};

	reapers_rules::HuntSim::replay(
		seed,
		Vessel::Ape,
		reapers_rules::Rarity::Common,
		reapers_rules::Rarity::Common.ward(),
		&options.stats(),
		log,
	)
}

/// The same digest the log pins in `hunt_eye` use.
fn digest(bytes: &[u8]) -> u64 {
	bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
		(hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
	})
}

/// What one tick of an ordinary hunt looked like.
#[derive(Clone, Debug)]
struct Tick {
	state: Option<HuskMotionState>,
	position: Vec3,
	support: f64,
	wall: Option<WallContact>,
}

/// Plays `sim` for up to `ticks` with nothing pressed, keeping every tick.
fn play(sim: &mut reapers_rules::HuntSim, ticks: i64) -> Vec<Tick> {
	let mut frames = Vec::new();

	for _ in 0..ticks {
		if sim.is_over() {
			break;
		}

		sim.step(&idle());

		let pose = sim.pose();

		// A room with nowhere for a body to stand has no walker at all.
		frames.push(match pose.locomotion {
			Some(locomotion) => {
				Tick {
					state: Some(locomotion.state),
					position: pose.position,
					support: locomotion.support_height,
					wall: pose.wall,
				}
			}
			None => {
				Tick {
					state: None,
					position: pose.position,
					support: pose.ground.unwrap_or(0.0),
					wall: pose.wall,
				}
			}
		});
	}

	frames
}

#[test]
#[allow(
	clippy::too_many_lines,
	reason = "one escape, watched from the plant to the same bits on a replay"
)]
fn a_husk_bolts_off_a_measured_wall_in_an_ordinary_hunt() {
	let kick = (0..64)
		.find_map(|seed| {
			let mut sim = arena_sim(seed, room::arena_room());
			let frames = play(&mut sim, 9000);

			frames
				.iter()
				.position(|tick| tick.wall.is_some())
				.map(|at| (seed, frames, at))
		})
		.expect("a husk that plants on the wall of a measured room");

	let (seed, frames, at) = kick;
	let contact = frames[at].wall.expect("the plant");
	let face = arena_face();

	// The plant is on the room's measured wall: its face, half a cell
	// short of the wall's row, a hip's height up it.
	assert!((contact.point.z - face).abs() < 1e-9, "{contact:?}");
	assert!((contact.normal - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-9);
	assert!(
		(contact.height - WallKickRules::PLANT_SHARE * Vessel::Ape.locomotion().body_height).abs()
			< 1e-9
	);
	assert!((contact.point.y - (room::floor_height() + contact.height)).abs() < 1e-9);

	// The run it was on when it planted, then the brace, the push-off and
	// the landing, in that order and with nothing between.
	let mut order: Vec<HuskMotionState> = Vec::new();

	for frame in &frames[at..] {
		let state = frame.state.expect("a walker on the grid");

		if order.last() != Some(&state) {
			order.push(state);
		}

		if state == HuskMotionState::Recover {
			break;
		}
	}

	assert!(
		order.starts_with(&[
			HuskMotionState::Run,
			HuskMotionState::Crouch,
			HuskMotionState::Air,
			HuskMotionState::Land,
		]),
		"the escape went {order:?} from seed {seed}"
	);

	let air = at
		+ frames[at..]
			.iter()
			.position(|frame| frame.state == Some(HuskMotionState::Air))
			.expect("it pushes off");
	let land = at
		+ frames[at..]
			.iter()
			.position(|frame| frame.state == Some(HuskMotionState::Land))
			.expect("it comes down");

	// The foot is planted from the run until the push-off, and a plant
	// exists only while the body is running at a face or braced on one.
	for (offset, frame) in frames[at..air].iter().enumerate() {
		assert!(
			frame.wall.is_some(),
			"the plant is lost on tick {}",
			at + offset
		);
	}

	for (index, frame) in frames.iter().enumerate() {
		if frame.wall.is_some() {
			assert!(
				matches!(
					frame.state,
					Some(HuskMotionState::Run | HuskMotionState::Crouch)
				),
				"a plant on tick {index} in {:?}",
				frame.state
			);
		}
	}

	// It leaves the floor from the plant and comes down on open floor,
	// inside the arc and away from the reaper.
	let landing = frames[land].position;

	assert!(
		(frames[air].position.y - (contact.point.y + Vessel::Ape.locomotion().half_height())).abs()
			< 1e-9
	);
	assert!((frames[land].support - room::floor_height()).abs() < 1e-9);
	assert!(frames[land].support >= contact.point.y - contact.height - 1e-9);

	let away = (landing.x * landing.x + landing.z * landing.z).sqrt();
	let wall_out = face - landing.z;

	assert!(
		away >= HuntRules::NEAREST_METRES - 1e-9,
		"it lands {away} m out"
	);
	assert!(
		wall_out >= WallKickRules::min_landing(&Vessel::Ape.locomotion()) - 1e-9,
		"it lands {wall_out} m from the wall"
	);

	let grid = &room::arena_room();
	let (x, z) = (
		grid.cell_x_at(landing.x, landing.z),
		grid.cell_z_at(landing.x, landing.z),
	);

	assert_eq!(grid.cell_at(x, z).kind, RoomCellKind::Walkable);

	// Not once is the body's middle inside a measured wall, and the arc is
	// a plain ballistic one: it only ever falls.
	for (index, frame) in frames.iter().enumerate() {
		let (x, z) = (
			grid.cell_x_at(frame.position.x, frame.position.z),
			grid.cell_z_at(frame.position.x, frame.position.z),
		);

		assert!(grid.contains(x, z), "it leaves the grid on tick {index}");
		assert_ne!(
			grid.cell_at(x, z).kind,
			RoomCellKind::Wall,
			"the body is in a wall on tick {index}"
		);
	}

	// A plain ballistic arc: level across the floor and falling by gravity
	// every tick.
	let fall = LeapRules::GRAVITY / (HuntRules::TICK_RATE * HuntRules::TICK_RATE) as f64;

	for pair in frames[air..land].windows(3) {
		if pair[0].state != Some(HuskMotionState::Air)
			|| pair[2].state != Some(HuskMotionState::Air)
		{
			continue;
		}

		let one = pair[1].position - pair[0].position;
		let other = pair[2].position - pair[1].position;

		assert!((other.x - one.x).abs() < 1e-9);
		assert!((other.z - one.z).abs() < 1e-9);
		assert!((other.y - one.y + fall).abs() < 1e-9);
	}

	// The same seed plays the same escape, to the bit.
	let mut again = arena_sim(seed, room::arena_room());
	let repeated = play(&mut again, 9000);

	assert_eq!(frames.len(), repeated.len());

	for (one, other) in frames.iter().zip(&repeated) {
		assert_eq!(one.state, other.state);
		assert_eq!(one.support.to_bits(), other.support.to_bits());
		assert_eq!(one.position.x.to_bits(), other.position.x.to_bits());
		assert_eq!(one.position.y.to_bits(), other.position.y.to_bits());
		assert_eq!(one.position.z.to_bits(), other.position.z.to_bits());
		assert_eq!(one.wall, other.wall);
	}
}

#[test]
fn a_husk_never_plants_in_a_room_with_no_measured_wall() {
	// Open floor, walled none of it: the same hunt, and no escape.
	for seed in 0..16 {
		let mut sim = arena_sim(seed, room::empty_floor_room());
		let frames = play(&mut sim, 4000);

		assert!(
			frames.iter().all(|frame| frame.wall.is_none()),
			"seed {seed}"
		);
	}

	// A room nothing was seen in gives no wall either, for all that a husk
	// may cross it.
	let mut unknown = room::DrawnRoom::sized(80, 80, &[heights::FLOOR]).with_player(40, 20);
	unknown.unknown(0, 0, 80, 80);

	for seed in 0..16 {
		let mut sim = arena_sim(seed, unknown.build());
		let frames = play(&mut sim, 4000);

		assert!(
			frames.iter().all(|frame| frame.wall.is_none()),
			"seed {seed}"
		);
	}
}

#[test]
fn a_room_log_with_a_wall_escape_replays_to_the_same_outcome() {
	let seed = 0;
	let mut sim = arena_sim(seed, room::arena_room());
	let mut inputs = Vec::new();

	while !sim.is_over() && inputs.len() < 9000 {
		let input = idle();

		sim.step(&input);
		inputs.push(input);
	}

	let outcome = sim.outcome().expect("the hunt ends");
	let log = reapers_rules::HuntLog {
		inputs,
		plan: arena_plan(room::arena_room()),
		difficulty: reapers_rules::Difficulty::Normal,
		rules: reapers_rules::HuntLogRules::Current,
	};
	let bytes = log.encode();
	let decoded = reapers_rules::HuntLog::decode(&bytes).expect("a room log reads back");

	assert_eq!(bytes[0], 21, "a room log is written as the current version");
	assert_eq!(decoded, log);
	assert_eq!(
		reapers_rules::HuntSim::replay(
			seed,
			Vessel::Ape,
			reapers_rules::Rarity::Common,
			reapers_rules::Rarity::Common.ward(),
			&SimFor {
				seed,
				vessel: Vessel::Ape,
				..SimFor::default()
			}
			.stats(),
			&decoded,
		),
		Some(outcome),
	);

	// A room log from before wall escapes keeps its version and replays
	// under the rules it was recorded with: no plant, no wall draw.
	let legacy = reapers_rules::HuntLog {
		rules: reapers_rules::HuntLogRules::BeforeWallEscapes,
		..log.clone()
	};
	let older = legacy.encode();

	assert_eq!(
		older[0], 11,
		"a room log from before walls keeps version 11"
	);
	assert_eq!(&older[1..], &bytes[1..], "only the version byte differs");
	assert_eq!(reapers_rules::HuntLog::decode(&older), Ok(legacy.clone()));
	assert_eq!(legacy.encode_compact()[0], 13);
	assert_eq!(
		reapers_rules::HuntLog::decode(&legacy.encode_compact()),
		Ok(legacy.clone())
	);
	assert_eq!(arena_replay(seed, &legacy), Some(outcome));

	// A log with no room in it is written as it always was, and reads.
	let without = reapers_rules::HuntLog {
		plan: reapers_rules::HuntPlan {
			room: None,
			..log.plan.clone()
		},
		..log.clone()
	};
	let plain = without.encode();

	assert_eq!(plain[0], 17);
	assert_eq!(
		reapers_rules::HuntLog::decode(&plain).expect("a plain log reads back"),
		without
	);
	assert_eq!(without.encode_compact()[0], 20);
	assert_eq!(
		HuntLog::decode(&without.encode_compact()),
		Ok(without.clone())
	);

	// `without` was built with the current rules, and a log with no room
	// still writes version 17. A legacy no-room log has nothing for the wall
	// rule to change, but keeps the pre-fix soul and codex rules its version
	// named; the legacy no-room case below checks that.
	assert_eq!(without.rules, HuntLogRules::Current);
}

#[test]
#[allow(
	clippy::too_many_lines,
	reason = "one legacy recording and every shape it can still be written in"
)]
fn a_legacy_room_log_replays_without_wall_escapes() {
	// Seed 21's ape plants on the arena's wall at tick 2202 under the
	// current rules, and the escape changes how the hunt ends. The same
	// hunt recorded before walls could be used is the trace pinned below:
	// the base commit (d3e6e87) wrote these bytes and played this out.
	let seed = 21;
	let mut sim = arena_sim(seed, room::arena_room());
	let mut inputs = Vec::new();

	while !sim.is_over() && inputs.len() < 9000 {
		let input = idle();

		sim.step(&input);
		inputs.push(input);
	}

	let outcome = sim.outcome().expect("the hunt ends");
	let base = HuntOutcome {
		end: HuntEnd::Escaped(EscapeCause::Resolve),
		ambushed: false,
		ticks: 4017,
		deeds: HuntDeeds {
			holds: 4,
			parries: 0,
			max_cadence: 0,
		},
	};
	let current = HuntLog {
		inputs,
		plan: arena_plan(room::arena_room()),
		difficulty: reapers_rules::Difficulty::Normal,
		rules: HuntLogRules::Current,
	};
	let bytes = current.encode();

	assert_eq!(bytes[0], 21);
	assert_eq!(arena_replay(seed, &current), Some(outcome));

	// The current rules take the wall: the first plant, and the escape it
	// makes, are on the tape.
	let mut again = arena_sim(seed, room::arena_room());
	let frames = play(&mut again, 9000);
	let at = frames
		.iter()
		.position(|tick| tick.wall.is_some())
		.expect("the current husk plants on the wall");

	assert_eq!(at, 2202, "the first plant on this room and seed");
	assert_ne!(outcome, base, "the wall escape changes the hunt");

	// The same ticks under the rules they were recorded with: version 11,
	// the base commit's bytes, and the base commit's verdict. The base
	// hunt was 4017 ticks of the same idle input, so that is what it wrote.
	let legacy = HuntLog {
		inputs: vec![idle(); 4017],
		rules: HuntLogRules::BeforeWallEscapes,
		..current.clone()
	};
	let old_bytes = legacy.encode();

	assert_eq!(old_bytes[0], 11);
	assert_eq!(old_bytes.len(), 32_631);
	assert_eq!(digest(&old_bytes), 0x87af_a449_df0b_3959);

	let read = HuntLog::decode(&old_bytes).expect("a legacy room log reads back");

	assert_eq!(read, legacy);
	assert_eq!(read.rules, HuntLogRules::BeforeWallEscapes);
	assert_eq!(
		arena_replay(seed, &read),
		Some(base),
		"the legacy log lands where the base commit did"
	);
	assert_ne!(
		arena_replay(seed, &read),
		Some(outcome),
		"and not where the current rules land"
	);

	// Writing the read log again never turns a wall escape on behind it.
	assert_eq!(read.encode()[0], 11);
	assert_eq!(read.encode_compact()[0], 13);
	assert_eq!(HuntLog::decode(&read.encode_compact()), Ok(read.clone()));

	// A legacy recording with a moving eye keeps version 12 and 13, and
	// still reads under its own rules.
	let mut with_eye = read.clone();
	let first = with_eye.inputs[0].clone();

	with_eye.inputs[0] = first.with_eye(Eye::new(400, -100, 200));

	let eye_bytes = with_eye.encode();
	let eye_compact = with_eye.encode_compact();

	assert_eq!(eye_bytes[0], 12);
	assert_eq!(eye_compact[0], 13);
	assert_eq!(HuntLog::decode(&eye_bytes), Ok(with_eye.clone()));
	assert_eq!(HuntLog::decode(&eye_compact), Ok(with_eye.clone()));
	assert_eq!(
		HuntLog::decode(&eye_compact)
			.expect("the compact log")
			.rules,
		HuntLogRules::BeforeWallEscapes
	);

	// The current encoders still write the current versions, eye or not.
	let mut current_eye = current.clone();
	let first = current_eye.inputs[0].clone();

	current_eye.inputs[0] = first.with_eye(Eye::new(400, -100, 200));

	assert_eq!(current.encode_compact()[0], 23);
	assert_eq!(current_eye.encode()[0], 22);
	assert_eq!(current_eye.encode_compact()[0], 23);
	assert_eq!(HuntLog::decode(&current_eye.encode()), Ok(current_eye));

	// An old no-room eye log shared the pre-fix eye version's layout, and
	// an old no-room compact log shared the pre-fix compact one. Both still
	// read, keep the soul and set rules their generation had, and have
	// nothing for wall escapes to change.
	let mut plain_eye = current.clone();

	plain_eye.plan.room = None;

	let first = plain_eye.inputs[0].clone();

	plain_eye.inputs[0] = first.with_eye(Eye::new(400, -100, 200));

	let mut old_plain_eye = plain_eye.encode();
	let mut old_plain_compact = plain_eye.encode_compact();

	assert_eq!(old_plain_eye[0], 19);
	assert_eq!(old_plain_compact[0], 20);
	old_plain_eye[0] = 12;
	old_plain_compact[0] = 13;

	let read = HuntLog::decode(&old_plain_eye).expect("a legacy no-room eye log reads");
	let compact = HuntLog::decode(&old_plain_compact).expect("a legacy no-room compact log reads");

	assert_eq!(read.inputs, plain_eye.inputs);
	assert_eq!(compact.inputs, plain_eye.inputs);
	assert_eq!(read.rules, HuntLogRules::BeforeSoulAndSetFixes);
	assert_eq!(compact.rules, HuntLogRules::BeforeSoulAndSetFixes);
	assert_eq!(read.encode()[0], 15);
	assert_eq!(compact.encode_compact()[0], 16);

	// The legacy format is held to the same checks as the current one.
	let mut bad = old_bytes.clone();

	bad[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
	assert_eq!(HuntLog::decode(&bad), Err(HuntLogError::EndsMidPlan));

	let mut bad = old_bytes.clone();

	bad[9..13].copy_from_slice(&0_u32.to_le_bytes());
	assert_eq!(HuntLog::decode(&bad), Err(HuntLogError::BrokenRoom));

	let mut bad = old_bytes.clone();
	let end = bad.len();

	bad.truncate(end - 3);
	assert_eq!(HuntLog::decode(&bad), Err(HuntLogError::EndsMidTick));

	let mut bad = old_bytes;

	bad[0] = 24;
	assert_eq!(HuntLog::decode(&bad), Err(HuntLogError::UnsupportedVersion));
}

#[test]
fn furniture_between_the_husk_and_the_wall_stops_the_run() {
	// A chair in front of the face: it would have to run through the
	// chair to plant, so there is nothing to plant on from here.
	let mut drawn =
		room::DrawnRoom::sized(80, 80, &[heights::FLOOR, heights::CHAIR]).with_player(40, 20);
	drawn.wall(0, 60, 80, 1);
	let nav = room::nav_for(drawn.build(), Vessel::Ape);

	assert!(
		nav.wall_kick(standing(Vessel::Ape, 2.0)).is_some(),
		"the face is clear"
	);

	drawn.obstacle(36, 52, 8, 4, 88);
	let nav = room::nav_for(drawn.build(), Vessel::Ape);

	assert!(
		nav.wall_kick(standing(Vessel::Ape, 2.0)).is_none(),
		"the sofa is in the run"
	);
}
