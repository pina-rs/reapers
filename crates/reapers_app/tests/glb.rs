//! What `build.rs` keeps of a model as it mirrors it for the renderer: the
//! art build's mask colours (`COLOR_0`) and morph normal deltas go, lossless
//! animation and raw buffer compaction run, and everything retained stays byte
//! for byte, the ink weights the art build writes as `COLOR_1` above all.

#[path = "../build/glb.rs"]
mod glb;

use std::f32::consts::FRAC_1_SQRT_2;

use serde_json::Value;
use serde_json::json;

/// Three vertices, as each attribute's bytes.
const POSITIONS: [u8; 36] = {
	let mut bytes = [0; 36];
	// (0, 0, 0), (1, 0, 0), (0, 1, 0) as little-endian f32.
	bytes[14] = 0x80;
	bytes[15] = 0x3F;
	bytes[30] = 0x80;
	bytes[31] = 0x3F;
	bytes
};
const MASKS: [u8; 12] = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255];
const INK_WEIGHTS: [u8; 12] = [128, 0, 0, 255, 0, 0, 0, 255, 255, 0, 0, 255];
const INDICES: [u8; 8] = [0, 0, 1, 0, 2, 0, 0, 0];

fn pack_glb(gltf: &Value, raw_bin: &[u8]) -> Vec<u8> {
	let mut bin = raw_bin.to_vec();
	while !bin.len().is_multiple_of(4) {
		bin.push(0);
	}
	let mut gltf = gltf.clone();
	if let Some(buffer0) = gltf.get_mut("buffers").and_then(|b| b.get_mut(0)) {
		buffer0["byteLength"] = json!(bin.len());
	}
	let mut text = serde_json::to_vec(&gltf).unwrap();
	while !text.len().is_multiple_of(4) {
		text.push(b' ');
	}
	let total = 12 + 8 + text.len() + 8 + bin.len();
	let mut glb = Vec::with_capacity(total);
	glb.extend_from_slice(b"glTF");
	glb.extend_from_slice(&2_u32.to_le_bytes());
	glb.extend_from_slice(&u32::try_from(total).unwrap().to_le_bytes());
	glb.extend_from_slice(&u32::try_from(text.len()).unwrap().to_le_bytes());
	glb.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
	glb.extend_from_slice(&text);
	glb.extend_from_slice(&u32::try_from(bin.len()).unwrap().to_le_bytes());
	glb.extend_from_slice(&0x004E_4942_u32.to_le_bytes());
	glb.extend_from_slice(&bin);
	glb
}

fn f32_bytes(values: &[f32]) -> Vec<u8> {
	let mut out = Vec::with_capacity(values.len() * 4);
	for &value in values {
		out.extend_from_slice(&value.to_le_bytes());
	}
	out
}

#[derive(Default)]
struct BinBuilder {
	bin: Vec<u8>,
	views: Vec<Value>,
	accessors: Vec<Value>,
}

impl BinBuilder {
	fn push_view(&mut self, bytes: &[u8], mut accessor: Value) -> usize {
		while !self.bin.len().is_multiple_of(4) {
			self.bin.push(0);
		}
		self.views.push(json!({
			"buffer": 0,
			"byteOffset": self.bin.len(),
			"byteLength": bytes.len(),
		}));
		self.bin.extend_from_slice(bytes);
		accessor["bufferView"] = json!(self.views.len() - 1);
		self.accessors.push(accessor);
		self.accessors.len() - 1
	}

	fn push_shared_view(&mut self, slices: &[(&[u8], Value)]) -> (usize, Vec<usize>) {
		while !self.bin.len().is_multiple_of(4) {
			self.bin.push(0);
		}
		let start = self.bin.len();
		let bv_idx = self.views.len();
		let mut acc_indices = Vec::with_capacity(slices.len());
		let mut offset = 0;
		for (bytes, accessor) in slices {
			self.bin.extend_from_slice(bytes);
			let mut acc = accessor.clone();
			acc["bufferView"] = json!(bv_idx);
			acc["byteOffset"] = json!(offset);
			self.accessors.push(acc);
			acc_indices.push(self.accessors.len() - 1);
			offset += bytes.len();
		}
		self.views.push(json!({
			"buffer": 0,
			"byteOffset": start,
			"byteLength": offset,
		}));
		(bv_idx, acc_indices)
	}
}

