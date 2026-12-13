//! Soul: the birth gift and temperament, every gift of the calling to try,
//! and illustrative memories along the three paths. The Flutter studio's
//! third tab; the ledger itself is the codex's ([`soul_ledger`]).

use leptoskit::prelude::*;
use reapers_rules::ReaperGift;
use reapers_rules::SoulMemory;
use reapers_rules::SoulPath;

use super::act;
use super::controls::chip;
use super::controls::chips;
use super::controls::text_button;
use super::growth::level_slider;
use super::specimen::Specimen;
use crate::l10n::Messages as _;
use crate::lookups::gift_name;
use crate::lookups::soul_path_name;
use crate::screens::soul::soul_ledger;
use crate::ui::aside;
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;

/// The soul section.
pub fn soul(specimen: &Specimen) -> Element {
	let words = crate::app::messages();
	let calling = specimen.genome.reaper_class;
	let born = specimen.soul().gift;

	let mut column = View()
		.class("w-full pt-4 pb-6 gap-3")
		.child(aside(words.soul_intro()))
		.child(level_slider(specimen, "studio-soul-level"))
		.child(
			View()
				.class("w-full gap-3 pt-2")
				.child(SectionHeading::new(words.soul_gift_choice()).view())
				.child(chips(
					ReaperGift::ALL
						.into_iter()
						.filter(|gift| gift.reaper_class() == calling)
						.map(|gift| {
							chip(
								gift_name(words, gift),
								born == gift,
								format!("studio-gift-{}", gift.name()),
								Some(Box::new(move || act(move |s| s.try_gift(gift)))),
							)
						})
						.collect(),
				)),
		)
		.child(soul_ledger(
			&specimen.genome,
			specimen.level(),
			&specimen.memory,
		))
		.child(
			View()
				.class("w-full pt-2")
				.child(aside(words.soul_preview_help())),
		);
	for path in SoulPath::ALL {
		column = column.child(
			Secondary::new(words.soul_preview_mark(soul_path_name(words, path)))
				.detail(specimen.memory.marks(path).to_string())
				.test_id(format!("studio-memory-{}", path.name()))
				.on_press(move || {
					act(move |s| {
						s.absorb(Some(path));
					});
				}),
		);
	}
	column.child(text_button(
		words.soul_preview_reset(),
		"studio-memory-reset",
		|| act(|s| s.memory = SoulMemory::default()),
	))
}
