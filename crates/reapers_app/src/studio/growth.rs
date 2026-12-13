//! Growth: levels one to thirty by the shared progression, an illustrative
//! absorption, and the weapon and outfit gates. The Flutter studio's second
//! tab.

use leptoskit::prelude::*;
use reapers_rules::Outfit;
use reapers_rules::Progression;
use reapers_rules::SoulRules;
use reapers_rules::Temper;

use super::act;
use super::controls::light;
use super::controls::slider_row;
use super::specimen::Section;
use super::specimen::Specimen;
use crate::l10n::Messages as _;
use crate::lookups::gift_name;
use crate::lookups::outfit_name;
use crate::lookups::temper_name;
use crate::platform;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::seed_for;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::kit::Primary;
use crate::ui::kit::Row;
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::Slip;
use crate::ui::kit::StatRow;
use crate::ui::kit::Surface;
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::kit::meter_with;
use crate::ui::label;
use crate::ui::margin;

/// The level slider, shared by growth and soul.
pub fn level_slider(specimen: &Specimen, id: &str) -> Element {
	let words = crate::app::messages();
	let level = specimen.level();
	slider_row(
		words.studio_level(),
		Some(format!("{level} / {}", Progression::LEVEL_CAP)),
		level as f64,
		(1.0, Progression::LEVEL_CAP as f64, 1.0),
		id,
		words.studio_level_value(level),
		|next| act(move |s| s.set_level(next.round() as i64)),
	)
}

/// The growth section.
pub fn growth(specimen: &Specimen) -> Element {
	let words = crate::app::messages();
	let spot = light();
	let level = specimen.level();
	let (damage, _) = specimen.strikes();
	let soul = specimen.soul();
	let progress = Progression::level_progress(specimen.xp);
	let xp_label = if level == Progression::LEVEL_CAP {
		words.studio_capped()
	} else {
		words.studio_xp()
	};
	let xp_percent = format!("{}%", (progress * 100.0).round() as i64);
	let meter_width = (measure() - 56.0).clamp(160.0, 260.0);

	let mut column = View()
		.class("w-full pt-2 pb-6 gap-3")
		.child(level_slider(specimen, "studio-level"))
		.child(
			View()
				.class("w-full gap-2")
				.child(margin(xp_label))
				.child(meter_with(
					xp_label,
					progress,
					&xp_percent,
					None,
					meter_width,
					Surface::Vigil,
					seed_for("studio-xp"),
				)),
		)
		.child(
			StatRow::new(
				words.studio_strength(),
				words.studio_stronger(specimen.strength_percent()),
			)
			.view(),
		)
		.child(StatRow::new(words.studio_damage(), format!("{damage:.1}")).view())
		.child(aside(words.studio_growth_line()))
		.child(
			Row::new(gift_name(words, soul.gift))
				.status(words.soul_rank(specimen.soul_rank(), SoulRules::MAX_RANK))
				.test_id("studio-growth-soul")
				.on_press(|| act(|s| s.section = Section::Soul)),
		)
		.child(
			View().class("w-full pt-2").child(
				Primary::new(words.studio_absorb(), spot)
					.detail(words.studio_captures(specimen.captures))
					.test_id("studio-absorb")
					.on_press(|| {
						act(|s| {
							s.absorb(None);
						});
					}),
			),
		);
	if let Some(earned) = specimen.reward {
		column = column.child(
			View()
				.class("w-full pt-1")
				.aria_live(leptoskit::native::Live::Polite)
				.child(
					Slip::new(words.studio_reward(earned))
						.full_width()
						.test_id("studio-reward")
						.view(),
				),
		);
	}
	column = column.child(aside(words.studio_example())).child(
		View()
			.class("w-full pt-3")
			.child(SectionHeading::new(words.studio_weapon()).view()),
	);
	for temper in Temper::ALL {
		column = column.child(upgrade(
			temper_name(words, temper),
			temper.level_required(),
			temper.price(),
			level,
			specimen.temper == temper,
			&format!("studio-temper-{}", temper.name()),
			move || act(move |s| s.choose_temper(temper)),
		));
	}
	column = column.child(
		View()
			.class("w-full pt-3")
			.child(SectionHeading::new(words.studio_outfit()).view()),
	);
	for outfit in Outfit::ALL {
		column = column.child(upgrade(
			outfit_name(words, outfit),
			outfit.level_required(),
			outfit.price(),
			level,
			specimen.outfit == outfit,
			&format!("studio-outfit-{}", outfit.name()),
			move || act(move |s| s.choose_outfit(outfit)),
		));
	}
	column
		.child(aside(words.studio_cosmetic()))
		.child(
			View().class("w-full pt-2").child(
				Secondary::new(words.studio_potential())
					.test_id("studio-potential")
					.on_press(|| act(Specimen::see_potential)),
			),
		)
		.child(aside(words.studio_multiple()))
}

/// One weapon temper or outfit: marked with the spot class mark when worn
/// (keeping all text in neutral Paper/Ash so Cobalt holds WCAG AA), open
/// once the level reaches it, and showing its gate and price.
fn upgrade(
	name: &str,
	required: i64,
	price: i64,
	level: i64,
	selected: bool,
	id: &str,
	on_press: impl Fn() + Send + Sync + 'static,
) -> Element {
	let words = crate::app::messages();
	let spot = light();
	let open = level >= required;
	let seed = seed_for(id);
	let mark = if selected {
		class_mark(spot, seed)
	} else if open {
		class_mark(ASH, seed)
	} else {
		label("×", Step::S2.size(), ASH).aria_hidden(true)
	};
	let title_ink = if open { PAPER } else { ASH };
	let ground = if selected {
		format!("bg-[{}]", SCRIM.hex())
	} else if open {
		format!("active:bg-[{}]", SCRIM.hex())
	} else {
		String::new()
	};
	let row = Pressable(name.to_owned())
		.class(format!(
			"relative w-full min-h-[56px] flex-row items-center gap-3 px-1 py-3 {ground}"
		))
		.test_id(id.to_owned())
		.aria_pressed(selected)
		.child(View().class("w-6 items-center shrink-0").child(mark))
		.child(
			View()
				.class("flex-1 min-w-0 gap-1")
				.child(body(name, Step::S4.size(), title_ink))
				.child(label(
					&words.studio_unlock(required, price),
					Step::S2.size(),
					ASH,
				)),
		)
		.child(
			View()
				.class("absolute left-0 right-0 bottom-[-2px]")
				.child(divider(seed)),
		);
	if open {
		row.on_press(move || {
			platform::tap();
			on_press();
		})
	} else {
		row.enabled(false)
	}
}
