//! The room as it looks from where the player stands.

use reapers_rules::degrees;
use reapers_rules::wrap_angle;

use crate::depth_frame::DepthFrame;
use crate::math;

/// The room as it looks from where the player stands: how far away the
/// nearest thing standing in it is, in every direction the camera saw.
///
/// It is what lets a husk go behind the counter and be hidden by it. The
/// phone only ever turns where the player stands, so a picture taken while
/// the sigil was traced still lines up with the view from the same spot
/// during the fight, whichever way the phone points then: nothing has to be
/// read again. A picture taken from somewhere else is brought back to the
/// hunt's origin first, so a player who moved while tracing still hides a
/// husk behind the furniture they really stood in front of. The floor is
/// left out. A husk stands on the floor, and is never hidden by it.
///
/// Like [`RoomMap`](crate::RoomMap) this is arithmetic and nothing else, so
/// that it can be tested against rooms drawn by hand.
#[derive(Clone, Debug)]
pub struct OcclusionMap {
	/// For each cell: quantized distance to the nearest standing surface in
	/// 1/16 cm (0.625 mm) units (`0..=MAX_UNITS` covering `0..=FARTHEST` m),
	/// [`Self::FLOOR_ONLY`] where only floor was seen, or [`Self::UNKNOWN`]
	/// where nothing was seen.
	metres: Vec<u16>,
	pictures: usize,
}

impl Default for OcclusionMap {
	fn default() -> Self {
		Self::new()
	}
}

impl OcclusionMap {
	/// How wide one cell of the map is, in degrees, each way.
	pub const CELL_DEGREES: f64 = 0.25;
	pub const COLUMNS: usize = (360.0 / Self::CELL_DEGREES) as usize;
	/// The farthest a cell records, in metres.
	pub const FARTHEST: f64 = 40.0;
	/// Sentinel for a cell where only floor was seen (infinite occluder distance).
	const FLOOR_ONLY: u16 = u16::MAX - 1;
	/// How far off the floor a point may be and still be floor, as in
	/// [`RoomMap`](crate::RoomMap).
	const FLOOR_SLACK: f64 = 0.07;
	const FLOOR_SLACK_PER_METRE: f64 = 0.045;
	/// The map runs all the way round, and from
	/// [`LOWEST`](Self::LOWEST) to [`HIGHEST`](Self::HIGHEST) degrees above
	/// the horizon: from the floor under a sitting player's feet to the top
	/// of a flier's air.
	pub const HIGHEST: f64 = 48.0;
	pub const LOWEST: f64 = -72.0;
	/// Maximum quantized distance (`FARTHEST * UNITS_PER_METRE = 64_000`).
	const MAX_UNITS: u16 = (Self::FARTHEST * Self::UNITS_PER_METRE) as u16;
	const METRES_PER_UNIT_F32: f32 = (1.0 / Self::UNITS_PER_METRE) as f32;
	pub const ROWS: usize = ((Self::HIGHEST - Self::LOWEST) / Self::CELL_DEGREES) as usize;
	/// Nearer than this, in metres, is the player's own feet and hands.
	const SELF_METRES: f64 = 0.6;
	/// Fixed-point depth scale: 16 units per centimetre (0.625 mm), so
	/// `0..=40 m` fits in `0..=64_000` inside `u16` and converting to shader
	/// centimetres is `(units + 8) >> 4`.
	const UNITS_PER_METRE: f64 = 1600.0;
	const UNITS_PER_METRE_F32: f32 = Self::UNITS_PER_METRE as f32;
	/// Sentinel for a cell that no camera picture has seen yet.
	const UNKNOWN: u16 = u16::MAX;

	/// A map that has seen nothing.
	pub fn new() -> Self {
		Self {
			metres: vec![Self::UNKNOWN; Self::COLUMNS * Self::ROWS],
			pictures: 0,
		}
	}

	/// Pictures taken in so far.
	pub const fn pictures(&self) -> usize {
		self.pictures
	}

