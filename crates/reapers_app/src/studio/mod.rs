//! The reaper studio: an unsaved specimen on the game's own models and the
//! shared progression rules. The Flutter `studio/`.
//!
//! | Flutter | Here |
//! | --- | --- |
//! | `reaper_studio.dart` | this module, [`specimen`], [`growth`], [`soul`] |
//! | `appearance_controls.dart` | [`appearance`] |
//! | `motion_controls.dart` | [`motion`] |
//! | `decision_ledger.dart` | [`book`] |
//!
//! It opens no save, server, wallet or camera, and nothing done in it
//! changes an owned reaper: the specimen is a copy of the genome it was
//! opened on, kept in this module's own state.
//!
//! The stage is `render::stage`'s, under [`STUDIO`]. Each control changes
//! the [`Specimen`]; the next render shows it on the stage, and a change to
//! the clip or the face is sent at once (see [`act`]).

// A section is one builder, read top to bottom as the page reads.
#![allow(clippy::too_many_lines)]

pub mod appearance;
pub mod book;
pub mod controls;
pub mod growth;
pub mod motion;
pub mod soul;
pub mod specimen;

use std::time::Duration;

use leptoskit::prelude::*;
use leptoskit::reactive::traits::UpdateUntracked;
use reapers_rules::Progression;
use reapers_rules::ReaperGenome;

use self::controls::tabs;
use self::controls::text_button;
pub use self::specimen::GALLERY;
pub use self::specimen::Section;
pub use self::specimen::Specimen;
use crate::l10n::Messages as _;
use crate::lookups::class_name;
use crate::lookups::light_name;
use crate::lookups::outfit_name;
use crate::platform;
use crate::render::scene::STUDIO;
use crate::render::stage::Loading;
use crate::render::stage::stage;
use crate::render::stage::stage_view;
use crate::theme;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::roman_numeral;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::fitted_title;
use crate::ui::kit::BackButton;
use crate::ui::kit::Row;
use crate::ui::kit::Slip;
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::lamp;
use crate::ui::kit::stage_floor;
use crate::ui::kit::stamp;
use crate::ui::margin;

/// How long the specimen turns once started: one slow revolution, then it
/// holds still. The player can start it again.
const SPIN: Duration = Duration::from_secs(25);

/// The studio's specimen, kept between renders. `None` until a studio
/// opens, and again once it is left.
pub fn specimen() -> RwSignal<Option<Specimen>> {
	thread_local! {
		static SPECIMEN: RwSignal<Option<Specimen>> = crate::ui::lasting(|| RwSignal::new(None));
	}
	SPECIMEN.with(|specimen| *specimen)
}

/// Changes the specimen, and tells the stage at once of a new clip or face.
pub fn act(change: impl FnOnce(&mut Specimen)) {
	let stage = stage(STUDIO);
	let live = stage.borrow().playback;
	let mut cue = None;
	specimen().update(|specimen| {
		let Some(specimen) = specimen else {
			return;
		};
		let before = specimen.cue;
		specimen.clock = live;
		change(specimen);
		if specimen.cue != before {
			cue = Some((specimen.clock, specimen.face()));
		}
	});
	if let Some((clock, face)) = cue {
		let mut stage = stage.borrow_mut();
		stage.playback = clock;
		stage.replay_clock();
		stage.hold_face(face);
	}
}

/// Opens a fresh specimen made by `make` unless one is open on `genome`.
fn open(genome: ReaperGenome, gallery: bool, make: impl FnOnce() -> Specimen) -> Specimen {
	let signal = specimen();
	if let Some(open) = signal.get_untracked()
		&& open.opened == genome
		&& open.gallery.is_some() == gallery
	{
		return signal.get().unwrap_or(open);
	}
	let fresh = make();
	signal.update_untracked(|open| *open = Some(fresh));
	let stage = stage(STUDIO);
	let mut stage = stage.borrow_mut();
	stage.playback = fresh.clock;
	stage.replay_clock();
	stage.hold_face(None);
	drop(stage);
	signal.get().unwrap_or(fresh)
}

/// Leaves the studio, forgetting the specimen: the next opens afresh.
pub fn leave() {
	specimen().set(None);
	crate::screens::back_or_home();
}

/// The studio, opened on `genome`.
pub fn studio(genome: ReaperGenome) -> Element {
	let specimen = open(genome, false, || Specimen::new(genome));
	page(&specimen)
}

/// The gallery bench: the studio stepping through every calling in every
/// outfit, for reviewing the models. Debug builds open at it with
/// `REAPERS_GALLERY`.
#[cfg(any(debug_assertions, test))]
pub fn gallery(genome: ReaperGenome) -> Element {
	let specimen = open(genome, true, || Specimen::gallery(genome));
	page(&specimen)
}

