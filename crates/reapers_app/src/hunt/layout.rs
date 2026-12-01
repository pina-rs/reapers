//! Where things may stand over a fight, as shares of the view: what the
//! controls and the words leave to the hand and to the husk. The HUD is laid
//! out round these, and the tests hold it to them.

/// A part of the view, from 0 to 1 across and down it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
	pub left: f64,
	pub top: f64,
	pub right: f64,
	pub bottom: f64,
}

impl Region {
	/// Whether a box at `(x, y)`, `width` by `height` points, in a `view` of
	/// that size, covers any of it.
	pub fn meets(&self, (x, y, width, height): (f64, f64, f64, f64), view: (f64, f64)) -> bool {
		x < self.right * view.0
			&& x + width > self.left * view.0
			&& y < self.bottom * view.1
			&& y + height > self.top * view.1
	}

	/// Whether the point `(x, y)`, in a `view` of that size, is in it.
	pub fn holds(&self, (x, y): (f64, f64), view: (f64, f64)) -> bool {
		(self.left * view.0..=self.right * view.0).contains(&x)
			&& (self.top * view.1..=self.bottom * view.1).contains(&y)
	}
}

/// The weapon and the hand that holds it, at rest and through a shot: no
/// control and no word stands in it.
pub const HAND: Region = Region {
	left: 0.44,
	top: 0.54,
	right: 1.0,
	bottom: 0.78,
};

/// Where a husk that is aimed at stands: no word and no control stands in
/// it, only the marks that are part of the husk itself.
pub const HUSK: Region = Region {
	left: 0.16,
	top: 0.28,
	right: 0.84,
	bottom: 0.72,
};

/// How far every frame of the HUD stays from the edges of the view, in
/// points.
pub const EDGE: f64 = 8.0;