/// A one-triangle model whose primitive carries `colours`, each a set's
/// name and bytes, in a material whose base colour is not white.
fn model(colours: &[(&str, &[u8])]) -> Vec<u8> {
	let mut bin = Vec::new();
	let mut views = Vec::new();
	let mut accessors = Vec::new();
	let mut attributes = serde_json::Map::new();
	let mut slice = |bytes: &[u8], accessor: Value| {
		views.push(json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len() }));
		bin.extend_from_slice(bytes);
		let mut accessor = accessor;
		accessor["bufferView"] = json!(views.len() - 1);
		accessors.push(accessor);
		accessors.len() - 1
	};
	let position = slice(
		&POSITIONS,
		json!({
			"componentType": 5126, "count": 3, "type": "VEC3",
			"min": [0, 0, 0], "max": [1, 1, 0],
		}),
	);
	attributes.insert("POSITION".to_owned(), json!(position));
	for (name, bytes) in colours {
		let colour = slice(
			bytes,
			json!({ "componentType": 5121, "normalized": true, "count": 3, "type": "VEC4" }),
		);
		attributes.insert((*name).to_owned(), json!(colour));
	}
	let indices = slice(
		&INDICES[..6],
		json!({ "componentType": 5123, "count": 3, "type": "SCALAR" }),
	);
	let gltf = json!({
		"asset": { "version": "2.0" },
		"buffers": [{ "byteLength": bin.len() }],
		"bufferViews": views,
		"accessors": accessors,
		"materials": [{
			"name": "cloth",
			"pbrMetallicRoughness": { "baseColorFactor": [0.2, 0.3, 0.4, 1.0] }
		}],
		"meshes": [{
			"primitives": [{ "attributes": attributes, "indices": indices, "material": 0 }]
		}],
		"nodes": [{ "mesh": 0 }],
		"scenes": [{ "nodes": [0] }],
	});
	pack_glb(&gltf, &bin)
}

/// A model's JSON and binary chunk.
fn chunks(glb: &[u8]) -> (Value, Vec<u8>) {
	let word = |at: usize| u32::from_le_bytes(glb[at..at + 4].try_into().unwrap()) as usize;
	let text = word(12);
	let bin = 20 + text;
	(
		serde_json::from_slice(&glb[20..bin]).unwrap(),
		glb[bin + 8..bin + 8 + word(bin)].to_vec(),
	)
}

