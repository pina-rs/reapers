//! A husk that walks the room's grid.
//!
//! Where the phone read the room cell by cell, a husk on foot leaves the
//! slices behind: it walks the floor, crosses a desk, gathers at an edge
//! and leaps, all through [`HuskMotion`]. The hunt still decides when it
//! moves and why, from the same streams of chance; this decides where it
//! goes and how its body gets there.

use std::sync::Arc;

use super::HuntSim;
use crate::arts::ArtRules;
use crate::hunt::difficulty::Difficulty;
use crate::hunt::hunt_event::HuntEvent;
use crate::hunt::hunt_event::HuntPhase;
use crate::hunt::hunt_stats::HuntRules;
use crate::hunt::husk_pose::Footing;
use crate::hunt::husk_pose::HuskLocomotion;
use crate::hunt::husk_pose::HuskPose;
use crate::math;
use crate::room::HuskMotion;
use crate::room::HuskMotionState;
use crate::room::MotionPace;
use crate::room::RoomCellKind;
use crate::room::RoomGrid;
use crate::room::RoomNav;
use crate::room::RoomSpot;
use crate::room::RoomSpotKind;
use crate::room::WallKick;
use crate::seeded_random::SeededRandom;
use crate::seeded_random::mix_seed;
use crate::vec3::Vec3;
use crate::vec3::radians;
use crate::vec3::wrap_angle;
use crate::vessel::Gait;
use crate::vessel::Vessel;

/// A husk's body on the room's grid, and what the hunt has it doing.
#[derive(Clone, Debug)]
pub(super) struct Walker {
	motion: HuskMotion<'static, Arc<RoomNav>>,

	/// How big the body is against the vessel's own measurements.
	scale: f64,

	/// Whether it is on its way somewhere it chose. It rests when it gets
	/// there.
	walking: bool,

	/// Whether it is on its way down to open floor because it has to be:
	/// to charge, to shriek, or knocked off by wind. Nothing stops it
	/// until it is down, as nothing stops a leap.
	descending: bool,

	/// What the leap under way comes down on.
	landing: Footing,

	/// A stun wind dealt it in the air or on its way down, in ticks,
	/// served from the moment it is down.
	stun_on_landing: Option<i64>,

	/// A charge under way.
	dash: Option<Dash>,
}

/// A charge across the floor at the reaper.
#[derive(Clone, Copy, Debug)]
struct Dash {
	from: Vec3,
	to: Vec3,
	at: Vec3,
	heading: f64,
}

impl Walker {
	/// Where a walker's body draws its chance from: how long it gathers
	/// before a leap and how long it takes to stand after one.
	const MOTION_STREAM: i64 = 0xB0D1;

	/// A body for `vessel` in `room`, set down as near `start` as it fits
	/// and facing `heading`. Nothing for a vessel that does not walk, or a
	/// room with nowhere near `start` it can stand.
	pub(super) fn new(
		seed: i64,
		vessel: Vessel,
		room: &RoomGrid,
		difficulty: Difficulty,
		start: Vec3,
		heading: f64,
	) -> Option<Self> {
		if vessel.gait() != Gait::Ground {
			return None;
		}

		let mut profile = vessel.locomotion();

		profile.walk_speed *= difficulty.pace();
		profile.run_speed *= difficulty.pace();

		let scale = profile.body_height / (2.0 * vessel.half_height());
		let nav = Arc::new(RoomNav::for_hunt(
			room.clone(),
			profile,
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		));
		// It starts on the floor, as a husk that does not walk the grid
		// does, unless there is no floor near enough to stand on.
		let start = nav
			.standable_cell_near_where(start, 20, |cell| {
				nav.region_of(cell)
					.is_some_and(|region| region.height_centimetres == 0)
			})
			.map_or(start, |cell| {
				nav.grid.centre_of(nav.grid.x_of(cell), nav.grid.z_of(cell))
			});
		let random = SeededRandom::new(mix_seed(&[seed, Self::MOTION_STREAM]));
		let motion = HuskMotion::new(nav, random, Some(start), heading)?;

		Some(Self {
			motion,
			scale,
			walking: false,
			descending: false,
			landing: Footing::Open,
			stun_on_landing: None,
			dash: None,
		})
	}

	pub(super) fn grid(&self) -> &RoomGrid {
		&self.motion.nav.grid
	}

