//! A reaper's birth contract and its earned growth, in the codex and the
//! studio — printed in Second Ink with Display s5+ spot titles and neutral
//! high-contrast body and stat rows (§15.1).

use leptoskit::native::Role;
use leptoskit::prelude::*;
use reapers_rules::ReaperGenome;
use reapers_rules::ReaperSoul;
use reapers_rules::SoulMemory;
use reapers_rules::SoulPath;
use reapers_rules::SoulRules;

use crate::l10n::use_l10n;
use crate::lookups::gift_effect;
use crate::lookups::gift_lore;
use crate::lookups::gift_name;
use crate::lookups::soul_path_help;
use crate::lookups::soul_path_name;
use crate::lookups::temperament_help;
use crate::lookups::temperament_name;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::light;
use crate::theme::seed_for;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::heading;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::status_dot;
use crate::ui::label;
use crate::ui::prose;

/// The soul of the reaper born of `genome`, at `level`, remembering
/// `memory`.
pub fn soul_ledger(genome: &ReaperGenome, level: i64, memory: &SoulMemory) -> Element {
	let words = use_l10n();
	let soul = ReaperSoul::from_genome(genome);
	let gift = soul.gift;
	let rank = SoulRules::rank(level, memory, gift);
	let max = SoulRules::MAX_RANK;
	let spot = light(genome.reaper_class);
	let next = rank as usize + 1;
	let rank_text = words.soul_rank(rank, max);
	let mut rank_dots = View()
		.class("flex-row items-center gap-1 shrink-0")
		.aria_hidden(true);
	for step in 1..=max {
		let pip_seed = seed_for("soul-rank").wrapping_add(step as u32 * 23);
		rank_dots = rank_dots.child(status_dot(step <= rank, spot, pip_seed));
	}
	let rank_meter = View()
		.class("w-full flex-row flex-wrap items-center justify-between gap-x-3 gap-y-1 py-1")
		.role(Role::Meter)
		.accessibility_label(rank_text.clone())
		.aria_value_now(rank as f64)
		.aria_value_min(0.0)
		.aria_value_max(max as f64)
		.aria_value_text(rank_text.clone())
		.child(label(&rank_text, Step::S2.size(), PAPER).aria_hidden(true))
		.child(rank_dots);

	let width = crate::ui::kit::measure();
	let temperament_title = words.soul_temperament(temperament_name(&*words, soul.temperament));
	let mut column = View()
		.class("w-full gap-3 pt-2")
		.child(crate::ui::fitted_display(
			gift_name(&*words, gift),
			width,
			Step::S6,
			spot,
		))
		.child(prose(gift_effect(&*words, gift, rank + 1)))
		.child(rank_meter)
		.child(aside(if rank == max {
			words.soul_complete().to_owned()
		} else {
			words.soul_next(
				SoulRules::RANK_LEVELS[next],
				SoulRules::RANK_MARKS[next],
				soul_path_name(&*words, gift.path()),
				memory.marks(gift.path()),
			)
		}))
		.child(
			View()
				.class("w-full pt-2")
				.child(divider(seed_for("soul-temp"))),
		)
		.child(heading(
			3,
			temperament_title.clone(),
			crate::theme::fit_display(&temperament_title, width, Step::S5),
			PAPER,
		))
		.child(aside(temperament_help(&*words, soul.temperament)))
		.child(
			View()
				.class("w-full pt-3")
				.child(SectionHeading::new(words.soul_marks()).view()),
		);

	for path in SoulPath::ALL {
		let is_path = path == gift.path();
		let path_name = soul_path_name(&*words, path);
		let seed = seed_for(path_name);
		let mut path_label = View().class("flex-1 min-w-0 flex-row items-center gap-2");
		if is_path {
			path_label = path_label.child(View().aria_hidden(true).child(class_mark(spot, seed)));
		}
		path_label = path_label.child(label(
			path_name,
			Step::S2.size(),
			if is_path { PAPER } else { ASH },
		));
		column = column.child(
			View()
				.class("w-full gap-1")
				.child(
					View()
						.class("w-full flex-row items-center justify-between gap-3")
						.child(path_label)
						.child(figure(
							memory.marks(path).to_string(),
							Step::S3.size(),
							PAPER,
						)),
				)
				.child(aside(soul_path_help(&*words, path)))
				.child(View().class("pt-1").child(divider(seed))),
		);
	}

	column = column
		.child(aside(words.soul_memory_help()))
		.child(
			View()
				.class("w-full pt-3")
				.child(SectionHeading::new(words.soul_lore()).view()),
		)
		.child(aside(gift_lore(&*words, gift)));

	for milestone in 1..=max {
		let index = milestone as usize;
		let seed = seed_for("soul-milestone").wrapping_add(milestone as u32 * 17);
		column = column.child(
			View()
				.class("w-full flex-row items-start gap-3 pt-2")
				.child(
					View()
						.class("pt-1 shrink-0")
						.aria_hidden(true)
						.child(status_dot(milestone <= rank, spot, seed)),
				)
				.child(
					View()
						.class("flex-1 min-w-0 gap-1")
						.child(body(
							words.soul_milestone(
								SoulRules::RANK_LEVELS[index],
								SoulRules::RANK_MARKS[index],
								soul_path_name(&*words, gift.path()),
							),
							Step::S3.size(),
							PAPER,
						))
						.child(aside(gift_effect(&*words, gift, milestone + 1))),
				),
		);
	}
	column
}
