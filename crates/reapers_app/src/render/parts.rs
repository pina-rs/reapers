//! Which parts of each model are drawn in which material.
//!
//! `leptoskit_3d` changes how a part draws by its node's name, not by its
//! material's, so a look reaches a material through the parts drawn in it.
//! The models are built, never edited; `tests::every_model_s_parts_are_listed`
//! reads each one and fails, printing the table afresh, when a rebuild
//! changes them. Parents come before their children, so a part's own
//! material wins over its parent's.

/// One model's parts, by the material each is drawn in.
pub type Parts = &'static [(&'static str, &'static [&'static str])];

/// `models/husk_ape.glb`.
pub const HUSK_APE: Parts = &[
	(
		"trim",
		&[
			"chest",
			"ear_-1",
			"ear_1",
			"face",
			"foot_l",
			"foot_r",
			"fist_l",
			"thumb_l",
			"fist_r",
			"thumb_r",
			"brow_1",
			"brow_-1",
			"jaw_lower",
			"cap_button",
			"cap_cord",
			"cap_tassel",
		],
	),
	("glow", &["seal_0", "seal_1", "seal_2", "seal_3", "seal_4"]),
	(
		"detail",
		&[
			"seat_1",
			"seat_2",
			"seat_3",
			"seat_4",
			"seat_0",
			"teeth_upper",
			"teeth_lower",
			"cap",
			"cap_board",
			"crown",
			"crown_band",
		],
	),
	("shadow", &["shadow"]),
	(
		"body",
		&[
			"torso",
			"skull",
			"haunch_l",
			"haunch_r",
			"forelimb_l",
			"forelimb_r",
		],
	),
	(
		"dark",
		&[
			"mouth",
			"nostril_-1",
			"nostril_1",
			"socket_-1",
			"socket_1",
			"mouth_floor",
		],
	),
	("accent", &["eye_1", "eye_-1"]),
];

/// `models/husk_bird.glb`.
pub const HUSK_BIRD: Parts = &[
	(
		"detail",
		&[
			"feet",
			"seat_1",
			"seat_2",
			"seat_3",
			"seat_4",
			"beak_upper",
			"seat_0",
			"chain",
			"brow_1",
			"brow_-1",
			"beak_lower",
			"cap",
			"cap_bill",
		],
	),
	("trim", &["front"]),
	("glow", &["seal_0", "seal_1", "seal_2", "seal_3", "seal_4"]),
	(
		"body",
		&[
			"torso",
			"skull",
			"tuft_0",
			"tuft_1",
			"tuft_2",
			"tail_fan",
			"feathers_l",
			"feathers_r",
		],
	),
	("dark", &["mouth", "visor", "mouth_floor"]),
	("accent", &["eye_band"]),
];

/// `models/husk_llama.glb`.
pub const HUSK_LLAMA: Parts = &[
	("trim", &["blanket", "hat_band"]),
	(
		"detail",
		&[
			"blanket_hem_l",
			"blanket_hem_r",
			"seat_2",
			"seat_3",
			"seat_4",
			"hoof_bl",
			"hoof_br",
			"hoof_fl",
			"hoof_fr",
			"seat_1",
			"seat_0",
			"neckerchief",
			"neckerchief_knot",
			"teeth",
			"hat",
		],
	),
	("glow", &["seal_0", "seal_1", "seal_2", "seal_3", "seal_4"]),
	("shadow", &["shadow"]),
	(
		"body",
		&[
			"torso",
			"leg_wool_bl",
			"shin_bl",
			"leg_wool_br",
			"shin_br",
			"leg_wool_fl",
			"shin_fl",
			"leg_wool_fr",
			"shin_fr",
			"neck_wool",
			"tail_tuft",
			"skull",
			"ear_1",
			"ear_-1",
			"jaw_lower",
		],
	),
	(
		"dark",
		&[
			"mouth",
			"nostril_-1",
			"nostril_1",
			"socket_-1",
			"socket_1",
			"brow_1",
			"brow_-1",
			"ear_hollow_1",
			"ear_hollow_-1",
		],
	),
	("accent", &["eye_1", "eye_-1"]),
];