	/// The middle of the body.
	pub(super) fn position(&self) -> Vec3 {
		self.dash
			.map_or_else(|| self.motion.position(), |dash| dash.at)
	}

	pub(super) fn heading(&self) -> f64 {
		self.dash
			.map_or_else(|| self.motion.heading(), |dash| dash.heading)
	}

	/// Whether the body is in the air on a leap or a wall kick.
	pub(super) fn is_airborne(&self) -> bool {
		self.dash.is_none() && self.motion.state() == HuskMotionState::Air
	}

	/// Whether the body is gathering for a leap, in the air, or coming
	/// down from one.
	pub(super) fn is_leaping(&self) -> bool {
		self.dash.is_none()
			&& matches!(
				self.motion.state(),
				HuskMotionState::Crouch
					| HuskMotionState::Air
					| HuskMotionState::Land
					| HuskMotionState::Recover
			)
	}

	/// Whether it is in a move nothing the hunt does stops: a leap, or the
	/// way down it has to take.
	pub(super) fn committed(&self) -> bool {
		self.is_leaping() || self.descending
	}

	/// What the body stands on or behind: anything raised is a ledge, floor
	/// the eye cannot see is hidden, and the rest is open.
	pub(super) fn footing(&self) -> Footing {
		self.footing_of(self.motion.cell())
	}

	pub(super) const fn landing(&self) -> Footing {
		self.landing
	}

	fn footing_of(&self, cell: usize) -> Footing {
		let nav = &self.motion.nav;

		if nav
			.region_of(cell)
			.is_some_and(|region| region.height_centimetres > 0)
		{
			return Footing::Ledge;
		}

		let grid = &nav.grid;

		if grid.cell_at(grid.x_of(cell), grid.z_of(cell)).kind == RoomCellKind::Hidden {
			Footing::Hidden
		} else {
			Footing::Open
		}
	}

	/// How fast it is covering ground, in metres a second. A charge is
	/// told as its whole run over the `charge_ticks` it takes.
	pub(super) fn speed(&self, charge_ticks: i64) -> f64 {
		match self.dash {
			Some(dash) => {
				flat_length(dash.to - dash.from)
					/ (charge_ticks as f64 / HuntRules::TICK_RATE as f64)
			}
			None => self.motion.speed(),
		}
	}

	/// Where the husk is and what its body is doing, for the view.
	pub(super) fn pose(&self, vessel: Vessel) -> HuskPose {
		let leaping = self.is_leaping();
		let support_height = self.motion.support_height();
		let (state, state_fraction, next_foothold) = match self.dash {
			Some(dash) => (HuskMotionState::Run, 0.0, Some(dash.to)),
			None => {
				(
					self.motion.state(),
					self.motion.state_fraction(),
					self.motion.next_foothold(),
				)
			}
		};

		HuskPose {
			vessel,
			position: self.position(),
			heading: self.heading(),
			footing: if leaping {
				self.landing
			} else {
				self.footing()
			},
			leaping,
			ground: Some(support_height),
			scale: self.scale,
			locomotion: Some(HuskLocomotion {
				state,
				state_fraction,
				support_height,
				next_foothold,
			}),
			wall: if self.dash.is_some() {
				None
			} else {
				self.motion.wall_contact()
			},
		}
	}

	/// Moves the body on by a tick, and returns what a leap it has just
	/// gathered itself for comes down on.
	fn tick(&mut self) -> Option<Footing> {
		let before = self.motion.state();

		self.motion.tick();

		if self.motion.state() != HuskMotionState::Crouch || before == HuskMotionState::Crouch {
			return None;
		}

		let grid = self.grid();
		let landing = self.motion.next_foothold().map_or(Footing::Open, |to| {
			let (x, z) = (grid.cell_x_at(to.x, to.z), grid.cell_z_at(to.x, to.z));

			if grid.contains(x, z) {
				self.footing_of(grid.index_of(x, z))
			} else {
				Footing::Open
			}
		});

		self.landing = landing;

		Some(landing)
	}