fn page(specimen: &Specimen) -> Element {
	let words = crate::app::messages();
	let spot = theme::light(specimen.genome.reaper_class);
	controls::set_light(spot);
	if specimen.book {
		return book::book_view(|| act(|s| s.book = false));
	}
	let genome = specimen.genome;
	let seed = seed_for(&genome.name());
	let layout = StudioLayout::new(platform::viewport());
	let (stage_element, failed) = portrait(specimen, spot, seed, &layout);

	let name_width = (crate::ui::kit::measure() - 88.0).max(160.0);
	let mut identity_left = View()
		.class("flex-1 min-w-0 gap-2")
		.child(
			View()
				.class("flex-row items-center gap-2")
				.child(class_mark(spot, seed))
				.child(margin(&words.roster_light(
					class_name(words, genome.reaper_class),
					light_name(words, genome.reaper_class),
				))),
		)
		.child(fitted_title(genome.name(), name_width, Step::S6, PAPER).test_id("studio-name"));
	identity_left = identity_left.child(aside(words.studio_drag()));

	let identity = View()
		.class("w-full flex-row items-start justify-between gap-3")
		.child(identity_left)
		.child(View().class("shrink-0 pt-1").child(stamp(
			&roman_numeral(specimen.level()),
			spot,
			seed.wrapping_add(11),
		)));

	let mut content = View().class(format!(
		"w-full max-w-[{}px] self-center px-[{}px] pt-3 pb-12 pb-safe gap-3",
		space::COLUMN_OUTER,
		space::MARGIN
	));
	if let Some(index) = specimen.gallery {
		content = content.child(gallery_bar(index));
	}
	content = content.child(identity);
	if failed {
		content = content.child(
			Slip::new(words.studio_model_failed())
				.torn()
				.full_width()
				.view(),
		);
	}
	content = content
		.child(aside(words.studio_intro()))
		.child(motion::motion_controls(specimen))
		.child(tabs(
			words.studio_title(),
			vec![
				(
					words.studio_traits(),
					"studio-tab-appearance",
					specimen.section == Section::Appearance,
					Box::new(|| act(|s| s.section = Section::Appearance)),
				),
				(
					words.studio_growth(),
					"studio-tab-growth",
					specimen.section == Section::Growth,
					Box::new(|| act(|s| s.section = Section::Growth)),
				),
				(
					words.soul_tab(),
					"studio-tab-soul",
					specimen.section == Section::Soul,
					Box::new(|| act(|s| s.section = Section::Soul)),
				),
			],
		))
		.child(match specimen.section {
			Section::Appearance => appearance::appearance(specimen),
			Section::Growth => growth::growth(specimen),
			Section::Soul => soul::soul(specimen),
		})
		.child(
			View().class("w-full pt-4").child(
				Row::new(words.ledger_open())
					.test_id("studio-book-open")
					.on_press(|| {
						book::book().set(book::Book::default());
						act(|s| s.book = true);
					}),
			),
		);

	// Turn the same two children sideways when both full measures fit.
	// Reparenting the stage on resize would detach its WebGL2 canvas.
	let (direction, easel, controls) = if layout.spread {
		(
			format!("flex-row max-w-[{}px]", 2 * space::COLUMN_OUTER),
			"flex-1 min-w-0 justify-center",
			"flex-1 min-w-0 pt-safe",
		)
	} else {
		(
			String::new(),
			"w-full shrink-0",
			"flex-1 min-h-[44px] w-full",
		)
	};
	View()
		.class(format!("flex-1 h-full w-full {}", class::VIGIL_BG))
		.test_id("studio-view")
		.child(
			View()
				.class(format!("flex-1 min-h-[0px] w-full self-center {direction}"))
				.child(
					View()
						.class(easel)
						.child(top_bar(specimen, spot))
						.child(stage_element),
				)
				.child(ScrollView().class(controls).child(content)),
		)
}