/// Reads the exact tightly-packed byte slice for an uncompressed accessor.
fn accessor_bytes(json: &Value, bin: &[u8], accessor_idx: usize) -> Vec<u8> {
	let acc = &json["accessors"][accessor_idx];
	let bv = &json["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
	let bv_off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
	let acc_off = acc.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
	let comp_size = match acc["componentType"].as_u64().unwrap() {
		5120 | 5121 => 1,
		5122 | 5123 => 2,
		5125 | 5126 => 4,
		other => panic!("unexpected componentType {other}"),
	};
	let width = match acc["type"].as_str().unwrap() {
		"SCALAR" => 1,
		"VEC2" => 2,
		"VEC3" => 3,
		"VEC4" | "MAT2" => 4,
		"MAT3" => 9,
		"MAT4" => 16,
		other => panic!("unexpected type {other}"),
	};
	let len = acc["count"].as_u64().unwrap() as usize * width * comp_size;
	let start = bv_off + acc_off;
	bin[start..start + len].to_vec()
}

/// The bytes of the attribute `name` of the model's one primitive.
fn attribute(glb: &[u8], name: &str) -> Option<Vec<u8>> {
	let (json, bin) = chunks(glb);
	let accessor = json["meshes"][0]["primitives"][0]["attributes"].get(name)?;
	let view = &json["bufferViews"]
		[json["accessors"][accessor.as_u64()? as usize]["bufferView"].as_u64()? as usize];
	let start = view["byteOffset"].as_u64()? as usize;
	Some(bin[start..start + view["byteLength"].as_u64()? as usize].to_vec())
}

#[test]
fn the_mask_colours_go_and_the_ink_weights_stay() {
	let source = model(&[("COLOR_0", &MASKS), ("COLOR_1", &INK_WEIGHTS)]);
	let drawn = glb::for_renderer(source.clone(), true);
	assert_eq!(attribute(&drawn, "COLOR_0"), None);
	assert_eq!(
		attribute(&drawn, "COLOR_1").as_deref(),
		Some(&INK_WEIGHTS[..])
	);
	assert_eq!(
		attribute(&drawn, "POSITION").as_deref(),
		Some(&POSITIONS[..])
	);
	let (json, bin) = chunks(&drawn);
	assert_eq!(bin.len() + MASKS.len(), chunks(&source).1.len());
	assert_eq!(json["accessors"].as_array().unwrap().len(), 3);
	assert_eq!(
		json["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"],
		json!([1.0, 1.0, 1.0, 1.0]),
		"a reaper's material is whitened for the print"
	);
	let indices = json["meshes"][0]["primitives"][0]["indices"]
		.as_u64()
		.unwrap();
	assert_eq!(json["accessors"][indices as usize]["count"], 3);
}

#[test]
fn a_model_without_ink_weights_loses_only_its_mask_colours() {
	let drawn = glb::for_renderer(model(&[("COLOR_0", &MASKS)]), false);
	let (json, _) = chunks(&drawn);
	let attributes = json["meshes"][0]["primitives"][0]["attributes"]
		.as_object()
		.unwrap();
	assert_eq!(attributes.keys().collect::<Vec<_>>(), ["POSITION"]);
	assert_eq!(
		attribute(&drawn, "POSITION").as_deref(),
		Some(&POSITIONS[..])
	);
	assert_eq!(
		json["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"],
		json!([0.2, 0.3, 0.4, 1.0]),
		"a husk keeps its authored material"
	);
}

#[test]
fn a_model_with_only_ink_weights_keeps_every_byte() {
	let source = model(&[("COLOR_1", &INK_WEIGHTS)]);
	let drawn = glb::for_renderer(source.clone(), false);
	assert_eq!(chunks(&drawn).1, chunks(&source).1);
	assert_eq!(
		attribute(&drawn, "COLOR_1").as_deref(),
		Some(&INK_WEIGHTS[..])
	);
}

#[test]
fn morph_normal_deltas_go_while_positions_and_target_count_stay() {
	let morph_pos_0 = f32_bytes(&[0.1, 0.0, 0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.3]);
	let morph_pos_1 = f32_bytes(&[0.0, -0.1, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0, -0.2]);
	let morph_norm_0 = f32_bytes(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
	let morph_norm_1 = f32_bytes(&[0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]);
	let vec3 = || json!({ "componentType": 5126, "count": 3, "type": "VEC3" });

	let mut b = BinBuilder::default();
	let pos = b.push_view(&POSITIONS, vec3());
	let color1 = b.push_view(
		&INK_WEIGHTS,
		json!({ "componentType": 5121, "normalized": true, "count": 3, "type": "VEC4" }),
	);
	let idx = b.push_view(
		&INDICES[..6],
		json!({ "componentType": 5123, "count": 3, "type": "SCALAR" }),
	);
	let mp0 = b.push_view(&morph_pos_0, vec3());
	let mp1 = b.push_view(&morph_pos_1, vec3());
	let mn0 = b.push_view(&morph_norm_0, vec3());
	let mn1 = b.push_view(&morph_norm_1, vec3());

	let gltf = json!({
		"asset": { "version": "2.0" },
		"buffers": [{ "byteLength": b.bin.len() }],
		"bufferViews": b.views,
		"accessors": b.accessors,
		"meshes": [{
			"extras": { "targetNames": ["sway", "billow"] },
			"primitives": [{
				"attributes": { "POSITION": pos, "COLOR_1": color1 },
				"indices": idx,
				"targets": [
					{ "POSITION": mp0, "NORMAL": mn0 },
					{ "POSITION": mp1, "NORMAL": mn1 },
				],
			}],
		}],
		"nodes": [{ "mesh": 0 }],
		"scenes": [{ "nodes": [0] }],
	});
	let source = pack_glb(&gltf, &b.bin);
	let drawn = glb::for_renderer(source.clone(), false);
	let (json, drawn_bin) = chunks(&drawn);

	let targets = json["meshes"][0]["primitives"][0]["targets"]
		.as_array()
		.unwrap();
	assert_eq!(targets.len(), 2, "morph target count must stay identical");
	for target in targets {
		assert!(
			target.get("NORMAL").is_none(),
			"morph:NORMAL must be removed"
		);
		assert!(target.get("POSITION").is_some(), "morph:POSITION must stay");
	}
	let p0 = targets[0]["POSITION"].as_u64().unwrap() as usize;
	let p1 = targets[1]["POSITION"].as_u64().unwrap() as usize;
	assert_eq!(accessor_bytes(&json, &drawn_bin, p0), morph_pos_0);
	assert_eq!(accessor_bytes(&json, &drawn_bin, p1), morph_pos_1);
	assert_eq!(
		attribute(&drawn, "COLOR_1").as_deref(),
		Some(&INK_WEIGHTS[..])
	);
	assert_eq!(
		drawn_bin.len() + morph_norm_0.len() + morph_norm_1.len(),
		chunks(&source).1.len()
	);
	assert_eq!(json["accessors"].as_array().unwrap().len(), 5);
}

#[test]
fn constant_rest_animation_channels_prune_and_preserve_clip_duration() {
	let mut b = BinBuilder::default();
	let vec3 = |c: u64| json!({ "componentType": 5126, "count": c, "type": "VEC3" });
	let vec4 = |c: u64| json!({ "componentType": 5126, "count": c, "type": "VEC4" });
	let time = |max: f64| {
		json!({
			"componentType": 5126, "count": 2, "type": "SCALAR",
			"min": [0.0], "max": [max],
		})
	};

	let pos = b.push_view(&POSITIONS, vec3(3));
	let mp = b.push_view(
		&f32_bytes(&[0.1, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.1]),
		vec3(3),
	);
	let idx = b.push_view(
		&INDICES[..6],
		json!({ "componentType": 5123, "count": 3, "type": "SCALAR" }),
	);
	let t_one = b.push_view(&f32_bytes(&[0.0, 1.0]), time(1.0));
	let t_long = b.push_view(&f32_bytes(&[0.0, 2.5]), time(2.5));
	let t_short = b.push_view(&f32_bytes(&[0.0, 0.5]), time(0.5));
	let anim_trans = b.push_view(&f32_bytes(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0]), vec3(2));
	let rest_rot_neg = b.push_view(
		&f32_bytes(&[0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -1.0]),
		vec4(2),
	);
	let rest_weights = b.push_view(
		&[0_u8, 0, 0, 0],
		json!({ "componentType": 5121, "normalized": true, "count": 4, "type": "SCALAR" }),
	);
	let rest_n1_trans = b.push_view(&f32_bytes(&[1.0, 2.0, 3.0, 1.0, 2.0, 3.0]), vec3(2));
	let rest_scale = b.push_view(&f32_bytes(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]), vec3(2));
	let rest_rot_pos = b.push_view(
		&f32_bytes(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
		vec4(2),
	);

	let gltf = json!({
		"asset": { "version": "2.0" },
		"buffers": [{ "byteLength": b.bin.len() }],
		"bufferViews": b.views,
		"accessors": b.accessors,
		"meshes": [{ "primitives": [{
			"attributes": { "POSITION": pos }, "indices": idx,
			"targets": [{ "POSITION": mp }, { "POSITION": mp }],
		}] }],
		"nodes": [{ "mesh": 0 }, { "translation": [1.0, 2.0, 3.0] }],
		"animations": [
			{
				"name": "idle",
				"samplers": [
					{ "input": t_one, "output": anim_trans },
					{ "input": t_one, "output": rest_rot_neg },
					{ "input": t_one, "output": rest_weights },
					{ "input": t_one, "output": rest_n1_trans },
				],
				"channels": [
					{ "sampler": 0, "target": { "node": 0, "path": "translation" } },
					{ "sampler": 1, "target": { "node": 0, "path": "rotation" } },
					{ "sampler": 2, "target": { "node": 0, "path": "weights" } },
					{ "sampler": 3, "target": { "node": 1, "path": "translation" } },
				],
			},
			{
				"name": "hold_rest",
				"samplers": [
					{ "input": t_long, "output": rest_scale },
					{ "input": t_short, "output": rest_rot_pos },
				],
				"channels": [
					{ "sampler": 0, "target": { "node": 1, "path": "scale" } },
					{ "sampler": 1, "target": { "node": 1, "path": "rotation" } },
				],
			},
		],
		"scenes": [{ "nodes": [0, 1] }],
	});

	let source = pack_glb(&gltf, &b.bin);
	let drawn = glb::for_renderer(source.clone(), false);
	let (json, drawn_bin) = chunks(&drawn);

	let idle = &json["animations"][0];
	assert_eq!(idle["channels"].as_array().unwrap().len(), 1);
	assert_eq!(idle["channels"][0]["target"]["path"], "translation");
	assert_eq!(idle["channels"][0]["sampler"], 0);
	assert_eq!(idle["samplers"].as_array().unwrap().len(), 1);
	let out_idx = idle["samplers"][0]["output"].as_u64().unwrap() as usize;
	assert_eq!(
		accessor_bytes(&json, &drawn_bin, out_idx),
		f32_bytes(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0])
	);

	let hold = &json["animations"][1];
	assert_eq!(hold["channels"].as_array().unwrap().len(), 1);
	assert_eq!(hold["channels"][0]["target"]["path"], "scale");
	let hold_in = hold["samplers"][0]["input"].as_u64().unwrap() as usize;
	assert_eq!(
		accessor_bytes(&json, &drawn_bin, hold_in),
		f32_bytes(&[0.0, 2.5])
	);
	assert!(drawn_bin.len() < chunks(&source).1.len());
}