	/// Takes in one picture whose floor is `floor` metres below its eye in
	/// its own metres, scaling every length by `scale` to agree with the
	/// floor the hunt stands on and moving it from where it was taken to the
	/// hunt's origin.
	pub fn add(&mut self, frame: &DepthFrame, floor: f64, scale: f64) {
		if !floor.is_finite() || floor <= 0.0 || !scale.is_finite() || scale <= 0.0 {
			return;
		}
		if frame.width == 0 || frame.height == 0 {
			return;
		}

		let pose = frame.pose;
		let origin = frame.origin;
		let width = frame.width;
		let height = frame.height;
		let inv_w = 2.0 / width as f64;
		let inv_h = 2.0 / height as f64;
		let across_step = inv_w * frame.tan_half_width;
		let across_start = (0.5 * inv_w - 1.0) * frame.tan_half_width;
		let step_x = (pose.right.x * across_step) as f32;
		let step_y = (pose.right.y * across_step) as f32;
		let step_z = (pose.right.z * across_step) as f32;
		let scale_f = scale as f32;
		let floor_f = floor as f32;
		let ox = origin.x as f32;
		let oy = origin.y as f32;
		let oz = origin.z as f32;
		let self_sq = (Self::SELF_METRES * Self::SELF_METRES) as f32;
		let rad_to_cells = (180.0 / (math::PI * Self::CELL_DEGREES)) as f32;
		let lowest_cells = (Self::LOWEST / Self::CELL_DEGREES) as f32;
		let highest_cells = (Self::HIGHEST / Self::CELL_DEGREES) as f32;
		let half_turn_cells = (180.0 / Self::CELL_DEGREES) as f32;
		let tan_low = math::tan(Self::LOWEST * (math::PI / 180.0)) as f32;
		let tan_high = math::tan(Self::HIGHEST * (math::PI / 180.0)) as f32;
		let floor_slack = Self::FLOOR_SLACK as f32;
		let floor_slack_per_m = Self::FLOOR_SLACK_PER_METRE as f32;
		let metres_buf = &mut self.metres[..Self::COLUMNS * Self::ROWS];
		let depths = &frame.depths[..width * height];

		for row in 0..height {
			let up = (1.0 - (row as f64 + 0.5) * inv_h) * frame.tan_half_height;
			let mut dir_x = (pose.forward.x + pose.up.x * up + pose.right.x * across_start) as f32;
			let mut dir_y = (pose.forward.y + pose.up.y * up + pose.right.y * across_start) as f32;
			let mut dir_z = (pose.forward.z + pose.up.z * up + pose.right.z * across_start) as f32;
			let row_depths = &depths[row * width..(row + 1) * width];

			for &depth in row_depths {
				if depth > 0.0 && depth.is_finite() {
					let local_y = depth * dir_y;
					let scaled_d = depth * scale_f;
					let x = scaled_d * dir_x + ox;
					let y = local_y * scale_f + oy;
					let z = scaled_d * dir_z + oz;
					let away_sq = x * x + z * z;
					let dist_sq = away_sq + y * y;

					if dist_sq >= self_sq {
						let away = away_sq.sqrt();
						if y >= tan_low * away && y < tan_high * away {
							let pitch_cells = math::fast_atan2_f32(y, away) * rad_to_cells;
							if pitch_cells >= lowest_cells && pitch_cells < highest_cells {
								let col = ((math::fast_atan2_f32(x, z) * rad_to_cells
									+ half_turn_cells)
									as usize)
									.min(Self::COLUMNS - 1);
								let map_row =
									((highest_cells - pitch_cells) as usize).min(Self::ROWS - 1);
								let cell = map_row * Self::COLUMNS + col;

								let on_floor = ((floor_f + local_y) * scale_f).abs()
									<= floor_slack + floor_slack_per_m * away;
								Self::record_cell(&mut metres_buf[cell], on_floor, dist_sq);
							}
						}
					}
				}

				dir_x += step_x;
				dir_y += step_y;
				dir_z += step_z;
			}
		}

		self.pictures += 1;
	}

