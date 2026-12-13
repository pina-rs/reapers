//! The bundled reapers use the named surfaces of the Flutter renderer,
//! rather than the art build's placeholder grey material, and keep every
//! retained geometry attribute (`COLOR_1` ink weights included), morph
//! position delta, and animation clip intact across build-time compaction.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

struct Glb {
	json: Value,
	bin: Vec<u8>,
}

fn read(path: &Path) -> Glb {
	let bytes = std::fs::read(path).unwrap();
	let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
	let bin_start = 20 + size;
	let bin_len = u32::from_le_bytes(bytes[bin_start..bin_start + 4].try_into().unwrap()) as usize;
	Glb {
		json: serde_json::from_slice(&bytes[20..20 + size]).unwrap(),
		bin: bytes[bin_start + 8..bin_start + 8 + bin_len].to_vec(),
	}
}

fn buffer_view_bytes(glb: &Glb, bv_idx: usize) -> &[u8] {
	let bv = &glb.json["bufferViews"][bv_idx];
	let (off, len) = if let Some(ext) = bv
		.get("extensions")
		.and_then(|e| e.get("EXT_meshopt_compression"))
	{
		(
			ext.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize,
			ext["byteLength"].as_u64().unwrap() as usize,
		)
	} else {
		(
			bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize,
			bv["byteLength"].as_u64().unwrap() as usize,
		)
	};
	&glb.bin[off..off + len]
}

fn raw_accessor_bytes(glb: &Glb, acc_idx: usize) -> Option<&[u8]> {
	let acc = &glb.json["accessors"][acc_idx];
	if acc.get("sparse").is_some() {
		return None;
	}
	let bv_idx = acc.get("bufferView")?.as_u64()? as usize;
	let bv = &glb.json["bufferViews"][bv_idx];
	if bv
		.get("extensions")
		.and_then(|e| e.get("EXT_meshopt_compression"))
		.is_some()
	{
		return None;
	}
	let comp_size = match acc["componentType"].as_u64()? {
		5120 | 5121 => 1,
		5122 | 5123 => 2,
		5125 | 5126 => 4,
		_ => return None,
	};
	let width = match acc["type"].as_str()? {
		"SCALAR" => 1,
		"VEC2" => 2,
		"VEC3" => 3,
		"VEC4" | "MAT2" => 4,
		"MAT3" => 9,
		"MAT4" => 16,
		_ => return None,
	};
	let count = acc["count"].as_u64()? as usize;
	let bv_off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
	let acc_off = acc.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
	let start = bv_off + acc_off;
	Some(&glb.bin[start..start + count * width * comp_size])
}

fn assert_accessor_matches(
	name: &str,
	label: &str,
	src: &Glb,
	src_idx: usize,
	dst: &Glb,
	dst_idx: usize,
) {
	let sa = &src.json["accessors"][src_idx];
	let da = &dst.json["accessors"][dst_idx];
	assert_eq!(sa["componentType"], da["componentType"], "{name}/{label}");
	assert_eq!(sa["type"], da["type"], "{name}/{label}");
	assert_eq!(sa["count"], da["count"], "{name}/{label}");
	assert_eq!(sa["byteOffset"], da["byteOffset"], "{name}/{label}");
	let sbv = sa["bufferView"].as_u64().unwrap() as usize;
	let dbv = da["bufferView"].as_u64().unwrap() as usize;
	assert_eq!(
		buffer_view_bytes(src, sbv),
		buffer_view_bytes(dst, dbv),
		"{name}/{label} binary bytes diverged during compaction"
	);
}