/// Top controls kept on one clean 44 pt header row above the 3D stage.
fn top_bar(specimen: &Specimen, spot: theme::Rgb) -> Element {
	let words = crate::app::messages();
	let left = if specimen.gallery.is_none() {
		BackButton::new().on_press(leave)
	} else {
		View()
			.class("flex-row items-center gap-2 min-h-[44px]")
			.child(class_mark(spot, 41))
			.child(margin(words.studio_gallery()))
	};
	let actions = View()
		.class("flex-row flex-wrap items-center justify-end gap-x-3 gap-y-1 min-w-0")
		.child(text_button(
			if specimen.spinning {
				words.studio_pause()
			} else {
				words.studio_rotate()
			},
			"studio-rotate",
			rotate,
		))
		.child(text_button(
			if specimen.focus_face {
				words.studio_full_figure()
			} else {
				words.studio_face_closeup()
			},
			"studio-face",
			|| act(Specimen::toggle_face),
		));
	View()
		.class(format!(
			"w-full max-w-[{}px] self-center flex-row items-center justify-between gap-2 px-[{}px] pt-safe-offset-2 pb-1 shrink-0",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.child(left)
		.child(actions)
}

/// Scale the stage and its lamp together. On a short phone leave room for
/// the controls even when the header wraps to a second line.
struct StudioLayout {
	spread: bool,
	stage_height: u32,
	lamp_radius: f32,
}

impl StudioLayout {
	fn new((width, height): (f64, f64)) -> Self {
		let spread = width >= f64::from(2 * space::COLUMN_OUTER);
		let (stage, radius_limit) = if spread {
			(height * 0.68, space::LAMP_RADIUS)
		} else {
			((height * 0.30).min(280.0), 84.0)
		};
		let stage_height = (stage as u32).clamp(96, space::COLUMN) / space::S1 * space::S1;
		Self {
			spread,
			stage_height,
			lamp_radius: (stage_height as f32 / 3.0).round().min(radius_limit),
		}
	}
}

/// The specimen on its Second Ink stage: spot lamp behind, 3D model, and
/// hatched key floor beneath — with no text laid over the reaper.
fn portrait(
	specimen: &Specimen,
	spot: theme::Rgb,
	seed: u32,
	layout: &StudioLayout,
) -> (Element, bool) {
	let (stage, view) = stage_view(STUDIO, specimen.show());
	let failed = stage.borrow().loading() == Loading::Failed;
	let lamp_progress = Progression::level_progress(specimen.xp);
	let stage_box = View()
		.class(format!(
			"relative w-full h-[{}px] shrink-0 overflow-hidden items-center justify-center",
			layout.stage_height
		))
		.child(
			View()
				.class("absolute inset-0 items-center justify-center")
				.enabled(false)
				.aria_hidden(true)
				.child(lamp(
					layout.lamp_radius,
					lamp_progress,
					spot,
					seed.wrapping_add(3),
				)),
		)
		.child(view)
		.child(stage_floor(seed.wrapping_add(7)));
	(stage_box, failed)
}

/// Starts or stops the rotation; a started one stops by itself after
/// [`SPIN`].
fn rotate() {
	act(Specimen::toggle_spin);
	let Some(now) = specimen().get_untracked() else {
		return;
	};
	if now.spinning {
		let spin = now.spin;
		platform::spawn(async move {
			if platform::sleep(SPIN).await {
				specimen().update(|specimen| {
					if let Some(specimen) = specimen
						&& specimen.spin == spin
					{
						specimen.spinning = false;
					}
				});
			}
		});
	}
}

/// The gallery bench's strip: where it stands, and the way along.
fn gallery_bar(index: usize) -> Element {
	let words = crate::app::messages();
	let (calling, outfit) = GALLERY[index];
	View()
		.class("w-full gap-2")
		.test_id("studio-gallery")
		.child(
			View()
				.class("flex-row items-center justify-between gap-3")
				.child(text_button(
					words.studio_gallery_previous(),
					"gallery-previous",
					|| {
						act(|s| s.step_gallery(-1));
					},
				))
				.child(
					body(
						words.studio_gallery_position(
							class_name(words, calling),
							outfit_name(words, outfit),
							index as i64 + 1,
							GALLERY.len() as i64,
						),
						Step::S3.size(),
						PAPER,
					)
					.class("flex-1 text-center")
					.test_id("gallery-position"),
				)
				.child(text_button(
					words.studio_gallery_next(),
					"gallery-next",
					|| {
						act(|s| s.step_gallery(1));
					},
				)),
		)
		.child(divider(seed_for("studio-gallery")))
}

/// A number as Dart's `toString` writes it: `1.0`, `0.85`, `2.2`, as the
/// Flutter studio's strings showed them.
pub fn dart_double(value: f64) -> String {
	if value.fract() == 0.0 {
		format!("{value:.1}")
	} else {
		value.to_string()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn stage_leaves_the_controls_a_full_measure_and_room_to_scroll() {
		let threshold = f64::from(2 * space::COLUMN_OUTER);
		assert!(!StudioLayout::new((threshold - 1.0, 800.0)).spread);
		let desktop = StudioLayout::new((threshold, 800.0));
		assert!(desktop.spread);
		assert_eq!(desktop.stage_height, space::COLUMN);

		for (width, height) in [(568.0, 320.0), (320.0, 568.0), (390.0, 844.0)] {
			let layout = StudioLayout::new((width, height));
			assert!(!layout.spread);
			assert!(f64::from(layout.stage_height) <= height * 0.30);
			assert!(layout.lamp_radius * 2.0 + 16.0 <= layout.stage_height as f32);
		}
	}
}