	/// Where the nearest leap down from the surface it stands on lands:
	/// the leap whose take-off is nearest the body, to anything lower.
	/// Nothing on the floor, or on a surface with no way down.
	fn nearest_way_down(&self) -> Option<Vec3> {
		let nav = &self.motion.nav;
		let here = nav.region_of(self.motion.cell())?;
		let at = self.motion.position();
		let mut nearest: Option<(f64, usize)> = None;

		// The links come in take-off order, and only a nearer one replaces
		// the one found, so a tie goes to the lower take-off cell.
		for &link_index in &nav.links_by_region[here.id] {
			let link = &nav.links[link_index];
			let lower = nav
				.regions
				.get(link.to_region)
				.is_some_and(|region| region.height_centimetres < here.height_centimetres);

			if !lower {
				continue;
			}

			let take_off = nav
				.grid
				.centre_of(nav.grid.x_of(link.from_cell), nav.grid.z_of(link.from_cell));
			let dx = take_off.x - at.x;
			let dz = take_off.z - at.z;
			let dist_sq = dx * dx + dz * dz;

			if nearest.is_none_or(|(found, _)| dist_sq < found) {
				nearest = Some((dist_sq, link.to_cell));
			}
		}

		nearest.map(|(_, landing)| {
			nav.grid
				.centre_of(nav.grid.x_of(landing), nav.grid.z_of(landing))
		})
	}

	/// Whether the body has a way from where it stands to `target`.
	fn has_way_to(&self, target: Vec3) -> bool {
		self.motion.nav.has_path(self.motion.position(), target)
	}

	/// Sets off for the reaper, straight across the surface it stands on,
	/// to within [`HuntRules::CHARGE_METRES`]. It stops short of anything
	/// in the way rather than run through the sofa or up the desk.
	fn begin_dash(&mut self) {
		let from = self.motion.position();
		let away = flat_length(from);
		let goal = if away <= HuntRules::CHARGE_METRES {
			from
		} else {
			let near = HuntRules::CHARGE_METRES / away;

			Vec3::new(from.x * near, from.y, from.z * near)
		};
		let support = self.motion.support_height();
		let nav = &self.motion.nav;
		let steps = math::ceil_int(flat_length(goal - from) / (RoomGrid::CELL_METRES / 2.0)).max(1);
		let mut to = from;

		for step in 1..=steps {
			let point = from + (goal - from) * (step as f64 / steps as f64);
			let (x, z) = (
				nav.grid.cell_x_at(point.x, point.z),
				nav.grid.cell_z_at(point.x, point.z),
			);
			let level = nav.grid.contains(x, z).then(|| nav.grid.index_of(x, z));

			if !level
				.and_then(|cell| nav.support_height_of(cell))
				.is_some_and(|height| (height - support).abs() < 0.005)
			{
				break;
			}

			to = point;
		}

		self.motion.halt();
		self.walking = false;
		self.descending = false;
		self.dash = Some(Dash {
			from,
			to,
			at: from,
			heading: self.motion.heading(),
		});
	}

	/// Carries the charge on to `progress` of the way, the face turning to
	/// the reaper as it comes.
	fn advance_dash(&mut self, progress: f64) {
		let Some(dash) = &mut self.dash else {
			return;
		};
		let step = radians(HuntRules::TURN_DEGREES_PER_TICK);
		let toward = math::atan2(-dash.at.x, -dash.at.z);

		dash.at = dash.from + (dash.to - dash.from) * (progress * progress);
		dash.heading =
			wrap_angle(dash.heading + math::clamp(wrap_angle(toward - dash.heading), -step, step));
	}

	/// Ends a charge where it got to, the body set down there.
	fn end_dash(&mut self) {
		if let Some(dash) = self.dash.take() {
			self.motion.set_down(dash.at, dash.heading);
		}
	}

	/// Sets off at a wall the room measured, to plant on it and push off
	/// into the open.
	pub(super) fn begin_wall_kick(&mut self, kick: WallKick) {
		self.motion.go_to_wall_kick(kick, MotionPace::Run);
		self.walking = true;
		self.descending = false;
	}
}

/// How far `point` is from the player across the floor, or how long a
/// move is across it.
fn flat_length(point: Vec3) -> f64 {
	math::sqrt(point.x * point.x + point.z * point.z)
}