fn assert_animations_preserved(name: &str, source: &Glb, bundled: &Glb) {
	let Some(sanims) = source.json.get("animations").and_then(Value::as_array) else {
		return;
	};
	let danims = bundled.json["animations"].as_array().unwrap();
	assert_eq!(sanims.len(), danims.len(), "{name} animation count");
	for (sa, da) in sanims.iter().zip(danims) {
		assert_eq!(sa["name"], da["name"], "{name} animation name");
		let s_samplers = sa["samplers"].as_array().unwrap();
		let d_samplers = da["samplers"].as_array().unwrap();
		let mut src_by_target: HashMap<(u64, &str), &Value> = HashMap::new();
		for ch in sa["channels"].as_array().unwrap() {
			let node = ch["target"]["node"].as_u64().unwrap();
			let path = ch["target"]["path"].as_str().unwrap();
			let sampler = &s_samplers[ch["sampler"].as_u64().unwrap() as usize];
			src_by_target.insert((node, path), sampler);
		}
		for ch in da["channels"].as_array().unwrap() {
			let node = ch["target"]["node"].as_u64().unwrap();
			let path = ch["target"]["path"].as_str().unwrap();
			let ds = &d_samplers[ch["sampler"].as_u64().unwrap() as usize];
			let ss = src_by_target
				.get(&(node, path))
				.unwrap_or_else(|| panic!("{name} unexpected channel ({node}, {path})"));
			assert_eq!(
				ss.get("interpolation")
					.and_then(Value::as_str)
					.unwrap_or("LINEAR"),
				ds.get("interpolation")
					.and_then(Value::as_str)
					.unwrap_or("LINEAR"),
				"{name} interpolation for ({node}, {path})"
			);
			let s_in = ss["input"].as_u64().unwrap() as usize;
			let d_in = ds["input"].as_u64().unwrap() as usize;
			assert_eq!(
				source.json["accessors"][s_in]["count"], bundled.json["accessors"][d_in]["count"],
				"{name} anim input count for ({node}, {path})"
			);
			let s_out = ss["output"].as_u64().unwrap() as usize;
			let d_out = ds["output"].as_u64().unwrap() as usize;
			assert_eq!(
				source.json["accessors"][s_out]["componentType"],
				bundled.json["accessors"][d_out]["componentType"],
				"{name} anim output componentType for ({node}, {path})"
			);
			assert_eq!(
				source.json["accessors"][s_out]["type"], bundled.json["accessors"][d_out]["type"],
				"{name} anim output type for ({node}, {path})"
			);
			assert_eq!(
				source.json["accessors"][s_out]["count"], bundled.json["accessors"][d_out]["count"],
				"{name} anim output count for ({node}, {path})"
			);
			if let Some(src_raw) = raw_accessor_bytes(source, s_out) {
				assert_eq!(
					raw_accessor_bytes(bundled, d_out),
					Some(src_raw),
					"{name} raw anim output bytes diverged for ({node}, {path})"
				);
			}
		}
	}
}

fn has_compactable_data(source: &Glb) -> bool {
	let mesh_compactable = source.json["meshes"]
		.as_array()
		.unwrap()
		.iter()
		.flat_map(|mesh| mesh["primitives"].as_array().unwrap())
		.any(|primitive| {
			primitive["attributes"].get("COLOR_0").is_some()
				|| primitive
					.get("targets")
					.and_then(Value::as_array)
					.is_some_and(|targets| {
						targets.iter().any(|target| target.get("NORMAL").is_some())
					})
		});
	let has_animations = source
		.json
		.get("animations")
		.and_then(Value::as_array)
		.is_some_and(|animations| !animations.is_empty());
	mesh_compactable || has_animations
}

