//! A reaper and a husk drawn headless through `leptoskit_3d`, from the very
//! ops the game sends, out of the models the app bundles. Skipped where the
//! machine has no GPU adapter.
#![cfg(not(target_arch = "wasm32"))]
#![recursion_limit = "256"]

use std::collections::BTreeSet;
use std::sync::Arc;

use leptoskit_3d::Asset;
use leptoskit_3d::Renderer;
use leptoskit_3d::client::Scene;
use reapers_app::render::appearance::ReaperAppearance;
use reapers_app::render::camera::STAGE_DISTANCE;
use reapers_app::render::camera::hero_camera;
use reapers_app::render::camera::hero_distance;
use reapers_app::render::camera::stage_camera;
use reapers_app::render::print::Framing;
use reapers_app::render::rig::ReaperRig;
use reapers_app::render::scene::light_stage;
use reapers_app::render::stage::hero_show;
use reapers_rules::Outfit;
use reapers_rules::ReaperClass;
use reapers_rules::ReaperGenome;
use reapers_rules::Temper;
use reapers_rules::Weapon;
use reapers_rules::WeaponKind;

fn gpu() -> Option<leptoskit_3d::Gpu> {
	match leptoskit_3d::Gpu::headless() {
		Ok(gpu) => Some(gpu),
		Err(error) if error.is_unavailable() => {
			eprintln!("skipping: {error}");
			None
		}
		Err(error) => panic!("{error}"),
	}
}

