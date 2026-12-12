//! Depth from the platform's AR, a ray at a time: the grid of rays, the
//! frame it makes, and the room read from such frames.

mod support;

use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_world::Block;
use reapers_world::DepthFrame;
use reapers_world::DrawnRoom;
use reapers_world::RayGrid;
use reapers_world::RoomMap;
use reapers_world::RoomSurvey;
use support::Sweep;
use support::assert_close;
use support::assert_near;
use support::pictures;
use support::slice_at;
use support::sweep_with;

const EYE: f64 = 1.45;

/// The usual grid, through the drawn room's camera, held as the room's
/// pictures are.
fn grid(yaw: f64, pitch: f64) -> RayGrid {
	RayGrid::new(
		DrawnRoom::pose(yaw, pitch),
		DrawnRoom::TAN_HALF_WIDTH,
		DrawnRoom::TAN_HALF_HEIGHT,
	)
}

/// How many of `frame`'s pixels were filled in.
fn filled(frame: &DepthFrame) -> usize {
	frame
		.depths
		.iter()
		.filter(|depth| depth.is_finite())
		.count()
}

/// Asserts that every pixel `frame` filled in is where `truth`, a picture
/// of the same room through the same view, says it is, to within three
/// centimetres a metre. A crease so shallow that it passes for flat, such
/// as the floor running into a far wall, is filled in a little out.
#[track_caller]
fn assert_true_to(frame: &DepthFrame, truth: &DepthFrame) {
	assert_eq!((frame.width, frame.height), (truth.width, truth.height));

	for (index, (depth, true_depth)) in frame.depths.iter().zip(&truth.depths).enumerate() {
		if depth.is_finite() {
			assert!(
				(depth / true_depth - 1.0).abs() < 0.03,
				"pixel {index} is {depth}, where it is really {true_depth}"
			);
		}
	}
}

/// Asserts that no pixel `frame` filled in is nearer than `truth` says,
/// by more than three centimetres a metre: nothing is made up in front of
/// what is there. Something thinner than the gap between two rays, such as the
/// end of a counter seen edge on, can fall between them and be missed, and
/// what is behind it read instead; no grid of rays can help that.
#[track_caller]
fn assert_nothing_made_up(frame: &DepthFrame, truth: &DepthFrame) {
	assert_eq!((frame.width, frame.height), (truth.width, truth.height));

	for (index, (depth, true_depth)) in frame.depths.iter().zip(&truth.depths).enumerate() {
		if depth.is_finite() {
			assert!(
				*depth > true_depth * 0.97,
				"pixel {index} is {depth}, where it is really {true_depth}"
			);
		}
	}
}

/// A sweep made of the platform's rays.
fn rays() -> Sweep {
	Sweep {
		every: 10.0,
		rays: true,
		..Sweep::default()
	}
}

mod the_grid {
	use super::*;

	#[test]
	fn has_a_ray_for_every_cell_each_of_length_one() {
		let grid = grid(30.0, -20.0);

		assert_eq!(grid.rays().count(), RayGrid::COLUMNS * RayGrid::ROWS);

		for ray in grid.rays() {
			assert_close(ray.length(), 1.0, 1e-12);
		}
	}

	#[test]
	fn reads_from_the_top_left_as_a_picture_does() {
		let grid = grid(0.0, 0.0);
		let first = grid.ray(0, 0);
		let last = grid.ray(RayGrid::COLUMNS - 1, RayGrid::ROWS - 1);

		assert!(first.x < 0.0 && first.y > 0.0);
		assert!(last.x > 0.0 && last.y < 0.0);
		assert_near(first + last, Vec3::new(0.0, 0.0, 2.0 * first.z), 1e-12);
	}
}

mod the_frame_it_makes {
	use super::*;