#[test]
fn constant_rest_channels_stay_when_another_clip_animates_that_target() {
	let mut b = BinBuilder::default();
	let pos = b.push_view(
		&POSITIONS,
		json!({ "componentType": 5126, "count": 3, "type": "VEC3" }),
	);
	let idx = b.push_view(
		&INDICES[..6],
		json!({ "componentType": 5123, "count": 3, "type": "SCALAR" }),
	);
	let times = b.push_view(
		&f32_bytes(&[0.0, 1.0]),
		json!({ "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0.0], "max": [1.0] }),
	);
	let swing_rot = b.push_view(
		&f32_bytes(&[0.0, 0.0, 0.0, 1.0, 0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2]),
		json!({ "componentType": 5126, "count": 2, "type": "VEC4" }),
	);
	let rest_rot = b.push_view(
		&f32_bytes(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
		json!({ "componentType": 5126, "count": 2, "type": "VEC4" }),
	);
	let rest_scale = b.push_view(
		&f32_bytes(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
		json!({ "componentType": 5126, "count": 2, "type": "VEC3" }),
	);

	let gltf = json!({
		"asset": { "version": "2.0" },
		"buffers": [{ "byteLength": b.bin.len() }],
		"bufferViews": b.views,
		"accessors": b.accessors,
		"meshes": [{ "primitives": [{ "attributes": { "POSITION": pos }, "indices": idx }] }],
		"nodes": [{ "mesh": 0 }],
		"animations": [
			{
				"name": "swing",
				"samplers": [{ "input": times, "output": swing_rot }],
				"channels": [{ "sampler": 0, "target": { "node": 0, "path": "rotation" } }],
			},
			{
				"name": "rest_idle",
				"samplers": [
					{ "input": times, "output": rest_rot },
					{ "input": times, "output": rest_scale },
				],
				"channels": [
					{ "sampler": 0, "target": { "node": 0, "path": "rotation" } },
					{ "sampler": 1, "target": { "node": 0, "path": "scale" } },
				],
			},
		],
		"scenes": [{ "nodes": [0] }],
	});

	let drawn = glb::for_renderer(pack_glb(&gltf, &b.bin), false);
	let (json, _) = chunks(&drawn);
	let rest_idle_channels = json["animations"][1]["channels"].as_array().unwrap();
	assert_eq!(
		rest_idle_channels.len(),
		1,
		"unused scale channel prunes while crossfade-relevant rotation stays"
	);
	assert_eq!(rest_idle_channels[0]["target"]["path"], "rotation");
}

#[test]
fn shared_uncompressed_buffer_view_deduplicates_identical_and_prefix_slices() {
	let mut b = BinBuilder::default();
	let vec3 = || json!({ "componentType": 5126, "count": 3, "type": "VEC3" });
	let pos = b.push_view(&POSITIONS, vec3());
	let mp = b.push_view(
		&f32_bytes(&[0.1, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.1]),
		vec3(),
	);
	let idx = b.push_view(
		&INDICES[..6],
		json!({ "componentType": 5123, "count": 3, "type": "SCALAR" }),
	);

	// Shared timestamp view: 3-key ramp (12 B) + 2-key prefix (8 B) = 20 B -> 12 B.
	let t3 = f32_bytes(&[0.0, 1.0, 2.0]);
	let t2 = f32_bytes(&[0.0, 1.0]);
	let t_acc = |count: u64, max: f64| {
		json!({
			"componentType": 5126, "count": count, "type": "SCALAR",
			"min": [0.0], "max": [max],
		})
	};
	let (t_bv, t_accs) = b.push_shared_view(&[(&t3, t_acc(3, 2.0)), (&t2, t_acc(2, 1.0))]);

	// Shared weights view: 2 identical 6 B + 1 4 B prefix + 1 distinct 4 B = 20 B -> 10 B.
	let w_shared: [u8; 6] = [10, 20, 30, 40, 50, 60];
	let w_prefix: [u8; 4] = [10, 20, 30, 40];
	let w_other: [u8; 4] = [99, 88, 77, 66];
	let w_acc =
		|c: u64| json!({ "componentType": 5121, "normalized": true, "count": c, "type": "SCALAR" });
	let (w_bv, w_accs) = b.push_shared_view(&[
		(&w_shared, w_acc(6)),
		(&w_shared, w_acc(6)),
		(&w_prefix, w_acc(4)),
		(&w_other, w_acc(4)),
	]);

	let gltf = json!({
		"asset": { "version": "2.0" },
		"buffers": [{ "byteLength": b.bin.len() }],
		"bufferViews": b.views,
		"accessors": b.accessors,
		"meshes": [{ "primitives": [{
			"attributes": { "POSITION": pos }, "indices": idx,
			"targets": [{ "POSITION": mp }, { "POSITION": mp }],
		}] }],
		"nodes": [{ "mesh": 0 }, { "mesh": 0 }, { "mesh": 0 }, { "mesh": 0 }],
		"animations": [{
			"name": "morph_shared",
			"samplers": [
				{ "input": t_accs[0], "output": w_accs[0] },
				{ "input": t_accs[0], "output": w_accs[1] },
				{ "input": t_accs[1], "output": w_accs[2] },
				{ "input": t_accs[1], "output": w_accs[3] },
			],
			"channels": [
				{ "sampler": 0, "target": { "node": 0, "path": "weights" } },
				{ "sampler": 1, "target": { "node": 1, "path": "weights" } },
				{ "sampler": 2, "target": { "node": 2, "path": "weights" } },
				{ "sampler": 3, "target": { "node": 3, "path": "weights" } },
			],
		}],
		"scenes": [{ "nodes": [0, 1, 2, 3] }],
	});

	let source = pack_glb(&gltf, &b.bin);
	let drawn = glb::for_renderer(source.clone(), false);
	let (json, drawn_bin) = chunks(&drawn);

	assert_eq!(json["bufferViews"][t_bv]["byteLength"], 12);
	assert_eq!(json["bufferViews"][w_bv]["byteLength"], 10);
	assert_eq!(drawn_bin.len() + 16, chunks(&source).1.len());

	let anim = &json["animations"][0];
	assert_eq!(anim["samplers"].as_array().unwrap().len(), 3);
	assert_eq!(
		anim["channels"][0]["sampler"],
		anim["channels"][1]["sampler"]
	);

	let expected: [(&[u8], &[u8]); 4] = [
		(&t3, &w_shared),
		(&t3, &w_shared),
		(&t2, &w_prefix),
		(&t2, &w_other),
	];
	for (ch, (exp_in, exp_out)) in anim["channels"].as_array().unwrap().iter().zip(expected) {
		let s = &anim["samplers"][ch["sampler"].as_u64().unwrap() as usize];
		let i_idx = s["input"].as_u64().unwrap() as usize;
		let o_idx = s["output"].as_u64().unwrap() as usize;
		assert_eq!(accessor_bytes(&json, &drawn_bin, i_idx), exp_in);
		assert_eq!(accessor_bytes(&json, &drawn_bin, o_idx), exp_out);
	}
}

fn meshopt_view(
	fallback: (usize, usize),
	bin: (usize, usize),
	stride: u64,
	target: u64,
	mode: &str,
	filter: Option<&str>,
) -> Value {
	let mut ext = json!({
		"buffer": 0, "byteOffset": bin.0, "byteLength": bin.1,
		"count": 3, "byteStride": stride, "mode": mode,
	});
	if let Some(f) = filter {
		ext["filter"] = json!(f);
	}
	let mut bv = json!({
		"buffer": 1, "byteOffset": fallback.0, "byteLength": fallback.1,
		"target": target, "extensions": { "EXT_meshopt_compression": ext },
	});
	if mode == "ATTRIBUTES" {
		bv["byteStride"] = json!(stride);
	}
	bv
}

#[test]
fn meshopt_compressed_geometry_views_stay_intact_across_compaction() {
	const ARRAY_BUFFER: u64 = 34_962;
	const ELEMENT_ARRAY_BUFFER: u64 = 34_963;

	let pos: [u8; 16] = [0xA0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
	let norm: [u8; 12] = [
		0xA0, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B,
	];
	let idx: [u8; 8] = [0xE0, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27];

	let mut bin = Vec::new();
	let pos_off = bin.len();
	bin.extend_from_slice(&pos);
	let mask_off = bin.len();
	bin.extend_from_slice(&MASKS);
	let norm_off = bin.len();
	bin.extend_from_slice(&norm);
	let idx_off = bin.len();
	bin.extend_from_slice(&idx);

	let gltf = json!({
		"asset": { "version": "2.0" },
		"extensionsUsed": ["EXT_meshopt_compression"],
		"extensionsRequired": ["EXT_meshopt_compression"],
		"buffers": [
			{ "byteLength": bin.len() },
			{
				"byteLength": 128,
				"extensions": { "EXT_meshopt_compression": { "fallback": true } },
			},
		],
		"bufferViews": [
			meshopt_view((0, 24), (pos_off, pos.len()), 8, ARRAY_BUFFER, "ATTRIBUTES", None),
			{
				"buffer": 0, "byteOffset": mask_off,
				"byteLength": MASKS.len(), "target": ARRAY_BUFFER,
			},
			meshopt_view(
				(24, 12), (norm_off, norm.len()), 4, ARRAY_BUFFER, "ATTRIBUTES", Some("OCTAHEDRAL"),
			),
			meshopt_view(
				(36, 6), (idx_off, idx.len()), 2, ELEMENT_ARRAY_BUFFER, "TRIANGLES", None,
			),
		],
		"accessors": [
			{ "bufferView": 0, "componentType": 5123, "count": 3, "type": "VEC3" },
			{
				"bufferView": 1, "componentType": 5121,
				"normalized": true, "count": 3, "type": "VEC4",
			},
			{
				"bufferView": 2, "componentType": 5120,
				"normalized": true, "count": 3, "type": "VEC3",
			},
			{ "bufferView": 3, "componentType": 5123, "count": 3, "type": "SCALAR" },
		],
		"meshes": [{ "primitives": [{
			"attributes": { "POSITION": 0, "COLOR_0": 1, "NORMAL": 2 }, "indices": 3,
		}] }],
		"nodes": [{ "mesh": 0 }],
		"scenes": [{ "nodes": [0] }],
	});

	let source = pack_glb(&gltf, &bin);
	let drawn = glb::for_renderer(source.clone(), false);
	let (json, drawn_bin) = chunks(&drawn);

	assert_eq!(json["bufferViews"].as_array().unwrap().len(), 3);
	assert_eq!(drawn_bin.len() + MASKS.len(), chunks(&source).1.len());

	let expected: [(&[u8], &str, Option<&str>, u64); 3] = [
		(&pos, "ATTRIBUTES", None, 8),
		(&norm, "ATTRIBUTES", Some("OCTAHEDRAL"), 4),
		(&idx, "TRIANGLES", None, 2),
	];
	for (bv, (bytes, mode, filter, stride)) in
		json["bufferViews"].as_array().unwrap().iter().zip(expected)
	{
		let ext = &bv["extensions"]["EXT_meshopt_compression"];
		let off = ext["byteOffset"].as_u64().unwrap() as usize;
		let len = ext["byteLength"].as_u64().unwrap() as usize;
		assert!(off.is_multiple_of(4));
		assert_eq!(&drawn_bin[off..off + len], bytes);
		assert_eq!(ext["mode"].as_str(), Some(mode));
		assert_eq!(ext.get("filter").and_then(Value::as_str), filter);
		assert_eq!(ext["byteStride"].as_u64(), Some(stride));
		assert_eq!(ext["count"].as_u64(), Some(3));
	}
}
