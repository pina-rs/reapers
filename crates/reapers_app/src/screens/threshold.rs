//! The first thing an unbound player sees: the mark, the long drawn blade,
//! the name, the premise, and the two ways in — printed on the dark vigil
//! page before any reaper's spot light is bound (§9).

use leptoskit::prelude::*;

use super::home::spread;
use super::home::wide;
use super::open;
use crate::brand::reapers_mark;
use crate::l10n::Messages as _;
use crate::platform;
use crate::routes::Route;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Step;
use crate::theme::UNBOUND;
use crate::theme::class;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::body;
use crate::ui::fitted_title;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::kit::Primary;
use crate::ui::kit::measure;
use crate::ui::kit::steady;

/// Evaluates a quadratic Bézier curve at `t` in `[0.0, 1.0]`.
fn quad(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), t: f32) -> (f32, f32) {
	let u = 1.0 - t;
	(
		u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
		u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
	)
}

/// Samples a smooth 24-segment quadratic Bézier polyline so the threshold
/// blade never shows polygonal kinks or non-uniform aspect stretching.
fn arc(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> Vec<(f32, f32)> {
	const STEPS: usize = 24;
	(0..=STEPS)
		.map(|step| quad(p0, p1, p2, step as f32 / STEPS as f32))
		.collect()
}

/// One long hand-drawn blade swept across the upper page: the same arc the
/// player will later sweep with their phone, inked in paper and raised inside
/// a viewport-proportioned band so stroke weight holds true at 1:1.
fn blade() -> Element {
	let (vw, vh) = platform::viewport();
	let span = space::COLUMN_OUTER as f32;
	let w = (vw as f32 - if wide() { span } else { 0.0 })
		.min(span)
		.round();
	let h = (vh as f32 * 0.4).clamp(112.0, 380.0).round();
	let tip = (-14.0, h * 0.90);
	let spine = arc((w + 16.0, h * 0.12), (w * 0.44, h * 0.08), tip);
	let edge = arc((w + 16.0, h * 0.28), (w * 0.46, h * 0.24), tip);
	let seed = seed_for("threshold-blade");
	let bevel: Vec<_> = spine.iter().chain(edge.iter().rev()).copied().collect();
	let plate = Plate::new(w, h)
		.stroke(
			&Recipe::once(Mark::hatch(&bevel, 6.0, 60), seed.wrapping_add(2)),
			RAISED,
			stroke::DIVIDER,
		)
		.stroke(
			&Recipe::once(Mark::path(&spine, false), seed),
			RAISED,
			stroke::DIVIDER,
		)
		.stroke(
			&Recipe::twice(Mark::path(&edge, false), seed.wrapping_add(1)),
			PAPER,
			stroke::CARD,
		);
	let motion = if steady() {
		String::new()
	} else {
		"starting:opacity-0 transition-opacity duration-[320ms]".to_owned()
	};
	View()
		.class(format!(
			"relative self-center shrink-0 w-[{w}px] h-[{}px] overflow-hidden items-end justify-end pr-10 pb-2 {motion}",
			h as u32
		))
		.enabled(false)
		.aria_hidden(true)
		.child(plate.over())
		.child(reapers_mark(if vh < 640.0 { 64 } else { 104 }, false))
}

/// The secondary way in: "Walk as a shade" paired with "A practice hunt" inside
/// one full-row accessible `kit::Quiet` press target.
fn walk_as_shade() -> Element {
	let words = crate::app::messages();
	crate::ui::kit::Quiet::new(words.threshold_shade())
		.detail(words.threshold_shade_detail())
		.test_id("threshold-shade")
		.on_press(|| open(Route::Practice))
}

/// The threshold.
pub fn page() -> Element {
	if let Some(game) = leptoskit::reactive::owner::use_context::<crate::state::Game>() {
		game.play(crate::sound::Score::Sanctum);
	}
	let words = crate::app::messages();
	let content_motion = if steady() {
		String::new()
	} else {
		"starting:translate-y-[8px] transition-transform duration-[333ms] ease-out".to_owned()
	};
	View()
		.class(format!(
			"relative flex-1 min-h-screen w-full {}",
			class::VIGIL_BG
		))
		.test_id("threshold")
		.child(
			ScrollView().class("relative flex-1 w-full").child(
				View()
					.class(format!(
						"min-h-screen w-full justify-center pt-safe-offset-4 pb-safe-offset-4 {content_motion}"
					))
					.child(spread(
						blade(),
						View()
							.class(format!(
								"w-full max-w-[{}px] self-center shrink-0 px-[{}px] gap-6 pt-4",
								space::COLUMN_OUTER,
								space::MARGIN
							))
							.child(
								View()
									.class("w-full gap-3")
									.child(
										fitted_title(words.app_title(), measure(), Step::S7, PAPER)
											.test_id("threshold-title"),
									)
									.child(body(words.threshold_tagline(), Step::S4.size(), PAPER)),
							)
							.child(
								View()
									.class("w-full gap-2 pt-2")
									.child(
										Primary::new(words.threshold_oath(), UNBOUND)
											.detail(words.threshold_oath_detail())
											.test_id("threshold-oath")
											.on_press(|| open(Route::Oath)),
									)
									.child(walk_as_shade()),
							),
					)),
			),
		)
}
