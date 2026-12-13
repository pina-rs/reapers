//! A wall-assisted escape: the run at a measured wall, the plant, and the
//! push-off into the open.
//!
//! A husk has nowhere to leap from on open floor. A wall the phone measured
//! cell by cell is a surface it can plant a foot on: it runs at the face,
//! stops against it, and pushes off into the open, leaving from the height
//! of its own hip rather than from the floor. The arc is solved by
//! [`Leap`], so it clears the room exactly as every other leap does, and it
//! is no faster than the husk's own widest level leap: the wall lends it
//! reach, never speed.
//!
//! Every face here is a cell the scan read as [`RoomCellKind::Wall`], with
//! the floor cell it stands over beside it. A top that is merely high
//! enough to hide behind is an [`RoomCellKind::Obstacle`], not a wall, and
//! an unscanned cell or the edge of the grid is not one either. Nothing is
//! derived once per hunt: a face is looked for only when a husk is ready to
//! use one, so a room with no walls costs nothing.

use crate::math;
use crate::room::leap::Leap;
use crate::room::leap::LeapRules;
use crate::room::locomotion_profile::LocomotionProfile;
use crate::room::room_grid::RoomCellKind;
use crate::room::room_grid::RoomGrid;
use crate::room::room_nav::ORTHOGONAL_NEIGHBOURS;
use crate::room::room_nav::RoomNav;
use crate::vec3::Vec3;
use crate::vec3::radians;

/// The fixed numbers of a wall-assisted escape.
pub struct WallKickRules;

impl WallKickRules {
	/// The apex of a push-off above the plant, in metres. It hops, as a
	/// level leap does, so the extra height the wall gives is spent on the
	/// way down.
	pub const CLEARANCE: f64 = LeapRules::LEVEL_CLEARANCE;
	/// The most the push-off may turn from square out of the wall, either
	/// side. It lands away from the wall, never along it.
	pub const MAX_AWAY_DEGREES: f64 = 62.0;
	/// How far from a wall a husk may set off and still call it a run.
	pub const MAX_RUN_METRES: f64 = 2.5;
	/// How many cells of measured wall a face needs in a row, itself
	/// included: a wall to plant on, not the end of one.
	pub const MIN_FACE_CELLS: i64 = 3;
	/// The shortest flight worth making. Shorter than this it is a step.
	pub const MIN_GAP_METRES: f64 = 0.45;
	/// The shortest run at a wall worth making. Shorter than this it is a
	/// step, not a run.
	pub const MIN_RUN_METRES: f64 = 0.7;
	/// How high up the wall the plant reaches, as a share of the body's
	/// height: a foot at the hip, not a climb.
	pub const PLANT_SHARE: f64 = 0.4;
	/// How far to the side of the plant a run may pass. Wider than this
	/// and it is running at the corner of a wall, not its face.
	pub const RUN_LATERAL_METRES: f64 = 0.35;
	/// How far the plant's middle stands out from the wall's face: its
	/// foot radius and a centimetre, so no part of the body is inside the
	/// wall.
	pub const STANDOFF_GAP: f64 = 0.01;

	/// The fastest a husk may leave a wall, in metres a second: the speed
	/// its own widest level leap needs.
	///
	/// A level leap crosses [`LocomotionProfile::leaps_across`] in the
	/// time gravity gives an arc that rises [`LeapRules::LEVEL_CLEARANCE`]
	/// and falls it again, so that is the speed the body can carry into
	/// any leap it makes.
	pub fn launch_speed(profile: &LocomotionProfile) -> f64 {
		let rise = math::sqrt(2.0 * LeapRules::LEVEL_CLEARANCE / LeapRules::GRAVITY);

		profile.leaps_across / (2.0 * rise)
	}

	/// How long a push-off from `plant_height` up the wall stays in the
	/// air, in seconds: up [`WallKickRules::CLEARANCE`] over the plant,
	/// and down to the floor.
	pub fn flight_seconds(plant_height: f64) -> f64 {
		let clearance = Self::CLEARANCE.max(0.0);

		math::sqrt(2.0 * clearance / LeapRules::GRAVITY)
			+ math::sqrt(2.0 * (clearance + plant_height.max(0.0)) / LeapRules::GRAVITY)
	}