/// `models/husk_penguin.glb`.
pub const HUSK_PENGUIN: Parts = &[
	(
		"trim",
		&["belly", "blaze", "face", "beanie_band", "beanie_bobble"],
	),
	("glow", &["seal_0", "seal_1", "seal_2", "seal_3", "seal_4"]),
	(
		"detail",
		&[
			"seat_1",
			"seat_2",
			"seat_3",
			"seat_4",
			"beak_upper",
			"seat_0",
			"foot_l",
			"foot_r",
			"beak_lower",
			"beanie",
			"crown",
			"crown_band",
		],
	),
	("shadow", &["shadow"]),
	(
		"body",
		&["torso", "flipper_l", "flipper_r", "skull", "tail_fan"],
	),
	(
		"dark",
		&[
			"mouth",
			"socket_-1",
			"socket_1",
			"brow_1",
			"brow_-1",
			"mouth_floor",
		],
	),
	("accent", &["eye_1", "eye_-1"]),
];

/// `models/husk_reliquaryStack.glb`.
pub const HUSK_RELIQUARYSTACK: Parts = &[
	("glow", &["seal_0", "seal_1", "seal_2", "seal_3"]),
	("paper", &["seam_0", "seam_1", "seam_2", "seam_3"]),
	(
		"frame",
		&[
			"seat_0", "seat_1", "seat_2", "seat_3", "block_0", "block_1", "block_2", "block_3",
			"block_4",
		],
	),
	(
		"canvas",
		&[
			"panel_0_0",
			"panel_0_1",
			"panel_0_2",
			"panel_0_3",
			"panel_1_0",
			"panel_1_1",
			"panel_1_2",
			"panel_1_3",
			"panel_2_0",
			"panel_2_1",
			"panel_2_2",
			"panel_2_3",
			"panel_3_0",
			"panel_3_1",
			"panel_3_2",
			"panel_3_3",
			"panel_4_0",
			"panel_4_1",
			"panel_4_2",
			"panel_4_3",
		],
	),
];

/// `models/husk_robot.glb`.
pub const HUSK_ROBOT: Parts = &[
	("glow", &["seal_0", "seal_1", "seal_2", "seal_3", "seal_4"]),
	(
		"detail",
		&[
			"seat_1",
			"seat_4",
			"torso_detail",
			"claw_arm_detail",
			"seat_2",
			"clamp_arm_detail",
			"seat_3",
			"seat_0",
			"skull_detail",
			"piston_leg_detail",
			"drum_leg_detail",
			"mouth_detail",
			"antenna_detail",
			"crest_detail",
		],
	),
	("shadow", &["shadow"]),
	(
		"body",
		&[
			"torso_body",
			"claw_arm_body",
			"clamp_arm_body",
			"skull_body",
			"piston_leg_body",
			"drum_leg_body",
			"brow_plate_1_body",
			"brow_plate_-1_body",
		],
	),
	("dark", &["torso_dark", "skull_dark", "mouth_dark"]),
	(
		"trim",
		&[
			"torso_trim",
			"claw_arm_trim",
			"clamp_arm_trim",
			"skull_trim",
			"piston_leg_trim",
			"drum_leg_trim",
			"mouth_trim",
			"antenna_trim",
			"crest_trim",
		],
	),
	("accent", &["eye_light_1_accent", "eye_light_-1_accent"]),
];

/// `models/reaper_chooser.glb`.
pub const REAPER_CHOOSER: Parts = &[
	(
		"cloth",
		&[
			"robe_0",
			"robe_1",
			"robe_2",
			"robe_3",
			"arm_l_upper_sleeve",
			"arm_r_upper_sleeve",
			"arm_l_lower_sleeve",
			"arm_r_lower_sleeve",
			"wrap_0",
			"wrap_1",
			"wrap_2",
			"boot_l",
			"boot_r",
		],
	),
	(
		"spirit",
		&[
			"pelvis_body",
			"spirit_body",
			"spirit_wisp_0",
			"spirit_wisp_1",
			"spirit_wisp_2",
			"thigh_l",
			"thigh_r",
			"spirit_arm_l_upper",
			"spirit_arm_r_upper",
			"patella_l",
			"shin_l",
			"patella_r",
			"shin_r",
			"spirit_arm_l_lower",
			"spirit_arm_r_lower",
		],
	),
	("feather", &["wing_0", "wing_1", "wing_2", "crest_0"]),
	(
		"bone",
		&[
			"wing_0_bone",
			"wing_1_bone",
			"wing_2_bone",
			"helm_0",
			"helm_1",
			"helm_2",
			"arm_l_hand",
			"arm_r_hand",
		],
	),
	("accent", &["face_0", "face_1", "face_2"]),
	("void", &["void_0", "void_1", "void_2"]),
];