	#[test]
	fn holds_depth_along_the_view_not_along_each_ray() {
		// A wall two metres ahead, square on. Every ray that meets it meets
		// it farther off than two metres, as none is straight ahead; but
		// every point of it is two metres along the view.
		let room = DrawnRoom::walled(2.0);
		let grid = grid(0.0, 0.0);
		let hits = room.hits(&grid);
		let frame = DepthFrame::from_rays(&grid, &hits);

		for (index, hit) in hits.iter().enumerate() {
			let (_, up) = grid.tangents(index % grid.columns, index / grid.columns);

			if up.abs() < 0.3 {
				assert!(hit.unwrap() > 2.0);
			}
		}

		// The middle of the view, well clear of the floor and the ceiling.
		let mut on_the_wall = 0;

		for row in 0..frame.height {
			for column in 0..frame.width {
				let (_, up) = frame.tangents(column, row);
				let depth = frame.depths[row * frame.width + column];

				if up.abs() < 0.3 && depth.is_finite() {
					assert_close(f64::from(depth), 2.0, 1e-4);
					on_the_wall += 1;
				}
			}
		}

		assert!(on_the_wall > frame.width * 100);
	}

	#[test]
	fn is_as_fine_as_the_pictures_the_room_is_read_from() {
		let frame = DrawnRoom::default().ray_picture(0.0, -30.0);
		let picture = DrawnRoom::default().picture(0.0, -30.0);

		assert_eq!((frame.width, frame.height), (picture.width, picture.height));
	}

	#[test]
	fn fills_in_the_floor_exactly_and_most_of_the_picture() {
		let room = DrawnRoom::default();

		for pitch in [-50.0, -30.0] {
			let frame = room.ray_picture(10.0, pitch);

			assert_true_to(&frame, &room.picture(10.0, pitch));
			assert!(filled(&frame) * 10 > frame.depths.len() * 7, "at {pitch}°");
		}
	}

	#[test]
	fn never_guesses_across_an_edge_or_a_crease() {
		// The counter's edge against the floor beyond it, its front against
		// the floor in front, and the floor against the walls: none of it
		// is filled in with a surface that is not there.
		let room = DrawnRoom::kitchen();
		let mut yaw = -60.0;

		while yaw <= 60.0 {
			for pitch in [-40.0, -25.0, -10.0] {
				assert_nothing_made_up(&room.ray_picture(yaw, pitch), &room.picture(yaw, pitch));
			}

			yaw += 15.0;
		}
	}

	#[test]
	fn leaves_a_hole_where_a_ray_hit_nothing() {
		let room = DrawnRoom::kitchen();
		let grid = grid(0.0, -30.0);
		let whole = DepthFrame::from_rays(&grid, &room.hits(&grid));
		let mut hits = room.hits(&grid);

		// A patch in the middle of the view that the platform could not
		// read: something dark, or glass.
		for row in 24..36 {
			for column in 18..30 {
				hits[row * RayGrid::COLUMNS + column] = None;
			}
		}

		let holed = DepthFrame::from_rays(&grid, &hits);

		assert!(filled(&holed) < filled(&whole));
		assert!(filled(&holed) > 0);
		assert_nothing_made_up(&holed, &room.picture(0.0, -30.0));
	}

	#[test]
	fn is_empty_where_nothing_was_hit_and_teaches_nothing() {
		let grid = grid(0.0, -30.0);
		let frame = DepthFrame::from_rays(&grid, &vec![None; RayGrid::COLUMNS * RayGrid::ROWS]);
		let mut map = RoomMap::new(Vessel::Penguin);

		assert_eq!(filled(&frame), 0);
		assert!(!map.add(&frame));
		assert_eq!(map.floor_depth(), None);
	}

	#[test]
	fn is_empty_from_a_grid_too_small_to_tell_a_crease() {
		let grid = RayGrid {
			columns: 2,
			rows: 2,
			..grid(0.0, -50.0)
		};
		let frame = DepthFrame::from_rays(&grid, &DrawnRoom::default().hits(&grid));

		assert_eq!(filled(&frame), 0);
	}
}