/// How much `spot` is worth to a walker `here` from the recorded `eye`. A
/// close player makes an away perch worth more; a far one makes a hiding
/// place at hand, or a perch that closes the gap, worth more. Every other
/// place keeps a weight of one, so the walker still varies.
fn furniture_weight(spot: &RoomSpot, here: f64, eye: Vec3) -> f64 {
	let preferred = if here < HuntRules::FURNITURE_CLOSE_METRES {
		spot.kind == RoomSpotKind::Perch
			&& flat_length(spot.point - eye) + 1e-9 >= here + HuntRules::FURNITURE_AWAY_METRES
	} else if here > HuntRules::FURNITURE_FAR_METRES {
		match spot.kind {
			RoomSpotKind::Perch => {
				flat_length(spot.point - eye) + 1e-9 <= here - HuntRules::FURNITURE_FORWARD_METRES
			}
			RoomSpotKind::Peek | RoomSpotKind::Hide => flat_length(spot.point - eye) <= here + 1e-9,
			RoomSpotKind::Open => false,
		}
	} else {
		false
	};

	if preferred {
		HuntRules::FURNITURE_PREFERENCE_WEIGHT
	} else {
		1.0
	}
}

#[cfg(test)]
fn furniture_weights(spots: &[RoomSpot], here: f64, eye: Vec3) -> Vec<f64> {
	spots
		.iter()
		.map(|spot| furniture_weight(spot, here, eye))
		.collect()
}

/// Picks a place by its weight without allocating a weight vector. The stream
/// is the cover stream, so the same seed and the same eye always choose the
/// same place.
#[cfg(test)]
fn pick_furniture(spots: &[RoomSpot], here: f64, eye: Vec3, random: &mut SeededRandom) -> usize {
	let total = spots
		.iter()
		.fold(0.0, |sum, spot| sum + furniture_weight(spot, here, eye));
	let mut roll = random.next_double() * total;

	for (index, spot) in spots.iter().enumerate() {
		roll -= furniture_weight(spot, here, eye);

		if roll < 0.0 {
			return index;
		}
	}

	spots.len().saturating_sub(1)
}

impl HuntSim {
	/// A husk that walks, in a room the phone read as a grid, walks it from
	/// as near where it would have stood as its body fits.
	pub(super) fn set_walker_down(&mut self) {
		let Some(room) = &self.plan.room else {
			return;
		};
		let start = Vec3::new(
			math::sin(self.bearing) * self.range,
			0.0,
			math::cos(self.bearing) * self.range,
		);

		self.walker = Walker::new(
			self.seed,
			self.vessel,
			room,
			self.difficulty,
			start,
			self.heading,
		);
		self.sync_walker();
	}

	/// Moves a husk that walks the room's grid by a tick, as
	/// [`move_husk`](Self::move_husk) moves one that does not.
	pub(super) fn walk(&mut self, events: &mut Vec<HuntEvent>) {
		let Some(walker) = self.walker.as_mut() else {
			return;
		};

		if walker.dash.is_some() && self.phase != HuntPhase::Charge {
			walker.end_dash();
		}

		if !walker.committed() {
			// Frozen, it does not even turn.
			if self.tick < self.frozen_until {
				self.halt();
				return;
			}

			if self.phase == HuntPhase::Charge {
				self.advance_dash();
				return;
			}

			// Drawing breath, a husk stops where it is and turns on the
			// reaper. Stunned, it does the same. One still backing off
			// after a charge gets clear first: it never stands nearer
			// than it keeps.
			let backing_off =
				walker.walking && flat_length(walker.position()) < HuntRules::NEAREST_METRES;

			if (self.phase == HuntPhase::Windup
				|| self.phase == HuntPhase::Shriek
				|| self.tick < self.staggered_until)
				&& !backing_off
			{
				self.halt();

				if let Some(walker) = self.walker.as_mut() {
					let at = walker.position();

					walker.motion.face(Vec3::new(-at.x, 0.0, -at.z));
				}
			} else if !walker.walking {
				let bolting = self.phase == HuntPhase::Fight
					&& self.next_bolt_tick >= 0
					&& self.tick >= self.next_bolt_tick;

				if bolting {
					self.bolt(events);
				} else if self.tick >= self.next_amble_tick {
					self.amble(events);
				}
			}
		}

		self.step_walker(events);
	}

	/// Brings a leap under way down, whatever else is going on.
	pub(super) fn continue_leap(&mut self, events: &mut Vec<HuntEvent>) {
		if self.walker.is_some() {
			self.step_walker(events);
		} else {
			self.continue_move();
		}
	}

