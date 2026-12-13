//! A model as the game's renderer draws it, made from the art build's
//! `.glb`: `build.rs` runs every model through [`for_renderer`] as it
//! mirrors it, and `tests/glb.rs` holds it to what it must keep.
//!
//! The art build paints each model's vertex colours as masks for the
//! Flutter game's own shader (grime, char, wear and hollowing, in the four
//! channels), in `COLOR_0`. `leptoskit_3d` would multiply them into the
//! colour as colours, so they are left out of every primitive. Morph target
//! `NORMAL` deltas are also stripped (Second Ink uses flat banded shading
//! and `leptoskit_3d` treats missing morph `NORMAL` deltas as zero while
//! keeping morph target counts and `POSITION` deltas intact).
//!
//! After stripping unused attributes, [`for_renderer`] runs lossless
//! build-time compaction over animations and binary buffers:
//! - prunes crossfade-safe constant-rest animation channels while preserving
//!   exact clip durations and glTF 2.0 non-empty clip invariants,
//! - deduplicates identical untargeted accessors and animation samplers, and
//! - repacks untargeted raw (and smaller-as-raw `EXT_meshopt_compression`
//!   attribute) `bufferViews` via exact and aligned-subslice byte sharing.
//!
//! Every retained geometry attribute (`POSITION`, `NORMAL`, `TEXCOORD_0`,
//! `JOINTS_0`, `WEIGHTS_0`, `indices`, `morph:POSITION`, and above all
//! `COLOR_1` ink weights) and every retained `EXT_meshopt_compression`
//! geometry `bufferView` stays byte-for-byte intact. Reapers and weapons
//! also have their materials' base colour made white, so nothing the art
//! build painted tints them: the print gives every colour.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::collections::HashSet;

use serde_json::Value;

/// Tolerance for matching constant animation keyframes against a node's rest pose.
const REST_EPSILON: f32 = 1.0e-5;

/// glTF component type tags (OpenGL enums).
const COMP_BYTE: u64 = 5120;
const COMP_UNSIGNED_BYTE: u64 = 5121;
const COMP_SHORT: u64 = 5122;
const COMP_UNSIGNED_SHORT: u64 = 5123;
const COMP_UNSIGNED_INT: u64 = 5125;
const COMP_FLOAT: u64 = 5126;

/// Limits for build-time meshopt vertex stream decoding.
const MESHOPT_VERTEX_HEADER: u8 = 0xa0;
const MESHOPT_MAX_STRIDE: usize = 256;
const MESHOPT_BLOCK_BYTES: usize = 8192;
const MESHOPT_BLOCK_MAX: usize = 256;
const MESHOPT_BYTE_GROUP: usize = 16;
const MESHOPT_TAIL_MAX: usize = 32;
const MESHOPT_MAX_DECODED_BYTES: usize = 64 * 1024 * 1024;

/// Adapts material metadata to the renderer, strips `COLOR_0` attributes and
/// `morph:NORMAL` deltas, prunes crossfade-safe constant-rest animation
/// channels, deduplicates untargeted animation accessors/samplers and raw byte
/// slices, and compacts the GLB BIN chunk while preserving every retained
/// geometry attribute (`COLOR_1` included) and animation pose.
pub fn for_renderer(glb: Vec<u8>, reaper: bool) -> Vec<u8> {
	let word = |at: usize| -> Option<usize> {
		Some(u32::from_le_bytes(glb.get(at..at + 4)?.try_into().ok()?) as usize)
	};
	let (Some(json_length), Some(json_kind)) = (word(12), word(16)) else {
		return glb;
	};
	if glb.get(..4) != Some(b"glTF") || json_kind != 0x4E4F_534A || glb.len() < 20 + json_length {
		return glb;
	}
	let Ok(mut json) = serde_json::from_slice::<Value>(&glb[20..20 + json_length]) else {
		return glb;
	};
	if !strip_unused_attributes(&mut json) {
		return glb;
	}
	if reaper {
		adapt_reaper_materials(&mut json);
	}

	let bin_chunk_start = 20 + json_length;
	let compacted_bin = compact_bin(&mut json, &glb[bin_chunk_start..]);

	let Ok(mut chunk) = serde_json::to_vec(&json) else {
		return glb;
	};
	// Chunks are padded to four bytes, the JSON with spaces.
	while !chunk.len().is_multiple_of(4) {
		chunk.push(b' ');
	}
	let rest: Vec<u8> = match compacted_bin {
		Some(mut bin) => {
			while !bin.len().is_multiple_of(4) {
				bin.push(0);
			}
			let mut bin_chunk = Vec::with_capacity(8 + bin.len());
			bin_chunk.extend_from_slice(&(bin.len() as u32).to_le_bytes());
			bin_chunk.extend_from_slice(&0x004E_4942_u32.to_le_bytes());
			bin_chunk.extend_from_slice(&bin);
			bin_chunk
		}
		None => glb[bin_chunk_start..].to_vec(),
	};
	let total = 20 + chunk.len() + rest.len();
	let mut out = Vec::with_capacity(total);
	out.extend_from_slice(&glb[..8]);
	out.extend_from_slice(&(total as u32).to_le_bytes());
	out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
	out.extend_from_slice(&glb[16..20]);
	out.extend_from_slice(&chunk);
	out.extend_from_slice(&rest);
	out
}

/// Removes `COLOR_0` from every primitive and `NORMAL` from every morph target
/// while preserving `targets` array lengths and all other attributes.
fn strip_unused_attributes(json: &mut Value) -> bool {
	let Some(meshes) = json.get_mut("meshes").and_then(Value::as_array_mut) else {
		return false;
	};
	for mesh in meshes {
		if let Some(primitives) = mesh.get_mut("primitives").and_then(Value::as_array_mut) {
			for primitive in primitives {
				if let Some(attributes) = primitive
					.get_mut("attributes")
					.and_then(Value::as_object_mut)
				{
					attributes.remove("COLOR_0");
				}
				if let Some(targets) = primitive.get_mut("targets").and_then(Value::as_array_mut) {
					for target in targets {
						if let Some(map) = target.as_object_mut() {
							map.remove("NORMAL");
						}
					}
				}
			}
		}
	}
	true
}

