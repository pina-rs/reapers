//! The game's three faces are cut down to the characters it sets (see
//! `assets/fonts/CREDITS.md`). This holds the cut to the strings: every
//! character a player can read in `locales/en.arb` must be drawn by every
//! face, so a new string with a new character fails here rather than falling
//! back to the platform's face on a phone.

use std::collections::BTreeSet;

const FACES: [&str; 3] = [
	"Skribble-Black-Latin.ttf",
	"SkribbleMonoGentle-Bold-Latin.ttf",
	"SkribbleNotoSketch-Latin.ttf",
];

fn be16(bytes: &[u8], at: usize) -> u16 {
	u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn be32(bytes: &[u8], at: usize) -> u32 {
	u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The code points a TrueType face maps to a glyph, read from its Unicode
/// `cmap` subtable (format 4 or 12).
fn mapped(face: &[u8]) -> BTreeSet<u32> {
	let tables = usize::from(be16(face, 4));
	let cmap = (0..tables)
		.map(|index| 12 + 16 * index)
		.find(|&record| &face[record..record + 4] == b"cmap")
		.map(|record| be32(face, record + 8) as usize)
		.expect("a cmap table");
	let subtables = usize::from(be16(face, cmap + 2));
	let mut best = None;
	for index in 0..subtables {
		let record = cmap + 4 + 8 * index;
		let at = cmap + be32(face, record + 4) as usize;
		match (be16(face, record), be16(face, record + 2), be16(face, at)) {
			(3, 10, 12) | (0, 4 | 6, 12) => best = Some(at),
			(3, 1, 4) | (0, 3, 4) if best.is_none() => best = Some(at),
			_ => {}
		}
	}
	let at = best.expect("a Unicode cmap subtable");
	let mut points = BTreeSet::new();
	if be16(face, at) == 12 {
		let groups = be32(face, at + 12) as usize;
		for group in 0..groups {
			let start = be32(face, at + 16 + 12 * group);
			let end = be32(face, at + 20 + 12 * group);
			points.extend(start..=end);
		}
	} else {
		let segments = usize::from(be16(face, at + 6)) / 2;
		let ends = at + 14;
		let starts = ends + 2 * segments + 2;
		for segment in 0..segments {
			let start = be16(face, starts + 2 * segment);
			let end = be16(face, ends + 2 * segment);
			if start != 0xFFFF {
				points.extend(u32::from(start)..=u32::from(end));
			}
		}
	}
	points
}

#[test]
fn every_face_draws_every_character_the_strings_use() {
	let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/");
	let strings = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/locales/en.arb"))
		.expect("en.arb");
	let messages: serde_json::Map<String, serde_json::Value> =
		serde_json::from_str(&strings).expect("en.arb is JSON");
	let used: BTreeSet<char> = messages
		.iter()
		.filter(|(key, _)| !key.starts_with('@'))
		.filter_map(|(_, value)| value.as_str())
		.flat_map(str::chars)
		.filter(|character| !character.is_control())
		.collect();
	for face in FACES {
		let bytes = std::fs::read(format!("{root}{face}")).expect("the face");
		let drawn = mapped(&bytes);
		let missing: String = used
			.iter()
			.filter(|character| !drawn.contains(&u32::from(**character)))
			.collect();
		assert!(
			missing.is_empty(),
			"{face} does not draw {missing:?}; widen the cut in assets/fonts/CREDITS.md"
		);
	}
}