/// `models/reaper_ferryman.glb`.
pub const REAPER_FERRYMAN: Parts = &[
	(
		"cloth",
		&[
			"robe_0",
			"robe_1",
			"robe_2",
			"robe_3",
			"arm_l_upper_sleeve",
			"arm_r_upper_sleeve",
			"arm_l_lower_sleeve",
			"arm_r_lower_sleeve",
			"cowl_0",
			"cowl_1",
			"cowl_2",
			"boot_l",
			"boot_r",
		],
	),
	(
		"spirit",
		&[
			"pelvis_body",
			"spirit_body",
			"spirit_wisp_0",
			"spirit_wisp_1",
			"spirit_wisp_2",
			"thigh_l",
			"thigh_r",
			"spirit_arm_l_upper",
			"spirit_arm_r_upper",
			"patella_l",
			"shin_l",
			"patella_r",
			"shin_r",
			"spirit_arm_l_lower",
			"spirit_arm_r_lower",
		],
	),
	("rope", &["rope_coil", "net", "net_floats"]),
	("cloth_alt", &["half_cape"]),
	("accent", &["face_0", "face_1", "face_2"]),
	("void", &["void_0", "void_1", "void_2"]),
	("bone", &["arm_l_hand", "arm_r_hand"]),
];

/// `models/reaper_harvester.glb`.
pub const REAPER_HARVESTER: Parts = &[
	(
		"cloth",
		&[
			"robe_0",
			"robe_1",
			"robe_2",
			"robe_3",
			"arm_l_upper_sleeve",
			"arm_r_upper_sleeve",
			"hood_down",
			"scarf",
			"scarf_tail_0",
			"scarf_tail_1",
			"arm_l_lower_sleeve",
			"arm_r_lower_sleeve",
			"band_0",
			"wrap_0",
			"band_1",
			"wrap_1",
			"wrap_2",
			"boot_l",
			"boot_r",
		],
	),
	(
		"spirit",
		&[
			"pelvis_body",
			"spirit_body",
			"spirit_wisp_0",
			"spirit_wisp_1",
			"spirit_wisp_2",
			"thigh_l",
			"thigh_r",
			"spirit_arm_l_upper",
			"spirit_arm_r_upper",
			"patella_l",
			"shin_l",
			"patella_r",
			"shin_r",
			"spirit_arm_l_lower",
			"spirit_arm_r_lower",
		],
	),
	("rope", &["straw_cape", "hat_0", "hat_1", "hat_2"]),
	("accent", &["face_0", "face_1", "face_2"]),
	("void", &["void_0", "void_1", "void_2"]),
	("bone", &["arm_l_hand", "arm_r_hand"]),
];

/// `models/reaper_hollow.glb`.
pub const REAPER_HOLLOW: Parts = &[
	(
		"cloth",
		&[
			"robe_0",
			"robe_1",
			"robe_2",
			"robe_3",
			"arm_l_upper_sleeve",
			"arm_r_upper_sleeve",
			"cape",
			"arm_l_cuff",
			"arm_l_lower_sleeve",
			"arm_r_cuff",
			"arm_r_lower_sleeve",
			"collar_0",
			"collar_1",
			"collar_2",
			"boot_l",
			"boot_r",
		],
	),
	(
		"spirit",
		&[
			"pelvis_body",
			"spirit_body",
			"spirit_wisp_0",
			"spirit_wisp_1",
			"spirit_wisp_2",
			"thigh_l",
			"thigh_r",
			"spirit_arm_l_upper",
			"spirit_arm_r_upper",
			"patella_l",
			"shin_l",
			"patella_r",
			"shin_r",
			"spirit_arm_l_lower",
			"spirit_arm_r_lower",
		],
	),
	(
		"metal",
		&[
			"arm_l_spaulder",
			"arm_r_spaulder",
			"gorget",
			"cape_clasp",
			"chains",
			"neck_ring",
			"lantern_chain",
			"lantern_stirrup",
			"lantern_harness",
		],
	),
	("accent", &["eyes_0", "eyes_1", "eyes_2", "face_0"]),
	("void", &["void_0", "void_1", "void_2"]),
	("bone", &["arm_l_hand", "arm_r_hand", "lantern_skull"]),
];