	/// Moves the walker's body on a tick and takes stock: a leap it gathers
	/// for is told, a stun wind dealt it in the air is served once it is
	/// down, and a husk that got where it was going rests.
	fn step_walker(&mut self, events: &mut Vec<HuntEvent>) {
		let Some(walker) = self.walker.as_mut() else {
			return;
		};

		if walker.dash.is_some() {
			return;
		}

		let before = walker.motion.state();

		if let Some(landing) = walker.tick() {
			events.push(HuntEvent::Leapt(landing));
		}

		let touchdown =
			before == HuskMotionState::Air && walker.motion.state() == HuskMotionState::Land;

		let down =
			walker.motion.is_idle() || (!walker.is_leaping() && walker.footing() == Footing::Open);

		if walker.descending && down {
			walker.descending = false;
		}

		let stun = if walker.committed() {
			None
		} else {
			walker.stun_on_landing.take()
		};
		let arrived = walker.walking && walker.motion.is_idle();

		if arrived {
			walker.walking = false;
		}

		self.sync_walker();

		if touchdown {
			self.reward_tracked_leap(events);
		}

		if let Some(ticks) = stun
			&& self.fighting()
		{
			self.staggered_until = self.staggered_until.max(self.tick + ticks);
			self.stunned_until = self.staggered_until;
			self.next_bolt_tick = self.staggered_until;
			self.exposed_until = self
				.exposed_until
				.max(self.staggered_until + ArtRules::SHAKEN_TICKS);
		}

		if arrived {
			self.next_amble_tick = self.tick + self.rest_ticks();
		}
	}

	/// Copies where the walker is into the fields the rest of the hunt
	/// reads: its bearing, range and height, its heading, its footing, and
	/// whether it is in a move nothing stops.
	fn sync_walker(&mut self) {
		let Some(walker) = &self.walker else {
			return;
		};
		let at = walker.position();

		self.bearing = math::atan2(at.x, at.z);
		self.range = flat_length(at);
		self.height = at.y;
		self.heading = walker.heading();
		self.leaping = walker.committed();
		self.footing = walker.footing();
		self.to_footing = walker.landing();
	}

	/// Starts a charge across the floor.
	pub(super) fn begin_dash(&mut self) {
		if let Some(walker) = self.walker.as_mut() {
			walker.begin_dash();
		}

		self.sync_walker();
	}

	fn advance_dash(&mut self) {
		let progress = math::clamp(
			(self.tick - self.move_start) as f64 / self.move_ticks as f64,
			0.0,
			1.0,
		);

		if let Some(walker) = self.walker.as_mut() {
			walker.advance_dash(progress);
		}

		self.sync_walker();
	}

	/// Ends a charge where it got to.
	pub(super) fn end_dash(&mut self) {
		if let Some(walker) = self.walker.as_mut() {
			walker.end_dash();
		}

		self.sync_walker();
	}

	/// Stops a walker where it stands: in its tracks, unless it is in the
	/// air, when it lands first and goes no farther.
	pub(super) fn halt_walker(&mut self) {
		let Some(walker) = self.walker.as_mut() else {
			return;
		};

		walker.end_dash();

		let rest = walker.walking && !walker.is_leaping();

		walker.motion.halt();
		walker.descending = false;

		if rest {
			walker.walking = false;
		}

		self.sync_walker();

		if rest {
			self.next_amble_tick = self.tick + self.rest_ticks();
		}
	}

	/// Wind that catches a walker: it comes down off whatever it is on, and
	/// stands stunned for `ticks` once it is down.
	pub(super) fn gust_walker(&mut self, ticks: i64) {
		if !self.leaping && self.footing != Footing::Open {
			self.walk_down(false);
		}

		match self.walker.as_mut() {
			Some(walker) if walker.committed() => walker.stun_on_landing = Some(ticks),
			_ => self.halt(),
		}

		self.staggered_until = self.tick + ticks;
	}
}

impl HuntSim {
	/// An unhurried walk to open floor nearby. Now and then, where the room
	/// has somewhere better to be, it makes for a perch or a hiding place
	/// instead, the way a cat would.
	pub(super) fn amble_walking(&mut self) {
		if self.footing != Footing::Open {
			self.walk_down(true);
			return;
		}

		if self.tick >= self.exposed_until {
			let chance = if self.room_traversal {
				HuntRules::ROOM_AMBLE_FURNITURE_CHANCE
			} else {
				HuntRules::AMBLE_COVER_CHANCE
			};

			if let Some(spot) = self.try_pick_cover_spot(
				self.bearing,
				radians(HuntRules::COVER_SEARCH_DEGREES),
				0.0,
				chance,
			) {
				self.walk_to_spot(spot, MotionPace::Walk);
				return;
			}
		}

		let by = radians(
			self.path
				.next_range(-HuntRules::AMBLE_DEGREES, HuntRules::AMBLE_DEGREES),
		);
		let to_bearing = self.plan.clamp(self.bearing + by);
		let outward = self.path.next_range(0.0, 1.0);

		self.walk_out(to_bearing, outward, MotionPace::Walk);
	}