mod the_sparse_phone_grid {
	use reapers_rules::HuntRules;
	use reapers_rules::RoomNav;
	use reapers_rules::RoomSpotKind;
	use reapers_world::RayHit;
	use reapers_world::RoomGridBuilder;

	use super::*;

	/// A 1.2 by 0.6 m desk, 0.75 m high, 2.5 m ahead: the room-grid
	/// tests' desk, seen through the phone's sparse grid.
	const DESK: Block = Block {
		left: -0.6,
		right: 0.6,
		near: 2.5,
		far: 3.1,
		height: 0.75,
	};

	/// The normal of the room surface `point` lies on, as the platform
	/// reports it with each hit.
	fn surface_normal(room: &DrawnRoom, point: Vec3) -> Vec3 {
		let mut best = (f64::INFINITY, Vec3::UP);
		let mut consider = |distance: f64, normal: Vec3| {
			if distance < best.0 {
				best = (distance, normal);
			}
		};
		let floor = -room.eye_height;
		consider((point.y - floor).abs(), Vec3::UP);
		consider((point.y - 1.0).abs(), Vec3::new(0.0, -1.0, 0.0));
		consider((point.x - room.wall).abs(), Vec3::new(-1.0, 0.0, 0.0));
		consider((point.x + room.wall).abs(), Vec3::new(1.0, 0.0, 0.0));
		consider((point.z - room.wall).abs(), Vec3::new(0.0, 0.0, -1.0));
		consider((point.z + room.wall).abs(), Vec3::new(0.0, 0.0, 1.0));
		for block in &room.blocks {
			consider((point.y - floor - block.height).abs(), Vec3::UP);
			consider((point.z - block.near).abs(), Vec3::new(0.0, 0.0, -1.0));
			consider((point.z - block.far).abs(), Vec3::new(0.0, 0.0, 1.0));
			consider((point.x - block.left).abs(), Vec3::new(1.0, 0.0, 0.0));
			consider((point.x - block.right).abs(), Vec3::new(-1.0, 0.0, 0.0));
		}
		best.1
	}

	/// The platform's real answers to the sparse grid: a distance and a
	/// surface normal for every ray, or nothing where a ray misses.
	fn phone_hits(room: &DrawnRoom, grid: &RayGrid) -> Vec<Option<RayHit>> {
		grid.rays()
			.map(|ray| {
				room.hit_from(Vec3::ZERO, ray).map(|distance| {
					RayHit {
						distance,
						normal: Some(surface_normal(room, ray * distance)),
					}
				})
			})
			.collect()
	}