	/// The farthest a push-off from `plant_height` up the wall may carry
	/// the body, in metres: as far as its own launch speed keeps it in the
	/// air.
	pub fn max_gap(profile: &LocomotionProfile, plant_height: f64) -> f64 {
		Self::launch_speed(profile) * Self::flight_seconds(plant_height)
	}

	/// The nearest a landing may fall to the wall's face, in metres: a
	/// foot radius and a cell, so it comes down with its feet clear of the
	/// wall rather than at the foot it planted.
	pub fn min_landing(profile: &LocomotionProfile) -> f64 {
		profile.foot_radius + RoomGrid::CELL_METRES
	}
}

/// The point on a wall's face a husk's foot is planted on, and the way out
/// of it, for a view to brace the leg and lean the body by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallContact {
	/// The point on the face under the foot, in the hunt's frame.
	pub point: Vec3,

	/// The unit horizontal direction out of the wall, across the floor.
	pub normal: Vec3,

	/// How high above the feet's surface the plant sits, in metres.
	pub height: f64,
}

/// One wall-assisted escape the room offers: the face to plant on, the
/// push-off from it, and where the body comes down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallKick {
	/// The point on the wall's face the foot plants on.
	pub contact: Vec3,

	/// The unit horizontal direction out of the wall, across the floor.
	pub normal: Vec3,

	/// The floor cell the plant stands over, and the grid's level it
	/// stands at.
	pub floor_cell: usize,
	pub level_index: u8,

	/// How high that floor is, in metres from the player's eye.
	pub support: f64,

	/// How high above that floor the plant sits, in metres.
	pub plant_height: f64,

	/// The cell the body comes down on.
	pub to_cell: usize,

	/// The ballistic arc from the plant to the landing.
	pub leap: Leap,

	/// How far the flight carries the middle of the body, across the
	/// floor, in metres.
	pub gap_metres: f64,
}

impl WallKick {
	/// The middle of the body at the plant: where the push-off starts.
	pub const fn launch(&self) -> Vec3 {
		self.leap.from
	}

	/// Where the middle of the body comes down.
	pub const fn landing(&self) -> Vec3 {
		self.leap.to
	}

	/// The whole number of ticks the flight takes.
	pub const fn ticks(&self) -> i64 {
		self.leap.ticks
	}

	/// The way the push-off goes, as a horizontal unit vector.
	pub fn direction(&self) -> Vec3 {
		Vec3::new(
			self.leap.to.x - self.leap.from.x,
			0.0,
			self.leap.to.z - self.leap.from.z,
		)
		.normalized()
	}

	/// The foot's plant, for a view to brace it against the wall.
	pub const fn contact(&self) -> WallContact {
		WallContact {
			point: self.contact,
			normal: self.normal,
			height: self.plant_height,
		}
	}
}