	/// A run to somewhere well away from where the reaper is aiming: to a
	/// perch or a hiding place when the room offers one, unless it is
	/// burning or the wind has shaken it, when it wants nothing but open
	/// floor.
	pub(super) fn bolt_walking(&mut self, events: &mut Vec<HuntEvent>) {
		if self.tick >= self.exposed_until {
			let chance = if self.room_traversal {
				HuntRules::ROOM_BOLT_FURNITURE_CHANCE
			} else {
				HuntRules::BOLT_COVER_CHANCE
			};

			if let Some(spot) = self.try_pick_cover_spot(
				self.bearing,
				radians(HuntRules::BOLT_MAX_DEGREES),
				radians(HuntRules::BOLT_MIN_DEGREES / 2.0),
				chance,
			) {
				self.walk_to_spot(spot, MotionPace::Run);
				events.push(HuntEvent::Relocating);
				return;
			}
		}

		let side = if self.path.next_chance(0.5) {
			1.0
		} else {
			-1.0
		};
		let by = radians(
			self.path
				.next_range(HuntRules::BOLT_MIN_DEGREES, HuntRules::BOLT_MAX_DEGREES),
		);
		// If one way runs out of room, it goes the other.
		let one_way = self.plan.clamp(self.bearing + side * by);
		let other_way = self.plan.clamp(self.bearing - side * by);
		let to_bearing = if wrap_angle(one_way - self.bearing).abs()
			>= wrap_angle(other_way - self.bearing).abs()
		{
			one_way
		} else {
			other_way
		};
		// It runs for the far half of the floor it keeps to.
		let outward = self.path.next_range(0.5, 1.0);

		// A measured wall at hand is a way out of the corner: it runs at
		// its face and kicks off into the open instead.
		if self.bolt_off_wall() {
			events.push(HuntEvent::Relocating);
			return;
		}

		self.walk_out(to_bearing, outward, MotionPace::Run);
		events.push(HuntEvent::Relocating);
	}

	/// Sets off at a measured wall at hand: the room lends the husk a
	/// surface to plant on and a landing in the open, and it takes it
	/// rather than running along the wall.
	///
	/// The wall's own chance is drawn only where a face is there to kick
	/// off, so a room with no measured wall costs no draw and plays exactly
	/// as it always did. A log from before wall escapes draws no chance at
	/// all and plays as its husk did then. Returns whether it set off at
	/// one.
	fn bolt_off_wall(&mut self) -> bool {
		if !self.wall_escapes {
			return false;
		}

		let kick = {
			let Some(walker) = &self.walker else {
				return false;
			};
			let nav = &walker.motion.nav;
			let at = walker.position();
			let Some(kick) = nav.wall_kick(at) else {
				return false;
			};

			// It keeps to its arc and to the room it keeps about the
			// reaper, and it does not come away from the wall any nearer
			// the reaper than it set off.
			let landing = kick.landing();
			let away = math::sqrt(landing.x * landing.x + landing.z * landing.z);
			let here = math::sqrt(at.x * at.x + at.z * at.z);

			if !self.plan.contains(math::atan2(landing.x, landing.z))
				|| away > nav.range
				|| away + HuntRules::WALL_CLOSER_METRES < here
			{
				return false;
			}

			kick
		};

		if !self.walls.next_chance(HuntRules::WALL_ESCAPE_CHANCE) {
			return false;
		}

		if let Some(walker) = self.walker.as_mut() {
			walker.begin_wall_kick(kick);
		}

		self.sync_walker();

		true
	}