	#[test]
	fn reads_a_desk_an_ape_can_reach_up_and_down() {
		let room = DrawnRoom::with(&[DESK]);
		let mut survey = RoomSurvey::new(Vessel::Ape);
		let mut builder = RoomGridBuilder::new();

		// The three heights a walker's sigil hangs at, across the arc ahead.
		for pitch in [-42.0, -28.0, -14.0] {
			for yaw in (-45..=45).step_by(15) {
				let grid = RayGrid::sparse(
					DrawnRoom::pose(f64::from(yaw), pitch),
					DrawnRoom::TAN_HALF_WIDTH,
					DrawnRoom::TAN_HALF_HEIGHT,
				);
				let frame = DepthFrame::from_ray_hits(&grid, &phone_hits(&room, &grid));

				assert!(
					filled(&frame) > 0,
					"the look at {yaw}°, {pitch}° saw nothing"
				);
				survey.add_with_grid(&frame, Some(&mut builder));
			}
		}

		assert_eq!(survey.pictures(), 21, "every phone look was charted");
		assert_eq!(builder.frames(), 21);
		assert_close(builder.floor_depth().unwrap(), EYE, 0.03);

		let grid = builder.finish();
		assert_eq!(grid.levels_centimetres, vec![0, 75]);

		let nav = RoomNav::for_hunt(
			grid.clone(),
			Vessel::Ape.locomotion(),
			HuntRules::STAGING_FAR_METRES,
			HuntRules::NEAREST_METRES,
		);
		let desk = nav
			.regions
			.iter()
			.filter(|region| region.height_centimetres == 75)
			.max_by_key(|region| region.cells.len())
			.expect("the desk's top is a region");
		let floor = nav
			.regions
			.iter()
			.find(|region| region.height_centimetres == 0 && region.is_standable())
			.expect("the floor is a region");

		assert!(desk.is_standable(), "the ape fits on the desk");
		assert!(
			nav.regions
				.iter()
				.filter(|region| region.height_centimetres > 0)
				.count()
				== 1,
			"the desk is the only raised surface: no ledge off its vertical front"
		);

		// Its top is where it was drawn, to within one 10 cm cell: the
		// depth step at its far edge and the vertical face at its front
		// invent no table stretching toward the horizon.
		let mut near = f64::INFINITY;
		let mut far = f64::NEG_INFINITY;

		for &cell in &desk.cells {
			let point = grid.centre_of(grid.x_of(cell), grid.z_of(cell));

			assert!(
				(-0.7..=0.7).contains(&point.x) && (2.4..=3.2).contains(&point.z),
				"the desk was invented at ({}, {})",
				point.x,
				point.z
			);
			near = near.min(point.z);
			far = far.max(point.z);
		}

		assert!(near <= 2.5, "the top reaches the desk's front");
		assert!(far >= 3.0, "the top reaches the desk's back");

		assert!(
			nav.reachable_from(floor.id)[desk.id],
			"the ape can get up onto the desk"
		);
		assert!(
			nav.reachable_from(desk.id)[floor.id],
			"and back down from it"
		);

		let links = |from: i64, to: i64| {
			nav.links.iter().any(|link| {
				nav.regions[link.from_region].height_centimetres == from
					&& nav.regions[link.to_region].height_centimetres == to
			})
		};

		assert!(links(0, 75), "a floor-to-desk leap");
		assert!(links(75, 0), "a desk-to-floor leap");
		assert_ne!(
			nav.spots_of(RoomSpotKind::Perch).len(),
			0,
			"the desk offers a perch to sit on"
		);
	}
}

mod the_room_read_from_them {
	use super::*;

	#[test]
	fn finds_the_floor_and_the_walls() {
		let mut map = RoomMap::new(Vessel::Penguin);

		sweep_with(&mut map, &DrawnRoom::default(), -60.0, 60.0, -30.0, rays());

		assert_close(map.floor_depth().unwrap(), EYE, 0.03);
		assert_close(map.reach(slice_at(0.0)).unwrap(), 4.0, 0.3);
		assert!(!map.tight(slice_at(0.0)));
	}

	#[test]
	fn finds_the_counter_its_ledge_and_room_behind_it() {
		let mut map = RoomMap::new(Vessel::Ape);

		sweep_with(&mut map, &DrawnRoom::kitchen(), -70.0, 70.0, -30.0, rays());

		let counter = map.furniture(slice_at(0.0)).unwrap();

		assert_close(counter.front, 2.2, 0.2);
		assert_close(counter.cover, 0.92, 0.08);
		assert!(counter.ledge);
		assert!(counter.hide.is_some());
	}

	#[test]
	fn hides_a_husk_behind_the_counter_and_not_on_the_floor() {
		let mut survey = RoomSurvey::new(Vessel::Ape);

		for frame in pictures(&DrawnRoom::kitchen(), -60.0, 60.0, -30.0, rays()) {
			survey.add(&frame);
		}

		let hides = |point: Vec3| {
			survey
				.occlusion()
				.hides(point.yaw(), point.pitch(), point.length())
		};

		assert!(hides(Vec3::new(0.0, -EYE + 0.3, 3.4)));
		assert!(!hides(Vec3::new(0.0, -EYE + 1.4, 3.4)));
		assert!(!hides(Vec3::new(0.0, -EYE + 0.05, 1.8)));
	}
}
