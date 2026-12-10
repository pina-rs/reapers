//! The reaper drawn flat, in its calling's spot light: what a stage shows
//! while its 3D model loads, and where 3D cannot be drawn.

use std::sync::LazyLock;

use leptoskit::prelude::*;
use reapers_rules::ReaperGenome;

use crate::theme::KEY;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::VIGIL;
use crate::theme::light;

/// A hooded figure and a blade, drawn in a 100 by 160 box.
static FIGURE: LazyLock<PathData> = LazyLock::new(|| {
	PathData::parse(
		"M50 18 C38 18 31 30 31 45 C31 54 34 60 29 72 L20 146 C32 153 68 153 80 146 L71 72 C66 60 \
		 69 54 69 45 C69 30 62 18 50 18 Z",
	)
	.expect("the figure's path is valid")
});
static FACE: LazyLock<PathData> = LazyLock::new(|| {
	PathData::parse(
		"M50 36 C44 36 41 42 41 49 C41 56 45 60 50 60 C55 60 59 56 59 49 C59 42 56 36 50 36 Z",
	)
	.expect("the face's path is valid")
});
static STAFF: LazyLock<PathData> =
	LazyLock::new(|| PathData::parse("M84 22 L75 148").expect("the staff's path is valid"));
static BLADE: LazyLock<PathData> = LazyLock::new(|| {
	PathData::parse("M84 22 C68 8 40 10 24 26 C42 20 62 21 82 31 Z")
		.expect("the blade's path is valid")
});

/// The reaper's flat relief-print silhouette in its calling's spot light:
/// hood, robe, and the hollow where a face would be, with no circular glow
/// halo or translucent wash so the stage's own lamp disc prints cleanly behind it.
pub fn silhouette(genome: &ReaperGenome) -> Element {
	let spot = light(genome.reaper_class);
	let line = |colour: Rgb, width: f32| {
		Stroke::new(colour.color(), width)
			.expect("a positive width")
			.round()
	};
	let figure = Vector(ViewBox::new(0.0, 0.0, 100.0, 160.0).expect("a positive size"))
		.path(VectorPath::new(STAFF.clone()).stroke(line(spot, 1.8)))
		.path(
			VectorPath::new(FIGURE.clone())
				.fill(SCRIM.color())
				.stroke(line(KEY, 2.0)),
		)
		.path(VectorPath::new(FACE.clone()).fill(KEY.color()))
		.path(
			VectorPath::new(BLADE.clone())
				.fill(VIGIL.color())
				.stroke(line(spot, 1.8)),
		)
		.class("w-[46%] max-w-[220px] h-[78%]")
		.aria_hidden(true);
	View()
		.class("absolute inset-0 items-center justify-center overflow-hidden")
		.aria_hidden(true)
		.child(figure)
}