fn assert_geometry_and_animations_preserved(name: &str, source: &Glb, bundled: &Glb) {
	if has_compactable_data(source) {
		assert!(
			bundled.bin.len() < source.bin.len(),
			"{name}: expected build-time compaction to shrink BIN ({} vs {})",
			bundled.bin.len(),
			source.bin.len()
		);
	} else {
		assert_eq!(
			bundled.bin.len(),
			source.bin.len(),
			"{name}: nothing to strip or compact, so nothing may shrink"
		);
	}
	for (mi, (sm, dm)) in source.json["meshes"]
		.as_array()
		.unwrap()
		.iter()
		.zip(bundled.json["meshes"].as_array().unwrap())
		.enumerate()
	{
		for (pi, (sp, dp)) in sm["primitives"]
			.as_array()
			.unwrap()
			.iter()
			.zip(dm["primitives"].as_array().unwrap())
			.enumerate()
		{
			let dattrs = dp["attributes"].as_object().unwrap();
			assert!(
				!dattrs.contains_key("COLOR_0"),
				"{name} mesh {mi} prim {pi} still has COLOR_0"
			);
			for (attr, sval) in sp["attributes"].as_object().unwrap() {
				if attr == "COLOR_0" {
					continue;
				}
				let dval = dattrs
					.get(attr)
					.unwrap_or_else(|| panic!("{name} missing attribute {attr}"));
				assert_accessor_matches(
					name,
					attr,
					source,
					sval.as_u64().unwrap() as usize,
					bundled,
					dval.as_u64().unwrap() as usize,
				);
			}
			if let Some(si) = sp.get("indices").and_then(Value::as_u64) {
				let di = dp["indices"].as_u64().unwrap();
				assert_accessor_matches(name, "indices", source, si as usize, bundled, di as usize);
			}
			if let Some(stargets) = sp.get("targets").and_then(Value::as_array) {
				let dtargets = dp["targets"].as_array().unwrap();
				assert_eq!(stargets.len(), dtargets.len());
				for (st, dt) in stargets.iter().zip(dtargets) {
					assert!(
						dt.get("NORMAL").is_none(),
						"{name} mesh {mi} prim {pi} still has morph:NORMAL"
					);
					for (attr, sval) in st.as_object().unwrap() {
						if attr == "NORMAL" {
							continue;
						}
						assert_accessor_matches(
							name,
							attr,
							source,
							sval.as_u64().unwrap() as usize,
							bundled,
							dt[attr].as_u64().unwrap() as usize,
						);
					}
				}
			}
		}
	}
	assert_animations_preserved(name, source, bundled);
}

/// Every model the game ships, by the names under `assets/models`.
fn shipped_models() -> Vec<String> {
	let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models");
	let mut names: Vec<String> = std::fs::read_dir(&directory)
		.unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
		.filter_map(|entry| entry.ok()?.file_name().into_string().ok())
		.filter(|name| {
			Path::new(name)
				.extension()
				.is_some_and(|extension| extension.eq_ignore_ascii_case("glb"))
		})
		.filter_map(|name| name.strip_suffix(".glb").map(ToOwned::to_owned))
		.collect();
	names.sort();
	names
}

/// The art build writes every vertex's ink weight in the red of `COLOR_1`,
/// and the mask colours it used to ride beside in white `COLOR_0`, which
/// gltfpack strips. The bundle's copy must keep the weights byte for byte,
/// on every primitive that carries them, and carry no mask colours at all.
#[test]
fn every_bundled_model_keeps_its_ink_weights_and_no_mask_colours() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR"));
	let models = shipped_models();
	assert_eq!(models.len(), 16, "{models:?}");

	for name in models {
		let source = read(&root.join(format!("../../assets/models/{name}.glb")));
		let bundled = read(&root.join(format!("assets/models/{name}.glb")));
		assert_geometry_and_animations_preserved(&name, &source, &bundled);
		let source_meshes = source.json["meshes"].as_array().unwrap();
		let bundled_meshes = bundled.json["meshes"].as_array().unwrap();
		let mut weights = 0;
		for (mi, (source_mesh, bundled_mesh)) in
			source_meshes.iter().zip(bundled_meshes).enumerate()
		{
			for (pi, (source_primitive, bundled_primitive)) in source_mesh["primitives"]
				.as_array()
				.unwrap()
				.iter()
				.zip(bundled_mesh["primitives"].as_array().unwrap())
				.enumerate()
			{
				let source_attributes = source_primitive["attributes"].as_object().unwrap();
				let bundled_attributes = bundled_primitive["attributes"].as_object().unwrap();
				assert!(
					!bundled_attributes.contains_key("COLOR_0"),
					"{name} mesh {mi} prim {pi} kept its mask colours"
				);
				// The art build writes a weight for every vertex of every
				// primitive, so none may arrive without one.
				let weight = source_attributes
					.get("COLOR_1")
					.unwrap_or_else(|| panic!("{name} mesh {mi} prim {pi} carries no ink weights"));
				weights += 1;
				let kept = bundled_attributes
					.get("COLOR_1")
					.unwrap_or_else(|| panic!("{name} mesh {mi} prim {pi} lost its ink weights"));
				assert_accessor_matches(
					&name,
					"COLOR_1",
					&source,
					weight.as_u64().unwrap() as usize,
					&bundled,
					kept.as_u64().unwrap() as usize,
				);
			}
		}
		assert!(weights != 0, "{name} carries no ink weights");
	}
}