	/// Comes down off a ledge, or out from behind cover, onto open floor in
	/// front of it. A husk that `may_stay` is only ready to move, and may
	/// settle down where it is a while longer, or comes down anywhere in
	/// front. One that may not takes the nearest way down, a surface at a
	/// time, and is on its way down until it is down.
	///
	/// Returns whether it stays or has a way down. A husk with no way down
	/// stays where it is, and rests before it tries again.
	pub(super) fn walk_down(&mut self, may_stay: bool) -> bool {
		if may_stay && self.cover.next_chance(HuntRules::STAY_COVER_CHANCE) {
			self.next_amble_tick = self.tick + self.rest_ticks();
			return true;
		}

		let to_bearing = self
			.plan
			.clamp(self.bearing + radians(self.cover.next_range(-20.0, 20.0)));
		let outward = self.cover.next_range(0.2, 0.8);
		let nearest = if may_stay {
			None
		} else {
			self.walker.as_ref().and_then(Walker::nearest_way_down)
		};
		let target = nearest.unwrap_or_else(|| self.open_floor_near(to_bearing, outward));
		let Some(walker) = self.walker.as_mut() else {
			return false;
		};

		if !walker.has_way_to(target) {
			self.next_amble_tick = self.tick + self.rest_ticks();
			return false;
		}

		walker.motion.go_to(target, MotionPace::Run);
		walker.walking = true;
		walker.descending = !may_stay;
		self.sync_walker();

		true
	}

	fn walk_to_spot(&mut self, spot: RoomSpot, pace: MotionPace) {
		if let Some(walker) = self.walker.as_mut() {
			walker.motion.go_to_spot(spot, pace);
			walker.walking = true;
		}
	}

	/// Walks, or runs, to the open floor nearest `outward` of the way
	/// across the band it keeps to along `to_bearing`.
	fn walk_out(&mut self, to_bearing: f64, outward: f64, pace: MotionPace) {
		let target = self.open_floor_near(to_bearing, outward);

		if let Some(walker) = self.walker.as_mut() {
			walker.motion.go_to(target, pace);
			walker.walking = true;
		}
	}

	/// The open floor nearest `outward` of the way from
	/// [`HuntRules::STAGING_NEAR_METRES`] to
	/// [`HuntRules::STAGING_FAR_METRES`] along `bearing`: floor the eye
	/// can see, no nearer than [`HuntRules::NEAREST_METRES`]. Where the
	/// room has none, the place itself, for the body to get as near as it
	/// can.
	fn open_floor_near(&self, bearing: f64, outward: f64) -> Vec3 {
		let metres = HuntRules::STAGING_NEAR_METRES
			+ outward * (HuntRules::STAGING_FAR_METRES - HuntRules::STAGING_NEAR_METRES);
		let aim = Vec3::new(
			math::sin(bearing) * metres,
			0.0,
			math::cos(bearing) * metres,
		);
		let Some(walker) = &self.walker else {
			return aim;
		};
		let mut nearest = aim;
		let mut nearest_dist_sq = f64::INFINITY;

		// Spots come in cell order, and only a nearer one replaces the
		// one found, so a tie goes to the lower cell.
		for spot in walker.motion.nav.open_spots() {
			let dx = spot.point.x - aim.x;
			let dz = spot.point.z - aim.z;
			let dist_sq = dx * dx + dz * dz;

			if dist_sq < nearest_dist_sq {
				nearest_dist_sq = dist_sq;
				nearest = spot.point;
			}
		}

		nearest
	}