/// Replaces placeholder reaper and weapon materials with white base colour and
/// their named surface finish.
fn adapt_reaper_materials(json: &mut Value) {
	let Some(materials) = json.get_mut("materials").and_then(Value::as_array_mut) else {
		return;
	};
	for material in materials {
		let name = material["name"].as_str().unwrap_or_default();
		let name = name.split('.').next().unwrap_or_default();
		let (roughness, metallic) = reaper_surface(name);
		let pbr = &mut material["pbrMetallicRoughness"];
		let alpha = pbr["baseColorFactor"][3].as_f64().unwrap_or(1.0);
		pbr["baseColorFactor"] = serde_json::json!([1.0, 1.0, 1.0, alpha]);
		pbr["roughnessFactor"] = serde_json::json!(roughness);
		pbr["metallicFactor"] = serde_json::json!(metallic);
	}
}

fn component_size(component_type: u64) -> Option<usize> {
	Some(match component_type {
		COMP_BYTE | COMP_UNSIGNED_BYTE => 1,
		COMP_SHORT | COMP_UNSIGNED_SHORT => 2,
		COMP_UNSIGNED_INT | COMP_FLOAT => 4,
		_ => return None,
	})
}

fn type_width(kind: &str) -> Option<usize> {
	Some(match kind {
		"SCALAR" => 1,
		"VEC2" => 2,
		"VEC3" => 3,
		"VEC4" | "MAT2" => 4,
		"MAT3" => 9,
		"MAT4" => 16,
		_ => return None,
	})
}

fn read_component(bytes: &[u8], component_type: u64, normalized: bool) -> Option<f32> {
	Some(match (component_type, normalized) {
		(COMP_BYTE, true) => (f32::from(*bytes.first()? as i8) / f32::from(i8::MAX)).max(-1.0),
		(COMP_BYTE, false) => f32::from(*bytes.first()? as i8),
		(COMP_UNSIGNED_BYTE, true) => f32::from(*bytes.first()?) / f32::from(u8::MAX),
		(COMP_UNSIGNED_BYTE, false) => f32::from(*bytes.first()?),
		(COMP_SHORT, true) => {
			let raw = i16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]);
			(f32::from(raw) / f32::from(i16::MAX)).max(-1.0)
		}
		(COMP_SHORT, false) => f32::from(i16::from_le_bytes([*bytes.first()?, *bytes.get(1)?])),
		(COMP_UNSIGNED_SHORT, true) => {
			let raw = u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]);
			f32::from(raw) / f32::from(u16::MAX)
		}
		(COMP_UNSIGNED_SHORT, false) => {
			f32::from(u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]))
		}
		(COMP_UNSIGNED_INT, _) => u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as f32,
		(COMP_FLOAT, _) => f32::from_le_bytes(bytes.get(..4)?.try_into().ok()?),
		_ => return None,
	})
}

/// Extracts the exact tightly-packed byte slice for a non-sparse accessor from
/// its decoded `bufferView` bytes.
fn accessor_byte_slice<'a>(acc: &Value, bv_bytes: &'a [u8]) -> Option<&'a [u8]> {
	if acc.get("sparse").is_some() {
		return None;
	}
	let comp_size = component_size(acc.get("componentType")?.as_u64()?)?;
	let width = type_width(acc.get("type")?.as_str()?)?;
	let count = acc.get("count")?.as_u64()? as usize;
	let byte_len = count.checked_mul(width)?.checked_mul(comp_size)?;
	let offset = acc.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
	let end = offset.checked_add(byte_len)?;
	bv_bytes.get(offset..end)
}