/// Every bundled model must load cleanly in `leptoskit_3d` with identical
/// geometry counts, node names, morph target names, animation clip names,
/// and bit-exact clip durations.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn every_bundled_model_loads_in_leptoskit_3d_with_matching_clips() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR"));
	let models = shipped_models();
	assert_eq!(models.len(), 16, "{models:?}");

	for name in models {
		let source_bytes =
			std::fs::read(root.join(format!("../../assets/models/{name}.glb"))).unwrap();
		let bundled_bytes = std::fs::read(root.join(format!("assets/models/{name}.glb"))).unwrap();
		let source = leptoskit_3d::Asset::from_slice(&source_bytes)
			.unwrap_or_else(|error| panic!("source {name}: {error}"));
		let bundled = leptoskit_3d::Asset::from_slice(&bundled_bytes)
			.unwrap_or_else(|error| panic!("bundled {name}: {error}"));

		assert_eq!(
			bundled.vertex_count(),
			source.vertex_count(),
			"{name} vertices"
		);
		assert_eq!(
			bundled.triangle_count(),
			source.triangle_count(),
			"{name} triangles"
		);
		assert_eq!(bundled.mesh_count(), source.mesh_count(), "{name} meshes");
		assert_eq!(bundled.skin_count(), source.skin_count(), "{name} skins");
		assert_eq!(
			bundled.node_names().collect::<Vec<_>>(),
			source.node_names().collect::<Vec<_>>(),
			"{name} nodes"
		);
		assert_eq!(
			bundled.morph_target_names(),
			source.morph_target_names(),
			"{name} morph targets"
		);
		let source_clips: Vec<&str> = source.clip_names().collect();
		let bundled_clips: Vec<&str> = bundled.clip_names().collect();
		assert_eq!(bundled_clips, source_clips, "{name} clip names");
		for clip in source_clips {
			assert_eq!(
				bundled.clip_duration(clip).map(f32::to_bits),
				source.clip_duration(clip).map(f32::to_bits),
				"{name} clip {clip} duration"
			);
		}
	}
}

#[test]
fn bundled_reapers_replace_placeholder_colours_and_keep_authored_geometry() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR"));
	for name in [
		"reaper_harvester",
		"reaper_ferryman",
		"reaper_weigher",
		"reaper_chooser",
		"reaper_hollow",
		"reaper_mourner",
		"weapons",
	] {
		let source = read(&root.join(format!("../../assets/models/{name}.glb")));
		let bundled = read(&root.join(format!("assets/models/{name}.glb")));
		assert_geometry_and_animations_preserved(name, &source, &bundled);
		for material in bundled.json["materials"].as_array().unwrap() {
			let surface = material["name"]
				.as_str()
				.unwrap()
				.split('.')
				.next()
				.unwrap();
			let pbr = &material["pbrMetallicRoughness"];
			assert_eq!(
				pbr["baseColorFactor"],
				serde_json::json!([1.0, 1.0, 1.0, 1.0]),
				"{name}/{surface} darkens the game's tint"
			);
			let metal = matches!(surface, "metal" | "gold");
			assert_eq!(
				pbr["metallicFactor"].as_f64().unwrap(),
				if metal { 1.0 } else { 0.0 }
			);
			if metal {
				assert!(
					pbr["roughnessFactor"].as_f64().unwrap() <= 0.5,
					"{name}/{surface} lost its metal finish"
				);
			}
			if surface == "cloth" {
				assert_eq!(pbr["roughnessFactor"].as_f64().unwrap(), 0.95);
			}
		}
	}
}

#[test]
fn husks_keep_their_authored_materials() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR"));
	let mut checked = 0;
	for entry in std::fs::read_dir(root.join("../../assets/models")).unwrap() {
		let source_path = entry.unwrap().path();
		let name = source_path.file_name().unwrap().to_str().unwrap();
		if !name.starts_with("husk_")
			|| !source_path
				.extension()
				.is_some_and(|extension| extension.eq_ignore_ascii_case("glb"))
		{
			continue;
		}
		let source = read(&source_path);
		let bundled = read(&root.join("assets/models").join(name));
		assert_eq!(
			source.json["materials"], bundled.json["materials"],
			"{name}"
		);
		assert_geometry_and_animations_preserved(name, &source, &bundled);
		checked += 1;
	}
	assert!(checked >= 5, "the test must read the shipped husks");
}