	/// Checks whether any perch, peek or hiding place qualifies within
	/// `[beyond, within]` radians of `around`, rolls `chance` on the cover
	/// stream only if at least one qualifies, and selects one without
	/// allocating a candidate or weight vector.
	fn try_pick_cover_spot(
		&mut self,
		around: f64,
		within: f64,
		beyond: f64,
		chance: f64,
	) -> Option<RoomSpot> {
		let walker = self.walker.as_ref()?;
		let nav = &walker.motion.nav;
		let current_cell = walker.motion.cell();
		let here_region = nav.region_of(current_cell)?;
		let reachable = nav.reachable_slice(here_region.id)?;
		let farthest = HuntRules::STAGING_FAR_METRES + HuntRules::HIDE_BEYOND;
		let farthest_sq = farthest * farthest;
		let lowest = math::round(HuntRules::LOWEST_LEDGE * 100.0);
		// A room hunt searches from the eye recorded on this tick, and keeps
		// a place no nearer the player than the husk may ever stand. An
		// older log searches from the stance's origin, as its walker did.
		let room_traversal = self.room_traversal;
		let eye = self.eye.point();
		let origin = if room_traversal { eye } else { Vec3::ZERO };
		let walker_pos = walker.position();
		let around = if room_traversal {
			math::atan2(walker_pos.x - origin.x, walker_pos.z - origin.z)
		} else {
			around
		};
		let here = flat_length(walker_pos - eye);
		let plan = &self.plan;

		let matches = |spot: &RoomSpot| -> bool {
			if spot.cell == current_cell {
				return false;
			}
			let offset = spot.point - origin;
			let dist_sq = offset.x * offset.x + offset.z * offset.z;
			if dist_sq > farthest_sq {
				return false;
			}
			if room_traversal && math::sqrt(dist_sq) < HuntRules::NEAREST_METRES {
				return false;
			}
			let Some(region) = nav.region_of(spot.cell) else {
				return false;
			};
			if !reachable.get(region.id).copied().unwrap_or(false)
				|| (spot.kind == RoomSpotKind::Perch && region.height_centimetres < lowest)
			{
				return false;
			}
			let bearing = math::atan2(offset.x, offset.z);
			let away = wrap_angle(bearing - around).abs();

			away <= within && away >= beyond && plan.contains(bearing)
		};

		let spots = nav.non_open_spots();
		let mut count = 0_usize;
		let mut total_weight = 0.0;

		for spot in spots {
			if matches(spot) {
				count += 1;
				if room_traversal {
					total_weight += furniture_weight(spot, here, eye);
				}
			}
		}

		if count == 0 || !self.cover.next_chance(chance) {
			return None;
		}

		if !room_traversal {
			let chosen = self.cover.next_index(count);
			let mut seen = 0_usize;
			for spot in spots {
				if matches(spot) {
					if seen == chosen {
						return Some(*spot);
					}
					seen += 1;
				}
			}
			return None;
		}

		let mut roll = self.cover.next_double() * total_weight;
		let mut last = None;
		for spot in spots {
			if matches(spot) {
				last = Some(*spot);
				roll -= furniture_weight(spot, here, eye);
				if roll < 0.0 {
					return Some(*spot);
				}
			}
		}

		last
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn spot(kind: RoomSpotKind, x: f64, z: f64) -> RoomSpot {
		RoomSpot {
			kind,
			cell: 0,
			level_index: 0,
			point: Vec3::new(x, 0.0, z),
			facing: None,
		}
	}

	#[test]
	fn a_close_player_makes_an_away_perch_preferred() {
		let spots = [
			spot(RoomSpotKind::Perch, 0.0, 1.8),
			spot(RoomSpotKind::Perch, 0.0, 2.6),
			spot(RoomSpotKind::Peek, 1.0, 2.0),
		];
		let weights = furniture_weights(&spots, 2.0, Vec3::ZERO);

		assert_eq!(weights, [1.0, 3.0, 1.0]);
	}

	#[test]
	fn a_far_player_makes_cover_at_hand_or_a_forward_perch_preferred() {
		let spots = [
			spot(RoomSpotKind::Perch, 0.0, 3.8),
			spot(RoomSpotKind::Perch, 0.0, 2.8),
			spot(RoomSpotKind::Peek, 0.0, 4.0),
			spot(RoomSpotKind::Hide, 0.0, 4.5),
		];
		let weights = furniture_weights(&spots, 4.0, Vec3::ZERO);

		assert_eq!(weights, [1.0, 3.0, 3.0, 1.0]);
	}

	#[test]
	fn the_same_seed_and_eye_choose_the_same_place_near_and_far() {
		let spots = [
			spot(RoomSpotKind::Perch, 0.0, 1.8),
			spot(RoomSpotKind::Perch, 0.0, 2.6),
			spot(RoomSpotKind::Peek, 0.0, 2.0),
			spot(RoomSpotKind::Perch, 0.0, 3.8),
		];

		let mut differed = false;

		for seed in 0..64 {
			let mut near = SeededRandom::new(seed);
			let mut near_again = SeededRandom::new(seed);
			let mut far = SeededRandom::new(seed);
			let near_choice = pick_furniture(&spots, 2.0, Vec3::ZERO, &mut near);
			let far_choice = pick_furniture(&spots, 4.0, Vec3::ZERO, &mut far);

			assert_eq!(
				near_choice,
				pick_furniture(&spots, 2.0, Vec3::ZERO, &mut near_again),
				"seed {seed}"
			);
			differed |= near_choice != far_choice;
		}

		assert!(
			differed,
			"the range the player is at changes where the walker goes"
		);

		// A close player's weight is on the away perch, and a far player's
		// on the forward perch and the cover at hand.
		let near = furniture_weights(&spots, 2.0, Vec3::ZERO);
		let far = furniture_weights(&spots, 4.0, Vec3::ZERO);

		assert_ne!(near, far);
	}
}