impl RoomNav {
	/// The wall-assisted escape the room offers a body standing at `from`,
	/// or nothing.
	///
	/// It looks for a measured wall close enough to run at, with floor at
	/// the body's own level and in the body's own surface beside its face,
	/// and a run of wall long enough to be a face rather than a corner.
	/// The husk must be far enough back from the face that the run reads as
	/// one and square enough to it that the run is at the face.
	///
	/// Every such face offers a push-off: the farthest standable cell of
	/// that same surface the flight can reach, at least
	/// [`WallKickRules::min_landing`] out from the face and no more
	/// than [`WallKickRules::MAX_AWAY_DEGREES`] off square, in open floor
	/// the eye can see. The flight must clear the room, keep the husk's own
	/// distance from the reaper, and be no faster than its widest leap. Of
	/// those, the one whose landing comes down farthest from the reaper is
	/// the escape, and the lower cells break a tie.
	///
	/// Everything is whole cells and [`crate::math`], so the same room and
	/// the same place give the same kick wherever the rules run.
	pub fn wall_kick(&self, from: Vec3) -> Option<WallKick> {
		let profile = &self.profile;

		if !self.has_walls || profile.flies() || profile.leaps_across <= 0.0 {
			return None;
		}

		let start = self.cell_of(from)?;
		let level_index = self.level_of(start);

		if level_index < 0 {
			return None;
		}

		let region = self.region_of(start)?.id;
		let standoff = profile.foot_radius + WallKickRules::STANDOFF_GAP;
		let reach =
			math::ceil_int((WallKickRules::MAX_RUN_METRES + standoff) / RoomGrid::CELL_METRES);
		let (start_x, start_z) = (self.grid.x_of(start), self.grid.z_of(start));
		let mut best: Option<WallKick> = None;

		for dz in -reach..=reach {
			for dx in -reach..=reach {
				let (wall_x, wall_z) = (start_x + dx, start_z + dz);

				if !self.grid.contains(wall_x, wall_z)
					|| self.grid.cell_at(wall_x, wall_z).kind != RoomCellKind::Wall
				{
					continue;
				}

				for (face_dx, face_dz) in ORTHOGONAL_NEIGHBOURS {
					let (floor_x, floor_z) = (wall_x + face_dx, wall_z + face_dz);

					if !self.grid.contains(floor_x, floor_z) {
						continue;
					}

					let floor_cell = self.grid.index_of(floor_x, floor_z);

					if self.level_of(floor_cell) != level_index {
						continue;
					}

					let Some(floor_region) = self.region_of(floor_cell) else {
						continue;
					};

					if floor_region.id != region {
						continue;
					}

					let Some(kick) = self.kick_off_face(
						from,
						wall_x,
						wall_z,
						face_dx,
						face_dz,
						floor_cell,
						level_index,
						region,
					) else {
						continue;
					};

					if best.is_none_or(|found| is_better_escape(&kick, &found)) {
						best = Some(kick);
					}
				}
			}
		}

		best
	}