/// `models/reaper_mourner.glb`.
pub const REAPER_MOURNER: Parts = &[
	(
		"cloth",
		&[
			"robe_0", "robe_1", "robe_2", "robe_3", "veil_0", "veil_1", "veil_2", "boot_l",
			"boot_r",
		],
	),
	(
		"spirit",
		&[
			"pelvis_body",
			"spirit_body",
			"spirit_wisp_0",
			"spirit_wisp_1",
			"spirit_wisp_2",
			"thigh_l",
			"thigh_r",
			"spirit_arm_l_upper",
			"spirit_arm_r_upper",
			"patella_l",
			"shin_l",
			"patella_r",
			"shin_r",
			"spirit_arm_l_lower",
			"spirit_arm_r_lower",
		],
	),
	(
		"bone",
		&[
			"arm_l_upper",
			"arm_r_upper",
			"arm_l_forearm",
			"arm_r_forearm",
			"comb_1",
			"arm_l_hand",
			"arm_r_hand",
		],
	),
	(
		"cloth_alt",
		&[
			"veil_over",
			"stole",
			"shawl",
			"shawl_knot",
			"shawl_tail_0",
			"shawl_tail_1",
			"circlet_0",
			"circlet_2",
		],
	),
	("accent", &["face_0", "face_1", "face_2"]),
	("void", &["void_0", "void_1", "void_2"]),
];

/// `models/reaper_weigher.glb`.
pub const REAPER_WEIGHER: Parts = &[
	(
		"cloth",
		&[
			"robe_0",
			"robe_1",
			"robe_2",
			"robe_3",
			"arm_l_upper_sleeve",
			"arm_r_upper_sleeve",
			"stole",
			"collar",
			"collar_counterweight",
			"cape",
			"arm_l_lower_sleeve",
			"arm_r_lower_sleeve",
			"ear_linings_0",
			"wrap_0",
			"ear_linings_1",
			"wrap_1",
			"ear_linings_2",
			"wrap_2",
			"boot_l",
			"boot_r",
		],
	),
	(
		"spirit",
		&[
			"pelvis_body",
			"spirit_body",
			"spirit_wisp_0",
			"spirit_wisp_1",
			"spirit_wisp_2",
			"thigh_l",
			"thigh_r",
			"spirit_arm_l_upper",
			"spirit_arm_r_upper",
			"patella_l",
			"shin_l",
			"patella_r",
			"shin_r",
			"spirit_arm_l_lower",
			"spirit_arm_r_lower",
		],
	),
	("gold", &["ears_0", "ears_1", "ears_2"]),
	("accent", &["face_0", "face_1", "face_2"]),
	(
		"bone",
		&["mask_0", "mask_1", "mask_2", "arm_l_hand", "arm_r_hand"],
	),
	("void", &["void_0", "void_1", "void_2"]),
];

/// `models/viewmodel.glb`.
pub const VIEWMODEL: Parts = &[
	(
		"fx_glow",
		&["vm_trail", "vm_flash_0", "vm_flash_1", "vm_flash_2"],
	),
	(
		"viewmodel",
		&[
			"arm_l",
			"arm_r_forearm",
			"arm_r",
			"orb_held",
			"soul_cylinder",
			"knife",
			"knife_notches",
			"pistol",
			"scythe",
			"pistol_drum",
			"pistol_drum_chambers",
		],
	),
];

/// `models/viewmodel_fx.glb`.
pub const VIEWMODEL_FX: Parts = &[
	(
		"fx_glow",
		&[
			"fx_flare",
			"fx_halo",
			"fx_ring",
			"fx_sparks_0",
			"fx_sparks_1",
			"fx_stream",
			"fx_tracer",
		],
	),
	("fx_shade", &["fx_shade"]),
];

/// `models/viewmodel_orb.glb`.
pub const VIEWMODEL_ORB: Parts = &[
	("viewmodel", &["orb_body", "orb_sigil_ring"]),
	("fx_light", &["orb_core_light"]),
];

