//! The page's drawings: a sigil, a crosshair, the ring under a husk, a soul
//! orb and the six callings' weapons, each drawn as a [`Vector`] in fine
//! strokes, as the game's ledger is ruled. Every drawing is decoration: the
//! text beside it says what it shows.

use leptoskit::native::vector::Point;
use leptoskit::prelude::*;

use super::ui::BONE;

/// The lights of a sigil, in the order they are traced, in a 100 by 75 box:
/// one to a column, each at one of three heights and never at the height of
/// the one beside it, as the game lays them out.
pub const SIGIL: [(f32, f32); 5] = [
	(10.0, 30.0),
	(29.0, 12.0),
	(50.0, 22.0),
	(71.0, 8.0),
	(90.0, 26.0),
];

const fn hex_nibble(byte: u8) -> u8 {
	match byte {
		b'0'..=b'9' => byte - b'0',
		b'a'..=b'f' => byte - b'a' + 10,
		b'A'..=b'F' => byte - b'A' + 10,
		_ => 0,
	}
}

const fn hex_byte(high: u8, low: u8) -> u8 {
	(hex_nibble(high) << 4) | hex_nibble(low)
}

/// `#rrggbb` at `alpha`.
pub const fn colour(hex: &str, alpha: u8) -> Color {
	let bytes = match hex.as_bytes() {
		[b'#', rest @ ..] | rest => rest,
	};
	let &[r1, r2, g1, g2, b1, b2] = bytes else {
		return Color::rgba(0, 0, 0, alpha);
	};
	Color::rgba(hex_byte(r1, r2), hex_byte(g1, g2), hex_byte(b1, b2), alpha)
}

fn path(data: &str) -> PathData {
	PathData::parse(data).expect("the drawing's path is valid")
}

/// A circle, as path data.
fn circle(cx: f32, cy: f32, r: f32) -> PathData {
	PathData::circle(cx, cy, r).expect("the drawing's circle is valid")
}

/// An ellipse lying on the floor, as path data.
fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> PathData {
	PathData::ellipse(cx, cy, rx, ry).expect("the drawing's ellipse is valid")
}

/// A polyline joining `points` in order, as path data.
fn polyline(points: &[(f32, f32)]) -> PathData {
	PathData::polyline(points.iter().map(|&(x, y)| Point::new(x, y)))
		.expect("the drawing's polyline is valid")
}

fn line(hex: &str, alpha: u8, width: f32) -> Stroke {
	Stroke::new(colour(hex, alpha), width)
		.expect("a positive width")
		.round()
}

fn drawing(width: f32, height: f32) -> Element {
	Vector(ViewBox::new(0.0, 0.0, width, height).expect("a positive size")).aria_hidden(true)
}

/// The thread a traced sigil leaves, through `points` in a 100 by 75 box.
pub fn thread(points: &[(f32, f32)], hex: &str) -> Element {
	drawing(100.0, 75.0).path(VectorPath::new(polyline(points)).stroke(line(hex, 0xb0, 1.2)))
}

/// A sigil part traced: the first `caught` of [`SIGIL`]'s lights caught
/// and threaded, the next one ringed, and the rest faint, with the way to
/// them dashed. It is drawn in the top 100 by 40 of the sigil's box, the band
/// its lights hang in.
pub fn sigil(caught: usize, hex: &str) -> Element {
	let done = &SIGIL[..caught.min(SIGIL.len())];
	let ahead = &SIGIL[caught.saturating_sub(1).min(SIGIL.len())..];
	let faint = Stroke::new(colour(hex, 0x55), 1.0)
		.expect("a positive width")
		.dashes(&[2.0, 4.0], 0.0)
		.expect("positive dashes");
	let mut art = drawing(100.0, 40.0).path(VectorPath::new(polyline(ahead)).stroke(faint));
	if caught > 1 {
		art = art.path(VectorPath::new(polyline(done)).stroke(line(hex, 0xc0, 1.4)));
	}
	for (index, &(x, y)) in SIGIL.iter().enumerate() {
		let alpha = if index < caught { 0xff } else { 0x55 };
		art = art
			.path(VectorPath::new(circle(x, y, 4.5)).fill(colour(hex, alpha / 5)))
			.path(VectorPath::new(circle(x, y, 1.8)).fill(colour(hex, alpha)));
		if index == caught {
			art = art.path(VectorPath::new(circle(x, y, 7.5)).stroke(line(BONE, 0xdd, 1.3)));
		}
	}
	art
}

/// The crosshair at the middle of the screen: a ring, four ticks and a dot.
pub fn crosshair(hex: &str) -> Element {
	let stroke = line(hex, 0xee, 1.4);
	drawing(100.0, 100.0)
		.path(VectorPath::new(circle(50.0, 50.0, 30.0)).stroke(stroke.clone()))
		.path(
			VectorPath::new(path(
				"M50 8 L50 26 M50 74 L50 92 M8 50 L26 50 M74 50 L92 50",
			))
			.stroke(stroke),
		)
		.path(VectorPath::new(circle(50.0, 50.0, 1.4)).fill(colour(hex, 0xff)))
}

/// The ring on the floor under a husk, in the colour of what it is doing.
pub fn floor_ring(hex: &str) -> Element {
	let outer = ellipse(60.0, 22.0, 54.0, 17.0);
	drawing(120.0, 44.0)
		.path(VectorPath::new(outer.clone()).fill(colour(hex, 0x14)))
		.path(VectorPath::new(outer).stroke(line(hex, 0xff, 2.0)))
		.path(VectorPath::new(ellipse(60.0, 22.0, 40.0, 12.0)).stroke(line(hex, 0x66, 1.0)))
}

/// A soul orb, and the three rings its pulses leave.
pub fn orb(hex: &str) -> Element {
	let mut art = drawing(100.0, 100.0);
	for (radius, alpha) in [(46.0, 0x22), (38.0, 0x44), (30.0, 0x77)] {
		art = art.path(VectorPath::new(circle(50.0, 50.0, radius)).stroke(line(hex, alpha, 1.0)));
	}
	art.path(VectorPath::new(circle(50.0, 50.0, 18.0)).fill(colour(hex, 0x30)))
		.path(VectorPath::new(circle(50.0, 50.0, 12.0)).fill(colour(hex, 0xff)))
		.path(VectorPath::new(circle(46.0, 46.0, 4.0)).fill(colour("#fff6e0", 0xcc)))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hex_colour_parses_rgb_channels() {
		assert_eq!(colour("#ffc65a", 0x80), Color::rgba(0xff, 0xc6, 0x5a, 0x80));
		assert_eq!(colour("07080b", 0xff), Color::rgba(0x07, 0x08, 0x0b, 0xff));
		assert_eq!(colour("bad", 0x40), Color::rgba(0, 0, 0, 0x40));
	}
}