	/// The push-off a body at `from` can make from one face of a measured
	/// wall, or nothing when the run or the landing is not one.
	#[allow(
		clippy::too_many_arguments,
		reason = "one face reads the body, the wall and the floor beside it"
	)]
	fn kick_off_face(
		&self,
		from: Vec3,
		wall_x: i64,
		wall_z: i64,
		face_dx: i64,
		face_dz: i64,
		floor_cell: usize,
		level_index: i8,
		region: usize,
	) -> Option<WallKick> {
		let profile = &self.profile;
		let support = self.support_height_of(floor_cell)?;
		let half_height = profile.half_height();
		let normal = self
			.grid
			.world_direction(Vec3::new(face_dx as f64, 0.0, face_dz as f64));
		let wall = self.grid.centre_of(wall_x, wall_z);
		let face = Vec3::new(
			wall.x + normal.x * RoomGrid::CELL_METRES / 2.0,
			0.0,
			wall.z + normal.z * RoomGrid::CELL_METRES / 2.0,
		);
		let standoff = profile.foot_radius + WallKickRules::STANDOFF_GAP;
		let along = (from.x - face.x) * normal.x + (from.z - face.z) * normal.z;
		let run = along - standoff;
		let tangent = Vec3::new(-normal.z, 0.0, normal.x);
		let across = (from.x - face.x) * tangent.x + (from.z - face.z) * tangent.z;

		if run < WallKickRules::MIN_RUN_METRES
			|| run > WallKickRules::MAX_RUN_METRES
			|| across.abs() > WallKickRules::RUN_LATERAL_METRES
			|| self.wall_run_cells(wall_x, wall_z, -face_dz, face_dx)
				< WallKickRules::MIN_FACE_CELLS
		{
			return None;
		}

		let plant_height = WallKickRules::PLANT_SHARE * profile.body_height;
		let contact = Vec3::new(face.x, support + plant_height, face.z);
		let launch = Vec3::new(
			face.x + normal.x * standoff,
			support + plant_height + half_height,
			face.z + normal.z * standoff,
		);

		// The whole body has to stand against the face: where the plant
		// reaches past the top of what was measured, there is nothing to
		// push off.
		let top = (self.grid.top_centimetres_at(wall_x, wall_z)
			- i64::from(self.grid.eye_height_centimetres)) as f64
			/ 100.0;

		if launch.y + half_height > top - 1e-9 {
			return None;
		}

		// The run goes over its own floor, with nothing standing in the
		// way, and never nearer the reaper than the husk keeps.
		if !self.runs_clear(from, launch, level_index) || !self.keeps_clear(from, launch) {
			return None;
		}

		let (landing, leap) =
			self.wall_landing(&launch, &contact, normal, level_index, region, plant_height)?;

		Some(WallKick {
			contact,
			normal,
			floor_cell,
			level_index: level_index as u8,
			support,
			plant_height,
			to_cell: self.cell_of(landing)?,
			leap,
			gap_metres: flat_distance(launch, landing),
		})
	}

	/// The cell under a point of the hunt's frame, or nothing outside the
	/// grid.
	fn cell_of(&self, point: Vec3) -> Option<usize> {
		let x = self.grid.cell_x_at(point.x, point.z);
		let z = self.grid.cell_z_at(point.x, point.z);

		self.grid.contains(x, z).then(|| self.grid.index_of(x, z))
	}

	/// How many cells of measured wall run along `tangent` through a wall
	/// cell, itself included, capped once [`WallKickRules::MIN_FACE_CELLS`]
	/// is reached.
	fn wall_run_cells(&self, wall_x: i64, wall_z: i64, tangent_x: i64, tangent_z: i64) -> i64 {
		let mut cells = 1;

		for side in [1, -1] {
			let mut step = 1;

			loop {
				let x = wall_x + side * tangent_x * step;
				let z = wall_z + side * tangent_z * step;

				if !self.grid.contains(x, z) || self.grid.cell_at(x, z).kind != RoomCellKind::Wall {
					break;
				}

				cells += 1;
				if cells >= WallKickRules::MIN_FACE_CELLS {
					return cells;
				}
				step += 1;
			}
		}

		cells
	}

	/// Whether a straight run from `from` to `to` crosses only floor at
	/// `level_index`, sampled every half cell: no sofa, no table and no
	/// step between the husk and the wall it runs at.
	fn runs_clear(&self, from: Vec3, to: Vec3, level_index: i8) -> bool {
		let away_x = to.x - from.x;
		let away_z = to.z - from.z;
		let distance = math::sqrt(away_x * away_x + away_z * away_z);
		let steps = math::ceil_int(distance / (RoomGrid::CELL_METRES / 2.0)).max(1);
		let level = level_index as u8;

		for step in 0..=steps {
			let along = step as f64 / steps as f64;
			let x = from.x + away_x * along;
			let z = from.z + away_z * along;
			let (cell_x, cell_z) = (self.grid.cell_x_at(x, z), self.grid.cell_z_at(x, z));

			if !self.grid.contains(cell_x, cell_z)
				|| self.grid.cell_at(cell_x, cell_z).level() != Some(level)
			{
				return false;
			}
		}

		true
	}

	/// Whether a straight line from `from` to `to` keeps the husk's own
	/// distance from the reaper, sampled every 10 centimetres.
	fn keeps_clear(&self, from: Vec3, to: Vec3) -> bool {
		let away_x = to.x - from.x;
		let away_z = to.z - from.z;
		let distance = math::sqrt(away_x * away_x + away_z * away_z);
		let steps = math::ceil_int(distance / RoomGrid::CELL_METRES).max(1);

		for step in 0..=steps {
			let along = step as f64 / steps as f64;
			let x = from.x + away_x * along;
			let z = from.z + away_z * along;

			if x * x + z * z < self.near_metres * self.near_metres {
				return false;
			}
		}

		true
	}

	/// The farthest standable cell of the surface the push-off from
	/// `launch` reaches, or nothing where the room offers no safe landing.
	#[allow(
		clippy::too_many_arguments,
		reason = "the landing reads the plant, the face and the flight"
	)]
	fn wall_landing(
		&self,
		launch: &Vec3,
		contact: &Vec3,
		normal: Vec3,
		level_index: i8,
		region: usize,
		plant_height: f64,
	) -> Option<(Vec3, Leap)> {
		let profile = &self.profile;
		let half_height = profile.half_height();
		let launch_speed = WallKickRules::launch_speed(profile);
		let max_speed = launch_speed + 1e-9;
		let min_landing = WallKickRules::min_landing(profile);
		let farthest = launch_speed * WallKickRules::flight_seconds(plant_height);
		let range_sq = self.range * self.range;
		let target_region = i16::try_from(region).ok()?;
		let reach = math::ceil_int(farthest / RoomGrid::CELL_METRES) + 1;
		let (at_x, at_z) = (
			self.grid.cell_x_at(launch.x, launch.z),
			self.grid.cell_z_at(launch.x, launch.z),
		);
		let away_cosine = math::cos(radians(WallKickRules::MAX_AWAY_DEGREES));
		let mut best: Option<(f64, usize, Vec3, Leap)> = None;

		for dz in -reach..=reach {
			for dx in -reach..=reach {
				let (x, z) = (at_x + dx, at_z + dz);

				if !self.grid.contains(x, z) {
					continue;
				}

				let cell = self.grid.index_of(x, z);

				if !self.standable[cell]
					|| self.level_of(cell) != level_index
					|| self.region[cell] != target_region
					|| self.grid.cell_at(x, z).kind != RoomCellKind::Walkable
				{
					continue;
				}

				let point = self.grid.centre_of(x, z);
				let to = Vec3::new(point.x, point.y + half_height, point.z);
				let gap = flat_distance(*launch, to);

				// It comes down in the room it keeps about the reaper: no
				// farther out than it ever goes.
				if gap < WallKickRules::MIN_GAP_METRES
					|| gap > farthest + 1e-9
					|| point.x * point.x + point.z * point.z > range_sq
				{
					continue;
				}

				// The farthest flight the wall gives, and the lower cell
				// where two are as far. Skip raycasts and arc solving if
				// this candidate cannot beat the best already found.
				if best.as_ref().is_some_and(|&(found, found_cell, ..)| {
					let cmp = gap.total_cmp(&found);
					cmp.is_lt() || (cmp.is_eq() && cell >= found_cell)
				}) {
					continue;
				}

				let out = (to.x - contact.x) * normal.x + (to.z - contact.z) * normal.z;

				if out < min_landing {
					continue;
				}

				let toward = (to.x - launch.x) * normal.x + (to.z - launch.z) * normal.z;

				if toward / gap < away_cosine {
					continue;
				}

				// The landing is open floor the reaper can see, and the
				// flight keeps the husk's distance from them.
				if self.grid.hides(to) || !self.keeps_clear(*launch, to) {
					continue;
				}

				let Some(leap) = Leap::solve(
					*launch,
					to,
					&self.grid,
					half_height,
					Some(WallKickRules::CLEARANCE),
				) else {
					continue;
				};

				if leap.horizontal_speed() > max_speed {
					continue;
				}

				best = Some((gap, cell, to, leap));
			}
		}

		best.map(|(_, _, to, leap)| (to, leap))
	}
}

/// Whether `one` is the better escape of the two: it comes down farther
/// from the reaper, then flies farther from the wall, then on the lower
/// cells.
fn is_better_escape(one: &WallKick, other: &WallKick) -> bool {
	let far = |kick: &WallKick| {
		let point = kick.landing();

		point.x * point.x + point.z * point.z
	};

	far(one)
		.total_cmp(&far(other))
		.then(one.gap_metres.total_cmp(&other.gap_metres))
		.then(other.to_cell.cmp(&one.to_cell))
		.then(other.floor_cell.cmp(&one.floor_cell))
		.is_gt()
}

/// How far apart two places are, across the floor.
fn flat_distance(from: Vec3, to: Vec3) -> f64 {
	let away_x = to.x - from.x;
	let away_z = to.z - from.z;

	math::sqrt(away_x * away_x + away_z * away_z)
}