/// `models/weapons.glb`.
pub const WEAPONS: Parts = &[
	(
		"gold",
		&[
			"axe_band",
			"flail_band",
			"flail_pan_risen",
			"flail_pan_sunk",
			"bell_band",
			"whip_band",
			"greatsword_band",
			"lantern_pole_band",
			"scythe_band",
			"spear_band",
		],
	),
	(
		"metal",
		&[
			"axe_butt",
			"axe_eye",
			"axe_head",
			"axe_spike",
			"flail_beam",
			"flail_chains_risen",
			"flail_chains_sunk",
			"flail_foot",
			"flail_pivot",
			"flail_socket",
			"bell_body",
			"bell_clapper",
			"bell_yoke",
			"whip_pommel",
			"whip_socket",
			"whip_spine",
			"greatsword_blade",
			"greatsword_guard",
			"greatsword_pommel",
			"lantern_pole_collar",
			"lantern_pole_crook",
			"lantern_pole_hook",
			"lantern_pole_lantern",
			"lantern_pole_shoe",
			"scythe_collar",
			"spear_butt",
			"spear_socket",
		],
	),
	(
		"accent",
		&[
			"axe_edge",
			"flail_pin",
			"bell_light",
			"whip_embers",
			"greatsword_fuller_b",
			"greatsword_fuller_f",
			"lantern_pole_flame",
			"scythe_edge",
			"spear_edge",
		],
	),
	(
		"rope",
		&[
			"axe_grip",
			"axe_lashing",
			"flail_grip",
			"whip_grip",
			"greatsword_wrap",
			"lantern_pole_grip",
			"lantern_pole_lashing",
			"scythe_grip",
			"scythe_lashing",
			"spear_collar",
			"spear_grip",
		],
	),
	(
		"wood",
		&[
			"axe_haft",
			"flail_haft",
			"bell_handle",
			"whip_handle",
			"greatsword_grip",
			"lantern_pole_haft",
			"scythe_haft",
			"spear_haft",
		],
	),
	(
		"bone",
		&[
			"axe_skull",
			"whip_barb",
			"scythe_blade",
			"scythe_hook",
			"spear_blade",
		],
	),
	("void", &["axe_skull_eyes", "whip_eye_sockets"]),
	("feather", &["spear_feathers"]),
	("cloth_alt", &["spear_threads"]),
];

/// The parts of the model at `path`, under `assets/`.
pub fn parts(path: &str) -> Parts {
	match path {
		"models/husk_ape.glb" => HUSK_APE,
		"models/husk_bird.glb" => HUSK_BIRD,
		"models/husk_llama.glb" => HUSK_LLAMA,
		"models/husk_penguin.glb" => HUSK_PENGUIN,
		"models/husk_reliquaryStack.glb" => HUSK_RELIQUARYSTACK,
		"models/husk_robot.glb" => HUSK_ROBOT,
		"models/reaper_chooser.glb" => REAPER_CHOOSER,
		"models/reaper_ferryman.glb" => REAPER_FERRYMAN,
		"models/reaper_harvester.glb" => REAPER_HARVESTER,
		"models/reaper_hollow.glb" => REAPER_HOLLOW,
		"models/reaper_mourner.glb" => REAPER_MOURNER,
		"models/reaper_weigher.glb" => REAPER_WEIGHER,
		"models/viewmodel.glb" => VIEWMODEL,
		"models/viewmodel_fx.glb" => VIEWMODEL_FX,
		"models/viewmodel_orb.glb" => VIEWMODEL_ORB,
		"models/weapons.glb" => WEAPONS,
		_ => &[],
	}
}

/// Every model the game ships.
#[cfg(test)]
pub const MODELS: [&str; 16] = [
	"models/husk_ape.glb",
	"models/husk_bird.glb",
	"models/husk_llama.glb",
	"models/husk_penguin.glb",
	"models/husk_reliquaryStack.glb",
	"models/husk_robot.glb",
	"models/reaper_chooser.glb",
	"models/reaper_ferryman.glb",
	"models/reaper_harvester.glb",
	"models/reaper_hollow.glb",
	"models/reaper_mourner.glb",
	"models/reaper_weigher.glb",
	"models/viewmodel.glb",
	"models/viewmodel_fx.glb",
	"models/viewmodel_orb.glb",
	"models/weapons.glb",
];

#[cfg(test)]
mod tests {
	use super::*;
	use crate::render::model::parts_by_material;

	#[test]
	fn every_shipped_model_is_listed() {
		let directory = format!("{}/../../assets/models", env!("CARGO_MANIFEST_DIR"));
		let mut shipped: Vec<String> = std::fs::read_dir(&directory)
			.unwrap_or_else(|error| panic!("{directory}: {error}"))
			.filter_map(|entry| entry.ok()?.file_name().into_string().ok())
			.filter(|name| {
				std::path::Path::new(name)
					.extension()
					.is_some_and(|extension| extension.eq_ignore_ascii_case("glb"))
			})
			.map(|name| format!("models/{name}"))
			.collect();
		shipped.sort();
		assert_eq!(shipped, MODELS, "list a new model's parts here");
	}

	#[test]
	fn every_model_s_parts_are_listed() {
		for path in MODELS {
			let listed: Vec<(String, Vec<String>)> = parts(path)
				.iter()
				.map(|(material, parts)| {
					(
						(*material).to_owned(),
						parts.iter().map(|part| (*part).to_owned()).collect(),
					)
				})
				.collect();
			assert_eq!(
				listed,
				parts_by_material(path),
				"{path} changed: list its parts again from the test's reading"
			);
		}
	}
}