/// Draws what `scene` queued, loading its models from the app's `assets/`,
/// after `seconds` of animation.
fn draw(gpu: &leptoskit_3d::Gpu, scene: &Scene, seconds: f32, size: (u32, u32)) -> Vec<u8> {
	let mut renderer = Renderer::new(gpu);
	let world = renderer.world_mut();
	world.apply(scene.take_ops());
	for (asset, path) in world.take_loads() {
		let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
		let bytes = std::fs::read(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
		world.asset_loaded(asset, Ok(Arc::new(Asset::from_slice(&bytes).unwrap())));
	}
	let steps = (seconds * 60.0).round() as u32;
	for _ in 0..steps.max(1) {
		renderer.advance(1.0 / 60.0);
	}
	renderer.render_to_rgba(size.0, size.1).unwrap()
}

fn save(name: &str, pixels: &[u8], (width, height): (u32, u32)) {
	let path = format!("{}/{name}.png", env!("CARGO_TARGET_TMPDIR"));
	let file = std::fs::File::create(&path).unwrap();
	let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
	encoder.set_color(png::ColorType::Rgba);
	encoder.set_depth(png::BitDepth::Eight);
	encoder
		.write_header()
		.unwrap()
		.write_image_data(pixels)
		.unwrap();
	eprintln!("wrote {path}");
}

/// The share of covered pixels that are a loud orange or red: what the
/// models' mask colours looked like, drawn as colours.
fn loud_share(pixels: &[u8]) -> f64 {
	let mut covered = 0;
	let mut loud = 0;
	for pixel in pixels.as_chunks::<4>().0 {
		if pixel[3] < 200 {
			continue;
		}
		covered += 1;
		let (red, green, blue) = (
			i32::from(pixel[0]),
			i32::from(pixel[1]),
			i32::from(pixel[2]),
		);
		if red > 120 && red > 2 * green && red > 2 * blue {
			loud += 1;
		}
	}
	f64::from(loud) / f64::from(covered.max(1))
}

#[test]
fn a_reaper_stands_on_the_stage_in_its_own_colours() {
	let Some(gpu) = gpu() else {
		return;
	};
	// The stage is a panel on a phone: the sanctum's is 52vh of the screen,
	// the narrowest shape any screen gives it (390 × 439). A taller frame
	// would clip a weapon the phone shows whole.
	let size = (240, 270);
	for calling in ReaperClass::ALL {
		let genome = ReaperGenome {
			reaper_class: calling,
			..ReaperGenome::shuffle(7)
		};
		let scene = Scene::new(leptoskit_3d::SceneId(1));
		light_stage(&scene, Framing::Figure);
		ReaperRig::spawn(
			&scene,
			None,
			genome,
			Weapon::new(calling.weapon(), Temper::Sworn),
			Outfit::Sworn,
			ReaperAppearance::default(),
		);
		scene.push(stage_camera(0.0, STAGE_DISTANCE, None));
		let pixels = draw(&gpu, &scene, 0.5, size);
		save(&format!("stage_{}", calling.name()), &pixels, size);
		let column =
			|x: u32| (0..size.1).any(|y| pixels[((y * size.0 + x) * 4 + 3) as usize] == 255);
		assert!(
			column(size.0 / 2),
			"{calling:?} stands in the middle of the stage"
		);
		assert!(
			!column(2) && !column(size.0 - 3),
			"{calling:?} fits the stage"
		);
		let loud = loud_share(&pixels);
		assert!(
			loud < 0.05,
			"{calling:?} is blotched: {loud:.3} of it is loud red"
		);
	}
}

/// The bounds of the pixels a scene covered: (left, top, right, bottom),
/// inclusive, or `None` where nothing was drawn.
fn silhouette(pixels: &[u8], (width, height): (u32, u32)) -> Option<(u32, u32, u32, u32)> {
	let mut found: Option<(u32, u32, u32, u32)> = None;
	for y in 0..height {
		for x in 0..width {
			if pixels[((y * width + x) * 4 + 3) as usize] < 16 {
				continue;
			}
			found = Some(match found {
				None => (x, y, x, y),
				Some((left, top, right, bottom)) => {
					(left.min(x), top.min(y), right.max(x), bottom.max(y))
				}
			});
		}
	}
	found
}

/// The chain whip is the one silhouette that leaves the stage as it turns:
/// idle, both profiles and a full turn.
const HERO_TURNS: [f32; 4] = [
	0.0,
	std::f32::consts::FRAC_PI_2,
	std::f32::consts::PI,
	3.0 * std::f32::consts::FRAC_PI_2,
];

/// Draws `kind` in the sanctum at `turn` and checks the whole silhouette sits
/// inside the stage with room at every edge. `shown` records the weapons the
/// caller's matrix has covered.
fn check_hero(
	gpu: &leptoskit_3d::Gpu,
	calling: ReaperClass,
	stature: u32,
	kind: WeaponKind,
	size: (u32, u32),
	turn: f32,
	shown: &mut BTreeSet<WeaponKind>,
) {
	let genome = ReaperGenome {
		reaper_class: calling,
		stature,
		..ReaperGenome::shuffle(7)
	};
	let show = hero_show(genome, Weapon::new(kind, Temper::Sworn), Outfit::Sworn);
	assert_eq!(show.framing, Framing::Hero, "the sanctum frames its hero");
	assert_eq!(
		show.distance,
		hero_distance(kind),
		"{calling:?} with {kind:?} uses the sanctum's distance for it"
	);
	assert!(!show.focus_face && !show.turns_on_its_own);
	// What the hero seam sends: its framing, its rig and its camera.
	let scene = Scene::new(leptoskit_3d::SceneId(1));
	light_stage(&scene, show.framing);
	ReaperRig::spawn(
		&scene,
		None,
		show.genome,
		show.weapon,
		show.outfit,
		show.appearance,
	);
	scene.push(hero_camera(turn, show.distance, show.weapon.kind));
	let pixels = draw(gpu, &scene, 0.5, size);
	let stature_label = if stature == ReaperGenome::TRAIT_SCALE {
		"tall"
	} else {
		"short"
	};
	let degrees = (turn * 180.0 / std::f32::consts::PI).round() as i32;
	let name = format!(
		"hero_{}_{stature_label}_{}_{}x{}_turn{degrees:03}",
		calling.name(),
		kind.name(),
		size.0,
		size.1
	);
	save(&name, &pixels, size);
	let (left, top, right, bottom) =
		silhouette(&pixels, size).unwrap_or_else(|| panic!("{name}: nothing drawn"));
	let margins = [left, top, size.0 - 1 - right, size.1 - 1 - bottom];
	eprintln!("{name}: margins {margins:?}");
	assert!(
		margins.iter().all(|margin| *margin >= 2),
		"{name}: the hero is cut by the stage edge, margins {margins:?}"
	);
	// The chain whip's trail is 2.8 m wide, so its camera stands at 7.4 m
	// and looks toward the trail: a tall Hollow fills 220 of 439 px and a
	// short one 194. Keep those floors so a later pull-back cannot quietly
	// shrink the widest hero out of the sanctum.
	let tall = bottom - top + 1;
	let floor = match (kind, stature == ReaperGenome::TRAIT_SCALE) {
		(WeaponKind::ChainWhip, true) => 49,
		(WeaponKind::ChainWhip, false) => 43,
		_ => 60,
	};
	assert!(
		tall * 100 >= size.1 * floor,
		"{name}: the hero fills only {tall} of {} pixels, below {floor}%",
		size.1
	);
	if calling == ReaperClass::Chooser
		&& stature == ReaperGenome::TRAIT_SCALE
		&& kind == WeaponKind::Spear
	{
		assert!(
			tall * 100 >= size.1 * 80,
			"{name}: the tallest Chooser fills only {tall} of {} pixels",
			size.1
		);
	}
	shown.insert(kind);
}

/// The sanctum's hero stands whole in its 52vh stage: the bound reaper and
/// the weapon it holds, with room at every edge. The stage is 390 × 439 on
/// a 390 × 844 phone, and 360 × 439 on a narrower one. The old 5.5 m camera
/// cut the robe off at the bottom; at 6.8 m the chain whip's trail then ran
/// off both sides of the narrow stage.
#[test]
fn the_sanctum_hero_holds_the_whole_reaper_and_weapon() {
	let Some(gpu) = gpu() else {
		return;
	};
	for size in [(390, 439), (360, 439)] {
		let mut shown = BTreeSet::new();
		// Each class with the weapon it actually starts with, read from the
		// calling itself: no test may stand in a narrower weapon for the
		// Hollow's chain whip.
		for calling in ReaperClass::ALL {
			let kind = calling.weapon();
			let turns: &[f32] = if kind == WeaponKind::ChainWhip {
				&HERO_TURNS
			} else {
				&[0.0]
			};
			for &turn in turns {
				check_hero(
					&gpu,
					calling,
					ReaperGenome::TRAIT_SCALE,
					kind,
					size,
					turn,
					&mut shown,
				);
			}
		}
		// The shortest Hollow still carries the same trail.
		for &turn in &HERO_TURNS {
			check_hero(
				&gpu,
				ReaperClass::Hollow,
				0,
				ReaperClass::Hollow.weapon(),
				size,
				turn,
				&mut shown,
			);
		}
		// The sanctum shows `player.weapon()`, whatever class the player is:
		// a bought chain whip, and the two heavy weapons no class starts with.
		for (calling, kind) in [
			(ReaperClass::Chooser, WeaponKind::ChainWhip),
			(ReaperClass::Hollow, WeaponKind::Greatsword),
			(ReaperClass::Hollow, WeaponKind::Axe),
		] {
			check_hero(
				&gpu,
				calling,
				ReaperGenome::TRAIT_SCALE,
				kind,
				size,
				0.0,
				&mut shown,
			);
		}
		for kind in WeaponKind::ALL {
			assert!(
				shown.contains(&kind),
				"{kind:?} never stood in the {}x{} sanctum",
				size.0,
				size.1
			);
		}
	}
}

#[test]
fn the_face_close_up_is_filled_by_the_head() {
	let Some(gpu) = gpu() else {
		return;
	};
	let size = (200, 200);
	let genome = ReaperGenome {
		reaper_class: ReaperClass::Weigher,
		..ReaperGenome::shuffle(3)
	};
	let scene = Scene::new(leptoskit_3d::SceneId(1));
	light_stage(&scene, Framing::Figure);
	ReaperRig::spawn(
		&scene,
		None,
		genome,
		Weapon::new(ReaperClass::Weigher.weapon(), Temper::Shrouded),
		Outfit::Shrouded,
		ReaperAppearance::default(),
	);
	scene.push(stage_camera(
		0.0,
		STAGE_DISTANCE,
		Some((
			genome.reaper_class,
			reapers_app::render::rig::stature(&genome),
		)),
	));
	let pixels = draw(&gpu, &scene, 0.5, size);
	save("face_weigher", &pixels, size);
	// The face sits in the middle of the close-up: the block round the
	// centre is all reaper.
	let middle = (size.0 / 2 - 10..size.0 / 2 + 10)
		.flat_map(|x| (size.1 / 2 - 10..size.1 / 2 + 10).map(move |y| (x, y)))
		.filter(|&(x, y)| pixels[((y * size.0 + x) * 4 + 3) as usize] == 255)
		.count();
	assert_eq!(middle, 400, "the face fills the middle of the close-up");
}

/// The share of covered pixels printed in paper. A husk's eyes are the one
/// part of it that prints paper: its own colours wash as a ghost, and its
/// seals print key.
fn paper_lit(pixels: &[u8]) -> usize {
	// `ink::PAPER`, 0xECE3CF.
	const PAPER: [i16; 3] = [0x00EC, 0x00E3, 0x00CF];
	pixels
		.as_chunks::<4>()
		.0
		.iter()
		.filter(|pixel| {
			pixel[3] > 200
				&& (0..3).all(|channel| (i16::from(pixel[channel]) - PAPER[channel]).abs() <= 8)
		})
		.count()
}

#[test]
fn a_husk_coming_at_the_player_faces_them() {
	use reapers_app::hunt::arena::HUNT_FOV;
	use reapers_app::render::camera::look_at;
	use reapers_app::render::husk::HuskMood;
	use reapers_app::render::husk::HuskRig;
	use reapers_app::render::reaction::HuskPlight;
	use reapers_app::render::scene::light_hunt;
	use reapers_rules::HuskPose;
	use reapers_rules::Vec3;
	use reapers_rules::market_listings;

	let Some(gpu) = gpu() else {
		return;
	};
	let size = (200, 200);
	let nft = market_listings()[0];
	let vessel = nft.collection.vessel();
	let draw_heading = |heading: f64| {
		let scene = Scene::new(leptoskit_3d::SceneId(1));
		light_hunt(&scene, false);
		let mut rig = HuskRig::spawn(&scene, vessel, &nft);
		// Two metres straight ahead of the player, at its own height.
		rig.place(&HuskPose::new(vessel, Vec3::new(0.0, -0.8, 2.0), heading));
		rig.animate(
			&scene,
			1.0 / 30.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		scene.push(leptoskit_3d::Op::SetCamera {
			transform: look_at([0.0; 3], [0.0, -0.3, -1.0], [0.0, 1.0, 0.0]),
			fov_y: HUNT_FOV as f32,
			near: 0.05,
			far: 50.0,
		});
		draw(&gpu, &scene, 0.1, size)
	};
	let facing = draw_heading(std::f64::consts::PI);
	let away = draw_heading(0.0);
	save("husk_facing", &facing, size);
	save("husk_away", &away, size);
	assert!(
		paper_lit(&facing) > 0,
		"the eyes show from the front ({} printed paper)",
		paper_lit(&facing)
	);
	assert_eq!(
		paper_lit(&away),
		0,
		"nothing but the eyes prints paper, and none shows from behind"
	);
}

/// How many pixels differ between `before` and `after` by more than a
/// rounding step, on a phone held upright.
fn changed(before: &[u8], after: &[u8]) -> usize {
	before
		.as_chunks::<4>()
		.0
		.iter()
		.zip(after.as_chunks::<4>().0)
		.filter(|(before, after)| {
			(0..4).any(|channel| (i16::from(before[channel]) - i16::from(after[channel])).abs() > 8)
		})
		.count()
}

/// How many pixels inside `box` are printed in the reaper's light: the
/// spot's orange, not the paper or bone around it.
fn bright(pixels: &[u8], (width, height): (u32, u32), area: (i32, i32, i32, i32)) -> usize {
	let (left, top, right, bottom) = area;
	(0..height)
		.flat_map(|y| (0..width).map(move |x| (x, y)))
		.filter(|&(x, y)| {
			let (x, y) = (x as i32, y as i32);
			(left..right).contains(&x) && (top..bottom).contains(&y)
		})
		.filter(|&(x, y)| {
			let pixel = &pixels[((y * width + x) * 4) as usize..][..4];
			let (red, green, blue) = (
				i32::from(pixel[0]),
				i32::from(pixel[1]),
				i32::from(pixel[2]),
			);
			pixel[3] > 200 && red > 150 && red > green + 50 && green > blue + 25
		})
		.count()
}

/// The first-person weapons on a phone at the hunt's scale: the pistol's
/// six chambers and the knife's three notches are printed at the size a
/// player sees them, and each one goes dark as it is spent.
#[test]
fn the_weapons_show_their_counts_at_first_person_scale() {
	use reapers_app::render::arms::ViewAction;
	use reapers_app::render::arms::manner;
	use reapers_app::render::arms::pose;
	use reapers_app::render::juice::Shake;
	use reapers_app::render::viewmodel::Counts;
	use reapers_app::render::viewmodel::VIEWMODEL_FOV;
	use reapers_app::render::viewmodel::ViewmodelRig;
	use reapers_app::render::viewmodel::place;
	use reapers_rules::Archetype;
	use reapers_rules::WeaponKind;

	let Some(gpu) = gpu() else {
		return;
	};
	let size = (390, 844);
	let render = |archetype: Archetype, counts: Counts| {
		let scene = Scene::new(leptoskit_3d::SceneId(1));
		let mut rig = ViewmodelRig::spawn(&scene, reapers_app::ink::LANTERN);
		let rest = pose(
			manner(archetype, WeaponKind::Scythe),
			ViewAction::Idle,
			0.0,
			0.0,
		);
		rig.show(&scene, archetype, &rest, counts, Shake::default(), 0.0);
		draw(&gpu, &scene, 0.1, size)
	};
	let focal = size.1 as f32 / 2.0 / (VIEWMODEL_FOV * 0.5).tan();
	let screen = |point: [f32; 3]| {
		(
			(size.0 as f32 / 2.0 + focal * point[0] / -point[2]) as i32,
			(size.1 as f32 / 2.0 - focal * point[1] / -point[2]) as i32,
		)
	};
	for (name, archetype, full, partial, spent) in [
		(
			"pistol",
			Archetype::Gun,
			Counts::FULL,
			Counts {
				rounds: 3,
				..Counts::FULL
			},
			Counts {
				rounds: 0,
				..Counts::FULL
			},
		),
		(
			"knife",
			Archetype::Blade,
			Counts::FULL,
			Counts {
				dives: 1,
				..Counts::FULL
			},
			Counts {
				dives: 0,
				..Counts::FULL
			},
		),
	] {
		let before = render(archetype, full);
		let half = render(archetype, partial);
		let after = render(archetype, spent);
		save(&format!("viewmodel_{name}_full"), &before, size);
		save(&format!("viewmodel_{name}_partial"), &half, size);
		save(&format!("viewmodel_{name}_spent"), &after, size);
		// The part to look at: the weapon's grip and muzzle, with the drum
		// and the notches between them, on the screen.
		let rest = pose(
			manner(archetype, WeaponKind::Scythe),
			ViewAction::Idle,
			0.0,
			0.0,
		);
		let placed = place(archetype, &rest);
		let grip = screen(placed.grip);
		// The weapon and its count: the grip low in the frame, the drum or
		// the blade up and left of it.
		let area = (grip.0 - 160, grip.1 - 300, grip.0 + 80, grip.1 + 60);
		let full_bright = bright(&before, size, area);
		let spent_bright = bright(&after, size, area);
		eprintln!(
			"{name}: {} pixels changed full to spent; bright {full_bright} -> {spent_bright} in {area:?}",
			changed(&before, &after)
		);
		assert!(
			changed(&before, &after) >= 40,
			"{name}: the spent state changed only {} pixels at first-person scale",
			changed(&before, &after)
		);
		assert!(
			full_bright > spent_bright + 10,
			"{name}: the count does not read in print: {full_bright} bright pixels full, {spent_bright} spent"
		);
		assert!(
			changed(&before, &half) > 0,
			"{name}: a partial count is not drawn"
		);
	}
}