/// Decodes a tightly-packed non-sparse accessor into `f32` values using the
/// same component normalization rules as `leptoskit_3d`.
fn accessor_floats(acc: &Value, decoded_bvs: &[Option<Cow<'_, [u8]>>]) -> Option<Vec<f32>> {
	let bv_idx = acc.get("bufferView")?.as_u64()? as usize;
	let bv_bytes = decoded_bvs.get(bv_idx)?.as_deref()?;
	let slice = accessor_byte_slice(acc, bv_bytes)?;
	let comp_type = acc.get("componentType")?.as_u64()?;
	let comp_size = component_size(comp_type)?;
	let normalized = acc
		.get("normalized")
		.and_then(Value::as_bool)
		.unwrap_or(false);
	let mut out = Vec::with_capacity(slice.len() / comp_size);
	for chunk in slice.chunks_exact(comp_size) {
		out.push(read_component(chunk, comp_type, normalized)?);
	}
	Some(out)
}

fn unzigzag8(value: u8) -> u8 {
	(value >> 1) ^ 0_u8.wrapping_sub(value & 1)
}

fn round_ties_away(value: f32) -> i32 {
	(value + if value >= 0.0 { 0.5 } else { -0.5 }) as i32
}

fn decode_packed_group(data: &[u8], pos: &mut usize, output: &mut [u8], bits: usize) -> Option<()> {
	let packed = MESHOPT_BYTE_GROUP * bits / 8;
	let start = *pos;
	*pos = pos.checked_add(packed)?;
	if *pos > data.len() {
		return None;
	}
	let sentinel = (1_u8 << bits) - 1;
	for (index, slot) in output.iter_mut().enumerate() {
		let bit = index * bits;
		let byte = data[start + bit / 8];
		let encoded = (byte >> (8 - bits - bit % 8)) & sentinel;
		*slot = if encoded == sentinel {
			let escaped = *data.get(*pos)?;
			*pos += 1;
			escaped
		} else {
			encoded
		};
	}
	Some(())
}

/// Decodes version-0 `EXT_meshopt_compression` `ATTRIBUTES` vertex data,
/// matching `leptoskit_3d::gltf::meshopt`.
fn decode_meshopt_vertices(source: &[u8], count: usize, stride: usize) -> Option<Vec<u8>> {
	if stride == 0 || stride > MESHOPT_MAX_STRIDE || !stride.is_multiple_of(4) {
		return None;
	}
	let size = count.checked_mul(stride)?;
	if size > MESHOPT_MAX_DECODED_BYTES {
		return None;
	}
	let tail = stride.max(MESHOPT_TAIL_MAX);
	if source.len() < 1 + tail || *source.first()? != MESHOPT_VERTEX_HEADER {
		return None;
	}
	let mut last = [0_u8; MESHOPT_MAX_STRIDE];
	last[..stride].copy_from_slice(&source[source.len() - stride..]);
	let data = &source[..source.len() - tail];
	let mut pos = 1_usize;
	let block = ((MESHOPT_BLOCK_BYTES / stride) & !(MESHOPT_BYTE_GROUP - 1)).min(MESHOPT_BLOCK_MAX);
	if block == 0 {
		return None;
	}
	let mut encoded = [0_u8; MESHOPT_BLOCK_MAX];
	let mut output = vec![0_u8; size];
	let mut offset = 0_usize;

	while offset < count {
		let chunk_size = block.min(count - offset);
		let groups = chunk_size.div_ceil(MESHOPT_BYTE_GROUP);
		for byte in 0..stride {
			let header_size = groups.div_ceil(4);
			let headers = pos;
			pos = pos.checked_add(header_size)?;
			if pos > data.len() {
				return None;
			}
			for group in 0..groups {
				let mode = (data[headers + group / 4] >> ((group % 4) * 2)) & 3;
				let slot =
					&mut encoded[group * MESHOPT_BYTE_GROUP..(group + 1) * MESHOPT_BYTE_GROUP];
				match mode {
					0 => slot.fill(0),
					1 => decode_packed_group(data, &mut pos, slot, 2)?,
					2 => decode_packed_group(data, &mut pos, slot, 4)?,
					_ => {
						let end = pos.checked_add(MESHOPT_BYTE_GROUP)?;
						slot.copy_from_slice(data.get(pos..end)?);
						pos = end;
					}
				}
			}
			let mut previous = last[byte];
			for (vertex, &val) in encoded[..chunk_size].iter().enumerate() {
				previous = previous.wrapping_add(unzigzag8(val));
				output[(offset + vertex) * stride + byte] = previous;
			}
			last[byte] = previous;
		}
		offset += chunk_size;
	}

	(pos == data.len()).then_some(output)
}

fn apply_meshopt_filter(
	data: &mut [u8],
	count: usize,
	stride: usize,
	filter: Option<&str>,
) -> Option<()> {
	match filter.unwrap_or("NONE") {
		"NONE" => Some(()),
		"EXPONENTIAL" if stride.is_multiple_of(4) => {
			for word in data
				.as_chunks_mut::<4>()
				.0
				.iter_mut()
				.take(count * stride / 4)
			{
				let value = u32::from_le_bytes(*word);
				let mantissa = ((value << 8) as i32) >> 8;
				let exponent = (value as i32) >> 24;
				let decoded = mantissa as f32 * 2.0_f32.powi(exponent);
				*word = decoded.to_bits().to_le_bytes();
			}
			Some(())
		}
		"QUATERNION" if stride == 8 => {
			for element in data.as_chunks_mut::<8>().0.iter_mut().take(count) {
				let first = i16::from_le_bytes([element[0], element[1]]);
				let second = i16::from_le_bytes([element[2], element[3]]);
				let third = i16::from_le_bytes([element[4], element[5]]);
				let last = i16::from_le_bytes([element[6], element[7]]);
				let scale = std::f32::consts::FRAC_1_SQRT_2 / f32::from(last | 3);
				let kept = [first, second, third].map(|v| f32::from(v) * scale);
				let dropped = (1.0 - kept.iter().map(|v| v * v).sum::<f32>())
					.max(0.0)
					.sqrt();
				let max = f32::from(i16::MAX);
				let dropped_slot = (last & 3) as usize;
				let mut quat = [0_i16; 4];
				for (offset, value) in kept.into_iter().enumerate() {
					quat[(dropped_slot + offset + 1) & 3] = round_ties_away(value * max) as i16;
				}
				quat[dropped_slot] = round_ties_away(dropped * max) as i16;
				for (index, value) in quat.into_iter().enumerate() {
					element[index * 2..index * 2 + 2].copy_from_slice(&value.to_le_bytes());
				}
			}
			Some(())
		}
		_ => None,
	}
}

fn decode_meshopt_attributes(
	source: &[u8],
	count: usize,
	stride: usize,
	filter: Option<&str>,
) -> Option<Vec<u8>> {
	let mut decoded = decode_meshopt_vertices(source, count, stride)?;
	apply_meshopt_filter(&mut decoded, count, stride, filter)?;
	Some(decoded)
}

/// Decodes untargeted, non-strided, non-image, non-sparse `bufferViews` (plain
/// or `EXT_meshopt_compression` `ATTRIBUTES`), leaving GPU geometry views untouched.
fn decode_untargeted_views<'a>(
	old_bvs: &[Value],
	bin_data: &'a [u8],
	image_bvs: &HashSet<usize>,
	sparse_bvs: &HashSet<usize>,
) -> Vec<Option<Cow<'a, [u8]>>> {
	old_bvs
		.iter()
		.enumerate()
		.map(|(bv_idx, bv)| {
			if image_bvs.contains(&bv_idx)
				|| sparse_bvs.contains(&bv_idx)
				|| bv.get("target").is_some()
				|| bv.get("byteStride").is_some()
			{
				return None;
			}
			if let Some(ext) = bv
				.get("extensions")
				.and_then(|e| e.get("EXT_meshopt_compression"))
			{
				if ext.get("buffer").and_then(Value::as_u64).unwrap_or(0) != 0
					|| ext.get("mode").and_then(Value::as_str) != Some("ATTRIBUTES")
				{
					return None;
				}
				let off = ext.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
				let len = ext.get("byteLength")?.as_u64()? as usize;
				let count = ext.get("count")?.as_u64()? as usize;
				let stride = ext.get("byteStride")?.as_u64()? as usize;
				let filter = ext.get("filter").and_then(Value::as_str);
				let src = bin_data.get(off..off.checked_add(len)?)?;
				return decode_meshopt_attributes(src, count, stride, filter).map(Cow::Owned);
			}
			if bv.get("buffer").and_then(Value::as_u64) != Some(0) {
				return None;
			}
			let off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
			let len = bv.get("byteLength")?.as_u64()? as usize;
			bin_data.get(off..off.checked_add(len)?).map(Cow::Borrowed)
		})
		.collect()
}

fn normalize_quat(q: [f32; 4]) -> [f32; 4] {
	let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
	if len > 1.0e-12 && len.is_finite() {
		[q[0] / len, q[1] / len, q[2] / len, q[3] / len]
	} else {
		[0.0, 0.0, 0.0, 1.0]
	}
}

fn read_f32_array<const N: usize>(value: Option<&Value>, default: [f32; N]) -> [f32; N] {
	let Some(arr) = value.and_then(Value::as_array) else {
		return default;
	};
	if arr.len() != N {
		return default;
	}
	let mut out = default;
	for (slot, item) in out.iter_mut().zip(arr) {
		*slot = item.as_f64().unwrap_or(0.0) as f32;
	}
	out
}