	/// How far away the nearest thing standing in the room is along `yaw`
	/// and `pitch`, in metres: infinite where only floor was seen there, and
	/// `None` where nothing was.
	pub fn distance_at(&self, yaw: f64, pitch: f64) -> Option<f64> {
		let cell = Self::cell_of(yaw, pitch)?;
		match self.metres[cell] {
			Self::UNKNOWN => None,
			Self::FLOOR_ONLY => Some(f64::INFINITY),
			units => Some(f64::from(units) / Self::UNITS_PER_METRE),
		}
	}

	/// Whether a point `metres` away along `yaw` and `pitch` is behind
	/// something the camera saw.
	pub fn hides(&self, yaw: f64, pitch: f64, metres: f64) -> bool {
		self.distance_at(yaw, pitch)
			.is_some_and(|nearest| nearest < metres)
	}

	/// The map as the pixels of an image [`COLUMNS`](Self::COLUMNS) wide and
	/// [`ROWS`](Self::ROWS) tall, four bytes a pixel, for a shader to read:
	/// the distance in centimetres in red (high byte) and green (low byte),
	/// and in blue whether anything standing was seen there (255), only
	/// floor (128), or nothing (0). Alpha is always 255.
	pub fn to_pixels(&self) -> Vec<u8> {
		let mut pixels = Vec::with_capacity(self.metres.len() * 4);
		self.to_pixels_into(&mut pixels);
		pixels
	}

	/// Writes the RGBA image from [`to_pixels`](Self::to_pixels) into `out`,
	/// resizing it to `COLUMNS * ROWS * 4` bytes and reusing its allocation.
	pub fn to_pixels_into(&self, out: &mut Vec<u8>) {
		let needed = self.metres.len() * 4;
		if out.len() != needed {
			out.resize(needed, 0);
		}

		for (&cell, pixel) in self.metres.iter().zip(out.as_chunks_mut::<4>().0) {
			*pixel = match cell {
				Self::UNKNOWN => [0, 0, 0, 255],
				Self::FLOOR_ONLY => [0xFF, 0xFF, 128, 255],
				units => {
					let centimetres = (units + 8) >> 4;
					[(centimetres >> 8) as u8, centimetres as u8, 255, 255]
				}
			};
		}
	}

	/// Updates one cell with either a floor reading or a standing-surface
	/// squared distance, skipping `sqrt` when a closer standing reading is
	/// already stored.
	#[inline]
	fn record_cell(slot: &mut u16, on_floor: bool, dist_sq: f32) {
		if on_floor {
			if *slot == Self::UNKNOWN {
				*slot = Self::FLOOR_ONLY;
			}
			return;
		}

		let known = *slot;
		if known <= Self::MAX_UNITS {
			let known_m = f32::from(known) * Self::METRES_PER_UNIT_F32;
			if dist_sq < known_m * known_m {
				let units = (dist_sq.sqrt() * Self::UNITS_PER_METRE_F32 + 0.5) as u16;
				if units < known {
					*slot = units;
				}
			}
		} else {
			let dist = dist_sq.sqrt().min(Self::FARTHEST as f32);
			let units = ((dist * Self::UNITS_PER_METRE_F32 + 0.5) as u16).min(Self::MAX_UNITS);
			*slot = units;
		}
	}

	/// The cell that holds the direction `yaw`, `pitch`, or `None` when it
	/// is above or below what the map covers. Row 0 is the highest.
	fn cell_of(yaw: f64, pitch: f64) -> Option<usize> {
		let up = degrees(pitch);

		if !(Self::LOWEST..Self::HIGHEST).contains(&up) {
			return None;
		}

		let column = math::floor((degrees(wrap_angle(yaw)) + 180.0) / Self::CELL_DEGREES)
			.clamp(0, Self::COLUMNS as i64 - 1) as usize;
		let row = math::floor((Self::HIGHEST - up) / Self::CELL_DEGREES)
			.clamp(0, Self::ROWS as i64 - 1) as usize;

		Some(row * Self::COLUMNS + column)
	}
}