fn vec_matches_rest(values: &[f32], rest: &[f32]) -> bool {
	let width = rest.len();
	if width == 0 || values.is_empty() || !values.len().is_multiple_of(width) {
		return false;
	}
	values.chunks_exact(width).all(|frame| {
		frame
			.iter()
			.zip(rest)
			.all(|(&v, &r)| (v - r).abs() <= REST_EPSILON)
	})
}

fn channel_is_constant_rest(
	path: &str,
	node: &Value,
	meshes: &[Value],
	sampler: &Value,
	accessors: &[Value],
	decoded_bvs: &[Option<Cow<'_, [u8]>>],
) -> bool {
	if node.get("matrix").is_some()
		|| sampler.get("interpolation").and_then(Value::as_str) == Some("CUBICSPLINE")
	{
		return false;
	}
	let Some(out_idx) = sampler.get("output").and_then(Value::as_u64) else {
		return false;
	};
	let Some(out_acc) = accessors.get(out_idx as usize) else {
		return false;
	};
	let Some(values) = accessor_floats(out_acc, decoded_bvs) else {
		return false;
	};
	match path {
		"translation" => {
			let rest = read_f32_array(node.get("translation"), [0.0; 3]);
			vec_matches_rest(&values, &rest)
		}
		"scale" => {
			let rest = read_f32_array(node.get("scale"), [1.0; 3]);
			vec_matches_rest(&values, &rest)
		}
		"rotation" => {
			if values.is_empty() || !values.len().is_multiple_of(4) {
				return false;
			}
			let rest = normalize_quat(read_f32_array(node.get("rotation"), [0.0, 0.0, 0.0, 1.0]));
			values.as_chunks::<4>().0.iter().all(|&chunk| {
				let q = normalize_quat(chunk);
				let pos = (0..4).all(|c| (q[c] - rest[c]).abs() <= REST_EPSILON);
				let neg = (0..4).all(|c| (q[c] + rest[c]).abs() <= REST_EPSILON);
				pos || neg
			})
		}
		"weights" => {
			let Some(mesh_idx) = node.get("mesh").and_then(Value::as_u64) else {
				return false;
			};
			let Some(mesh) = meshes.get(mesh_idx as usize) else {
				return false;
			};
			let target_count = mesh
				.get("primitives")
				.and_then(Value::as_array)
				.into_iter()
				.flatten()
				.filter_map(|p| p.get("targets").and_then(Value::as_array).map(Vec::len))
				.max()
				.unwrap_or(0);
			if target_count == 0 {
				return false;
			}
			let mut rest: Vec<f32> = node
				.get("weights")
				.or_else(|| mesh.get("weights"))
				.and_then(Value::as_array)
				.map_or_else(Vec::new, |arr| {
					arr.iter()
						.map(|v| v.as_f64().unwrap_or(0.0) as f32)
						.collect()
				});
			rest.resize(target_count, 0.0);
			vec_matches_rest(&values, &rest)
		}
		_ => false,
	}
}

struct AnalyzedChannel {
	target: Option<(usize, String)>,
	duration: f32,
	output_count: u64,
	is_constant_rest: bool,
}

fn analyze_animation(
	anim: &Value,
	nodes: &[Value],
	meshes: &[Value],
	accessors: &[Value],
	decoded_bvs: &[Option<Cow<'_, [u8]>>],
	nonrest_targets: &mut HashSet<(usize, String)>,
) -> Option<(f32, Vec<AnalyzedChannel>)> {
	let channels = anim.get("channels")?.as_array()?;
	let samplers = anim.get("samplers")?.as_array()?;
	let mut orig_duration = 0.0_f32;
	let mut can_prune_anim = true;
	let mut items = Vec::with_capacity(channels.len());

	for ch in channels {
		let target_node = ch
			.get("target")
			.and_then(|t| t.get("node"))
			.and_then(Value::as_u64)
			.map(|n| n as usize);
		let target_path = ch
			.get("target")
			.and_then(|t| t.get("path"))
			.and_then(Value::as_str);
		let sampler = ch
			.get("sampler")
			.and_then(Value::as_u64)
			.and_then(|idx| samplers.get(idx as usize));
		let in_times = sampler
			.and_then(|s| s.get("input"))
			.and_then(Value::as_u64)
			.and_then(|idx| accessors.get(idx as usize))
			.and_then(|acc| accessor_floats(acc, decoded_bvs));
		let (Some(sampler), Some(times)) = (sampler, in_times) else {
			can_prune_anim = false;
			if let (Some(node_idx), Some(path)) = (target_node, target_path) {
				nonrest_targets.insert((node_idx, path.to_owned()));
			}
			continue;
		};
		let duration = times.last().copied().unwrap_or(0.0);
		orig_duration = orig_duration.max(duration);
		let output_count = sampler
			.get("output")
			.and_then(Value::as_u64)
			.and_then(|idx| accessors.get(idx as usize))
			.and_then(|acc| acc.get("count").and_then(Value::as_u64))
			.unwrap_or(u64::MAX);
		let is_constant_rest = match (target_node, target_path) {
			(Some(node_idx), Some(path)) if node_idx < nodes.len() => {
				channel_is_constant_rest(
					path,
					&nodes[node_idx],
					meshes,
					sampler,
					accessors,
					decoded_bvs,
				)
			}
			_ => false,
		};
		let target = match (target_node, target_path) {
			(Some(node_idx), Some(path)) => {
				let key = (node_idx, path.to_owned());
				if !is_constant_rest {
					nonrest_targets.insert(key.clone());
				}
				Some(key)
			}
			_ => None,
		};
		items.push(AnalyzedChannel {
			target,
			duration,
			output_count,
			is_constant_rest,
		});
	}

	can_prune_anim.then_some((orig_duration, items))
}

fn apply_pruned_channels(
	anim: &mut Value,
	orig_duration: f32,
	items: &[AnalyzedChannel],
	nonrest_targets: &HashSet<(usize, String)>,
) {
	let mut keep: Vec<bool> = items
		.iter()
		.map(|item| {
			!item.is_constant_rest
				|| item
					.target
					.as_ref()
					.is_some_and(|key| nonrest_targets.contains(key))
		})
		.collect();

	let kept_duration = items
		.iter()
		.zip(&keep)
		.filter(|(_, kept)| **kept)
		.map(|(item, _)| item.duration)
		.fold(0.0_f32, f32::max);

	if (kept_duration < orig_duration || (!keep.iter().any(|&k| k) && !items.is_empty()))
		&& let Some((sentinel_idx, _)) = items
			.iter()
			.enumerate()
			.filter(|(idx, item)| !keep[*idx] && item.duration >= orig_duration)
			.min_by_key(|(idx, item)| (item.output_count, *idx))
	{
		keep[sentinel_idx] = true;
	}

	if keep.iter().all(|&k| k) {
		return;
	}

	let (Some(old_channels), Some(old_samplers)) = (
		anim.get("channels").and_then(Value::as_array),
		anim.get("samplers").and_then(Value::as_array),
	) else {
		return;
	};
	let mut new_channels = Vec::with_capacity(old_channels.len());
	let mut new_samplers = Vec::new();
	let mut sampler_remap: HashMap<usize, usize> = HashMap::new();
	for (ch, &kept) in old_channels.iter().zip(&keep) {
		if !kept {
			continue;
		}
		let Some(old_s) = ch
			.get("sampler")
			.and_then(Value::as_u64)
			.map(|s| s as usize)
		else {
			continue;
		};
		let new_s = *sampler_remap.entry(old_s).or_insert_with(|| {
			let idx = new_samplers.len();
			new_samplers.push(old_samplers[old_s].clone());
			idx
		});
		let mut ch_clone = ch.clone();
		ch_clone["sampler"] = serde_json::json!(new_s);
		new_channels.push(ch_clone);
	}
	anim["channels"] = Value::Array(new_channels);
	anim["samplers"] = Value::Array(new_samplers);
}

/// Prunes animation channels that stay at their target node's rest pose across
/// every clip in the asset, preserving crossfade fidelity (if any clip animates
/// a `(node, path)` away from rest, constant-rest channels on that `(node, path)`
/// in other clips stay so crossfades interpolate smoothly back to rest) as well
/// as exact clip durations and non-empty glTF 2.0 `channels`/`samplers` arrays.
fn prune_constant_rest_channels(json: &mut Value, decoded_bvs: &[Option<Cow<'_, [u8]>>]) {
	let (Some(animations), Some(nodes), Some(meshes), Some(accessors)) = (
		json.get("animations").and_then(Value::as_array),
		json.get("nodes").and_then(Value::as_array),
		json.get("meshes").and_then(Value::as_array),
		json.get("accessors").and_then(Value::as_array),
	) else {
		return;
	};

	let mut nonrest_targets: HashSet<(usize, String)> = HashSet::new();
	let analyzed: Vec<Option<(f32, Vec<AnalyzedChannel>)>> = animations
		.iter()
		.map(|anim| {
			analyze_animation(
				anim,
				nodes,
				meshes,
				accessors,
				decoded_bvs,
				&mut nonrest_targets,
			)
		})
		.collect();

	let Some(animations_mut) = json.get_mut("animations").and_then(Value::as_array_mut) else {
		return;
	};
	for (anim, info) in animations_mut.iter_mut().zip(analyzed) {
		if let Some((orig_duration, items)) = info {
			apply_pruned_channels(anim, orig_duration, &items, &nonrest_targets);
		}
	}
}

#[derive(Hash, PartialEq, Eq)]
struct AccessorKey {
	buffer_view: usize,
	component_type: u64,
	kind: String,
	normalized: bool,
	count: u64,
	has_min: bool,
	min_bits: Vec<u64>,
	has_max: bool,
	max_bits: Vec<u64>,
	bytes: Vec<u8>,
}

fn f64_array_bits(value: Option<&Value>) -> Option<(bool, Vec<u64>)> {
	let Some(val) = value else {
		return Some((false, Vec::new()));
	};
	let arr = val.as_array()?;
	let mut bits = Vec::with_capacity(arr.len());
	for item in arr {
		bits.push(item.as_f64()?.to_bits());
	}
	Some((true, bits))
}

fn accessor_dedup_key(acc: &Value, decoded_bvs: &[Option<Cow<'_, [u8]>>]) -> Option<AccessorKey> {
	if acc.get("sparse").is_some() || acc.get("extensions").is_some() || acc.get("extras").is_some()
	{
		return None;
	}
	let buffer_view = acc.get("bufferView")?.as_u64()? as usize;
	let bv_bytes = decoded_bvs.get(buffer_view)?.as_deref()?;
	let slice = accessor_byte_slice(acc, bv_bytes)?;
	let component_type = acc.get("componentType")?.as_u64()?;
	let kind = acc.get("type")?.as_str()?.to_owned();
	let normalized = acc
		.get("normalized")
		.and_then(Value::as_bool)
		.unwrap_or(false);
	let count = acc.get("count")?.as_u64()?;
	let (has_min, min_bits) = f64_array_bits(acc.get("min"))?;
	let (has_max, max_bits) = f64_array_bits(acc.get("max"))?;
	Some(AccessorKey {
		buffer_view,
		component_type,
		kind,
		normalized,
		count,
		has_min,
		min_bits,
		has_max,
		max_bits,
		bytes: slice.to_vec(),
	})
}

/// Deduplicates live untargeted accessors whose metadata and decoded bytes match
/// identically, remapping all references to the lowest canonical accessor index.
fn dedup_accessors(json: &mut Value, decoded_bvs: &[Option<Cow<'_, [u8]>>]) {
	let live = collect_live_accessors(json);
	let Some(accessors) = json.get("accessors").and_then(Value::as_array) else {
		return;
	};
	let mut sorted_live: Vec<usize> = live.into_iter().collect();
	sorted_live.sort_unstable();

	let mut seen: HashMap<AccessorKey, usize> = HashMap::with_capacity(sorted_live.len());
	let mut remap: HashMap<usize, usize> = HashMap::with_capacity(sorted_live.len());
	let mut merged_any = false;

	for acc_idx in sorted_live {
		let Some(acc) = accessors.get(acc_idx) else {
			continue;
		};
		if let Some(key) = accessor_dedup_key(acc, decoded_bvs) {
			if let Some(&canonical) = seen.get(&key) {
				remap.insert(acc_idx, canonical);
				merged_any = true;
				continue;
			}
			seen.insert(key, acc_idx);
		}
		remap.insert(acc_idx, acc_idx);
	}

	if merged_any {
		let _ = remap_accessor_references(json, &remap);
	}
}

/// Deduplicates identical `(input, output, interpolation)` samplers within each
/// animation and drops any unreferenced samplers.
fn dedup_animation_samplers(json: &mut Value) {
	let Some(animations) = json.get_mut("animations").and_then(Value::as_array_mut) else {
		return;
	};
	for anim in animations {
		let (Some(old_channels), Some(old_samplers)) = (
			anim.get("channels").and_then(Value::as_array),
			anim.get("samplers").and_then(Value::as_array),
		) else {
			continue;
		};
		let mut seen: HashMap<(u64, u64, String), usize> = HashMap::new();
		let mut by_old_index: HashMap<usize, usize> = HashMap::new();
		let mut new_samplers = Vec::with_capacity(old_samplers.len());
		let mut new_channels = Vec::with_capacity(old_channels.len());
		let mut valid = true;

		for ch in old_channels {
			let Some(old_s) = ch
				.get("sampler")
				.and_then(Value::as_u64)
				.map(|s| s as usize)
			else {
				valid = false;
				break;
			};
			let Some(sampler) = old_samplers.get(old_s) else {
				valid = false;
				break;
			};
			let new_s = if sampler.get("extensions").is_none()
				&& sampler.get("extras").is_none()
				&& let (Some(input), Some(output)) = (
					sampler.get("input").and_then(Value::as_u64),
					sampler.get("output").and_then(Value::as_u64),
				) {
				let interp = sampler
					.get("interpolation")
					.and_then(Value::as_str)
					.unwrap_or("LINEAR")
					.to_owned();
				*seen.entry((input, output, interp)).or_insert_with(|| {
					let idx = new_samplers.len();
					new_samplers.push(sampler.clone());
					idx
				})
			} else {
				*by_old_index.entry(old_s).or_insert_with(|| {
					let idx = new_samplers.len();
					new_samplers.push(sampler.clone());
					idx
				})
			};
			let mut ch_clone = ch.clone();
			ch_clone["sampler"] = serde_json::json!(new_s);
			new_channels.push(ch_clone);
		}

		if valid && new_samplers.len() < old_samplers.len() {
			anim["channels"] = Value::Array(new_channels);
			anim["samplers"] = Value::Array(new_samplers);
		}
	}
}

fn find_aligned_subslice(haystack: &[u8], needle: &[u8], align: usize) -> Option<usize> {
	let Some(&first) = needle.first() else {
		return Some(0);
	};
	if needle.len() > haystack.len() {
		return None;
	}
	let step = align.max(1);
	let last = haystack.len() - needle.len();
	let mut offset = 0;
	while offset <= last {
		if haystack[offset] == first && haystack[offset..offset + needle.len()] == *needle {
			return Some(offset);
		}
		offset += step;
	}
	None
}

/// Packs live accessors of a single untargeted `bufferView` into a compact raw
/// byte vector with exact and aligned-subslice sharing. Returns `None` if the
/// repacked result is not strictly smaller than `max_bytes`.
fn repack_view_slices(
	old_accs: &[Value],
	acc_indices: &[usize],
	bv_bytes: &[u8],
	max_bytes: usize,
) -> Option<(Vec<u8>, HashMap<usize, usize>)> {
	let mut slices: Vec<(usize, &[u8], usize)> = Vec::with_capacity(acc_indices.len());
	for &acc_idx in acc_indices {
		let acc = old_accs.get(acc_idx)?;
		let slice = accessor_byte_slice(acc, bv_bytes)?;
		let align = component_size(acc.get("componentType")?.as_u64()?)?;
		slices.push((acc_idx, slice, align));
	}
	// Place longest slices first so shorter slices (e.g. timestamp prefixes) hit
	// inside already-packed bytes.
	slices.sort_unstable_by_key(|&(acc_idx, slice, _)| (Reverse(slice.len()), acc_idx));

	let mut packed: Vec<u8> = Vec::with_capacity(max_bytes.min(65_536));
	let mut exact: HashMap<(&[u8], usize), usize> = HashMap::with_capacity(slices.len());
	let mut offsets: HashMap<usize, usize> = HashMap::with_capacity(slices.len());

	for (acc_idx, slice, align) in slices {
		if let Some(&off) = exact.get(&(slice, align)) {
			offsets.insert(acc_idx, off);
			continue;
		}
		if let Some(off) = find_aligned_subslice(&packed, slice, align) {
			exact.insert((slice, align), off);
			offsets.insert(acc_idx, off);
			continue;
		}
		let padded_len = packed.len().next_multiple_of(align);
		let next_len = padded_len.checked_add(slice.len())?;
		if next_len >= max_bytes {
			return None;
		}
		packed.resize(padded_len, 0);
		let off = packed.len();
		packed.extend_from_slice(slice);
		exact.insert((slice, align), off);
		offsets.insert(acc_idx, off);
	}

	(packed.len() < max_bytes).then_some((packed, offsets))
}

fn collect_live_accessors(json: &Value) -> HashSet<usize> {
	let mut live = HashSet::new();
	for mesh in json["meshes"].as_array().into_iter().flatten() {
		for prim in mesh["primitives"].as_array().into_iter().flatten() {
			for val in prim["attributes"]
				.as_object()
				.into_iter()
				.flat_map(serde_json::Map::values)
			{
				if let Some(idx) = val.as_u64() {
					live.insert(idx as usize);
				}
			}
			if let Some(idx) = prim["indices"].as_u64() {
				live.insert(idx as usize);
			}
			for target in prim["targets"].as_array().into_iter().flatten() {
				for val in target
					.as_object()
					.into_iter()
					.flat_map(serde_json::Map::values)
				{
					if let Some(idx) = val.as_u64() {
						live.insert(idx as usize);
					}
				}
			}
		}
	}
	for anim in json["animations"].as_array().into_iter().flatten() {
		for sampler in anim["samplers"].as_array().into_iter().flatten() {
			if let Some(idx) = sampler["input"].as_u64() {
				live.insert(idx as usize);
			}
			if let Some(idx) = sampler["output"].as_u64() {
				live.insert(idx as usize);
			}
		}
	}
	for skin in json["skins"].as_array().into_iter().flatten() {
		if let Some(idx) = skin["inverseBindMatrices"].as_u64() {
			live.insert(idx as usize);
		}
	}
	live
}

fn remap_accessor_references(json: &mut Value, acc_remap: &HashMap<usize, usize>) -> Option<()> {
	for mesh in json
		.get_mut("meshes")
		.and_then(Value::as_array_mut)
		.into_iter()
		.flatten()
	{
		for prim in mesh
			.get_mut("primitives")
			.and_then(Value::as_array_mut)
			.into_iter()
			.flatten()
		{
			for val in prim["attributes"]
				.as_object_mut()
				.into_iter()
				.flat_map(serde_json::Map::values_mut)
			{
				*val = serde_json::json!(*acc_remap.get(&(val.as_u64()? as usize))?);
			}
			if let Some(old) = prim.get("indices").and_then(Value::as_u64) {
				prim["indices"] = serde_json::json!(*acc_remap.get(&(old as usize))?);
			}
			for target in prim
				.get_mut("targets")
				.and_then(Value::as_array_mut)
				.into_iter()
				.flatten()
			{
				for val in target
					.as_object_mut()
					.into_iter()
					.flat_map(serde_json::Map::values_mut)
				{
					*val = serde_json::json!(*acc_remap.get(&(val.as_u64()? as usize))?);
				}
			}
		}
	}
	for anim in json
		.get_mut("animations")
		.and_then(Value::as_array_mut)
		.into_iter()
		.flatten()
	{
		for sampler in anim
			.get_mut("samplers")
			.and_then(Value::as_array_mut)
			.into_iter()
			.flatten()
		{
			if let Some(old) = sampler.get("input").and_then(Value::as_u64) {
				sampler["input"] = serde_json::json!(*acc_remap.get(&(old as usize))?);
			}
			if let Some(old) = sampler.get("output").and_then(Value::as_u64) {
				sampler["output"] = serde_json::json!(*acc_remap.get(&(old as usize))?);
			}
		}
	}
	for skin in json
		.get_mut("skins")
		.and_then(Value::as_array_mut)
		.into_iter()
		.flatten()
	{
		if let Some(old) = skin.get("inverseBindMatrices").and_then(Value::as_u64) {
			skin["inverseBindMatrices"] = serde_json::json!(*acc_remap.get(&(old as usize))?);
		}
	}
	Some(())
}

fn remap_image_buffer_views(json: &mut Value, bv_remap: &HashMap<usize, usize>) -> Option<()> {
	for image in json
		.get_mut("images")
		.and_then(Value::as_array_mut)
		.into_iter()
		.flatten()
	{
		if let Some(old) = image.get("bufferView").and_then(Value::as_u64) {
			image["bufferView"] = serde_json::json!(*bv_remap.get(&(old as usize))?);
		}
	}
	Some(())
}

fn collect_image_buffer_views(json: &Value) -> HashSet<usize> {
	let mut bvs = HashSet::new();
	for image in json["images"].as_array().into_iter().flatten() {
		if let Some(bv) = image["bufferView"].as_u64() {
			bvs.insert(bv as usize);
		}
	}
	bvs
}

fn collect_sparse_buffer_views(old_accs: &[Value], live_accs: &HashSet<usize>) -> HashSet<usize> {
	let mut bvs = HashSet::new();
	for &acc_idx in live_accs {
		if let Some(sparse) = old_accs.get(acc_idx).and_then(|acc| acc.get("sparse")) {
			for key in ["indices", "values"] {
				if let Some(bv) = sparse[key]["bufferView"].as_u64() {
					bvs.insert(bv as usize);
				}
			}
		}
	}
	bvs
}

fn collect_live_buffer_views(
	json: &Value,
	old_accs: &[Value],
	live_accs: &HashSet<usize>,
) -> Option<HashSet<usize>> {
	let mut live = collect_image_buffer_views(json);
	for &acc_idx in live_accs {
		let acc = old_accs.get(acc_idx)?;
		if let Some(bv) = acc["bufferView"].as_u64() {
			live.insert(bv as usize);
		}
		if let Some(sparse) = acc.get("sparse") {
			for key in ["indices", "values"] {
				if let Some(bv) = sparse[key]["bufferView"].as_u64() {
					live.insert(bv as usize);
				}
			}
		}
	}
	Some(live)
}

fn buffer_view_stored_length(bv: &Value) -> Option<usize> {
	let entry = bv
		.get("extensions")
		.and_then(|e| e.get("EXT_meshopt_compression"))
		.unwrap_or(bv);
	Some(entry.get("byteLength")?.as_u64()? as usize)
}

type RepackedViews = HashMap<usize, (Vec<u8>, HashMap<usize, usize>)>;

fn plan_view_repacks(
	sorted_bvs: &[usize],
	sorted_accs: &[usize],
	old_bvs: &[Value],
	old_accs: &[Value],
	decoded_bvs: &[Option<Cow<'_, [u8]>>],
	excluded_bvs: &HashSet<usize>,
) -> RepackedViews {
	let mut bv_to_accs: HashMap<usize, Vec<usize>> = HashMap::new();
	for &acc_idx in sorted_accs {
		if let Some(bv_idx) = old_accs
			.get(acc_idx)
			.and_then(|acc| acc.get("bufferView"))
			.and_then(Value::as_u64)
		{
			bv_to_accs.entry(bv_idx as usize).or_default().push(acc_idx);
		}
	}

	let mut repacked: RepackedViews = HashMap::new();
	for &old_bv_idx in sorted_bvs {
		if excluded_bvs.contains(&old_bv_idx) {
			continue;
		}
		let Some(bv_bytes) = decoded_bvs.get(old_bv_idx).and_then(Option::as_deref) else {
			continue;
		};
		let Some(acc_indices) = bv_to_accs.get(&old_bv_idx) else {
			continue;
		};
		let Some(orig_len) = old_bvs.get(old_bv_idx).and_then(buffer_view_stored_length) else {
			continue;
		};
		if let Some(packed) = repack_view_slices(old_accs, acc_indices, bv_bytes, orig_len) {
			repacked.insert(old_bv_idx, packed);
		}
	}
	repacked
}

type CompactedViews = (Vec<u8>, Vec<Value>, HashMap<usize, usize>);

fn build_compacted_views(
	sorted_bvs: &[usize],
	old_bvs: &[Value],
	bin_data: &[u8],
	repacked: &mut RepackedViews,
) -> Option<CompactedViews> {
	let mut new_bin = Vec::with_capacity(bin_data.len());
	let mut new_bvs = Vec::with_capacity(sorted_bvs.len());
	let mut acc_new_offset: HashMap<usize, usize> = HashMap::new();

	for &old_bv_idx in sorted_bvs {
		if let Some((packed, offsets)) = repacked.remove(&old_bv_idx) {
			while !new_bin.len().is_multiple_of(4) {
				new_bin.push(0);
			}
			let bv_offset = new_bin.len();
			new_bin.extend_from_slice(&packed);
			new_bvs.push(serde_json::json!({
				"buffer": 0,
				"byteOffset": bv_offset,
				"byteLength": packed.len(),
			}));
			acc_new_offset.extend(offsets);
			continue;
		}

		let mut bv = old_bvs.get(old_bv_idx)?.clone();
		let target = if let Some(ext) = bv
			.get_mut("extensions")
			.and_then(|e| e.get_mut("EXT_meshopt_compression"))
			&& ext.get("buffer").and_then(Value::as_u64).unwrap_or(0) == 0
		{
			Some(ext)
		} else if bv.get("buffer").and_then(Value::as_u64) == Some(0) {
			Some(&mut bv)
		} else {
			None
		};
		if let Some(entry) = target {
			let old_off = entry.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
			let len = entry.get("byteLength")?.as_u64()? as usize;
			let slice = bin_data.get(old_off..old_off.checked_add(len)?)?;
			while !new_bin.len().is_multiple_of(4) {
				new_bin.push(0);
			}
			entry["byteOffset"] = serde_json::json!(new_bin.len());
			new_bin.extend_from_slice(slice);
		}
		new_bvs.push(bv);
	}
	while !new_bin.len().is_multiple_of(4) {
		new_bin.push(0);
	}
	Some((new_bin, new_bvs, acc_new_offset))
}

fn build_compacted_accessors(
	sorted_accs: &[usize],
	old_accs: &[Value],
	bv_remap: &HashMap<usize, usize>,
	acc_new_offset: &HashMap<usize, usize>,
) -> Option<Vec<Value>> {
	let mut new_accs = Vec::with_capacity(sorted_accs.len());
	for &old_acc_idx in sorted_accs {
		let mut acc = old_accs.get(old_acc_idx)?.clone();
		if let Some(bv) = acc.get("bufferView").and_then(Value::as_u64) {
			acc["bufferView"] = serde_json::json!(*bv_remap.get(&(bv as usize))?);
		}
		if let Some(&new_off) = acc_new_offset.get(&old_acc_idx) {
			if new_off == 0 {
				if let Some(obj) = acc.as_object_mut() {
					obj.remove("byteOffset");
				}
			} else {
				acc["byteOffset"] = serde_json::json!(new_off);
			}
		}
		if let Some(sparse) = acc.get_mut("sparse") {
			for key in ["indices", "values"] {
				if let Some(bv) = sparse
					.get(key)
					.and_then(|s| s.get("bufferView"))
					.and_then(Value::as_u64)
				{
					sparse[key]["bufferView"] = serde_json::json!(*bv_remap.get(&(bv as usize))?);
				}
			}
		}
		new_accs.push(acc);
	}
	Some(new_accs)
}

/// Runs animation pruning, untargeted accessor/sampler deduplication, and BIN
/// buffer repacking (preserving `EXT_meshopt_compression` geometry views while
/// deduplicating raw and smaller-as-raw untargeted views).
fn compact_bin(json: &mut Value, rest: &[u8]) -> Option<Vec<u8>> {
	let bin_len = u32::from_le_bytes(rest.get(0..4)?.try_into().ok()?) as usize;
	let bin_kind = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?);
	if bin_kind != 0x004E_4942 || rest.len() < 8 + bin_len {
		return None;
	}
	let bin_data = &rest[8..8 + bin_len];

	let image_bvs = collect_image_buffer_views(json);
	let initial_live_accs = collect_live_accessors(json);
	let initial_sparse_bvs =
		collect_sparse_buffer_views(json.get("accessors")?.as_array()?, &initial_live_accs);
	let decoded_bvs = decode_untargeted_views(
		json.get("bufferViews")?.as_array()?,
		bin_data,
		&image_bvs,
		&initial_sparse_bvs,
	);

	prune_constant_rest_channels(json, &decoded_bvs);
	dedup_accessors(json, &decoded_bvs);
	dedup_animation_samplers(json);

	let live_accs = collect_live_accessors(json);
	let old_accs = json["accessors"].as_array()?;
	let old_bvs = json["bufferViews"].as_array()?;
	let mut excluded_bvs = collect_sparse_buffer_views(old_accs, &live_accs);
	excluded_bvs.extend(&image_bvs);
	let live_bvs = collect_live_buffer_views(json, old_accs, &live_accs)?;

	let mut sorted_bvs: Vec<usize> = live_bvs.into_iter().collect();
	sorted_bvs.sort_unstable();
	let mut sorted_accs: Vec<usize> = live_accs.into_iter().collect();
	sorted_accs.sort_unstable();

	let mut repacked = plan_view_repacks(
		&sorted_bvs,
		&sorted_accs,
		old_bvs,
		old_accs,
		&decoded_bvs,
		&excluded_bvs,
	);

	if sorted_bvs.len() == old_bvs.len()
		&& sorted_accs.len() == old_accs.len()
		&& repacked.is_empty()
	{
		return None;
	}

	let bv_remap: HashMap<usize, usize> = sorted_bvs
		.iter()
		.enumerate()
		.map(|(new, &old)| (old, new))
		.collect();
	let acc_remap: HashMap<usize, usize> = sorted_accs
		.iter()
		.enumerate()
		.map(|(new, &old)| (old, new))
		.collect();

	let (new_bin, new_bvs, acc_new_offset) =
		build_compacted_views(&sorted_bvs, old_bvs, bin_data, &mut repacked)?;
	let new_accs = build_compacted_accessors(&sorted_accs, old_accs, &bv_remap, &acc_new_offset)?;

	remap_accessor_references(json, &acc_remap)?;
	remap_image_buffer_views(json, &bv_remap)?;
	json["bufferViews"] = Value::Array(new_bvs);
	json["accessors"] = Value::Array(new_accs);
	if let Some(buffer0) = json.get_mut("buffers").and_then(|b| b.get_mut(0)) {
		buffer0["byteLength"] = serde_json::json!(new_bin.len());
	}

	Some(new_bin)
}

/// The roughness and metalness of a reaper's or weapon's named surface, as
/// the Flutter game's `ReaperLook` had them: the print reads neither, but a
/// lit view of the model still does. Only material metadata, never the
/// geometry, animation, morphs or the husks' own colours.
fn reaper_surface(name: &str) -> (f64, f64) {
	match name {
		"cloth" | "rope" => (0.95, 0.0),
		"cloth_alt" => (0.92, 0.0),
		"feather" => (0.55, 0.0),
		"bone" => (0.7, 0.0),
		"metal" => (0.5, 1.0),
		"gold" => (0.4, 1.0),
		"spirit" => (0.65, 0.0),
		"void" => (1.0, 0.0),
		"paper" | "wood" => (0.8, 0.0),
		_ => (0.9, 0.0),
	}
}
