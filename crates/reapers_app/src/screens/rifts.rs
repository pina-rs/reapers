//! Every rift there is, where each one opens, and whether it will open for
//! this reaper — printed on the vigil page with the persistent tab bar.

use leptoskit::prelude::*;
use reapers_rules::PlayerState;
use reapers_rules::RiftSite;

use super::open;
use super::with_player;
use crate::l10n::use_l10n;
use crate::routes::Rift;
use crate::routes::Route;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::fit_display;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::figure;
use crate::ui::fitted_title;
use crate::ui::heading;
use crate::ui::kit::Quiet;
use crate::ui::kit::Row;
use crate::ui::kit::Secondary;
use crate::ui::kit::Slip;
use crate::ui::kit::TabIcon;
use crate::ui::kit::app_tabs;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::label;
use crate::ui::light;

/// Whether the explanatory "How rifts work" note is expanded.
fn how_open() -> RwSignal<bool> {
	thread_local! {
		static OPEN: RwSignal<bool> = crate::ui::lasting(|| RwSignal::new(false));
	}
	OPEN.with(|open| *open)
}

/// The rifts.
pub fn page() -> Element {
	with_player(rifts_page)
}

fn rifts_page(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = use_l10n();
	let spot = light();
	let demo = game.flags.demo_rift;
	let open_signal = how_open();
	let expanded = open_signal.get();

	let mut sites: Vec<(RiftSite, bool)> = RiftSite::ALL
		.into_iter()
		.map(|site| (site, demo || player.attuned_to(site)))
		.collect();
	// Show attuned sites first while keeping the catalogue's order within each group.
	sites.sort_by_key(|&(_, attuned)| !attuned);
	let attuned_count = sites.iter().filter(|&&(_, attuned)| attuned).count() as i64;

	let mut how_block = View().class("w-full").child(
		Row::new(words.rifts_how_title())
			.disclosure(expanded)
			.test_id("rifts-how")
			.on_press(move || open_signal.update(|open| *open = !*open)),
	);
	if expanded {
		how_block = how_block.child(
			View()
				.class("w-full pt-2 pb-1 gap-2")
				.child(aside(words.rifts_stand_in()))
				.child(aside(words.rifts_location_note())),
		);
	}

	let mut entries = vec![aside(words.rifts_lead()), how_block];
	if demo {
		entries.push(
			View().class("w-full pt-1").child(
				Slip::new(words.rifts_demo_note())
					.full_width()
					.test_id("rifts-demo-note")
					.view(),
			),
		);
	}
	for (index, (site, attuned)) in sites.into_iter().enumerate() {
		let ruled = index > 0 || demo || expanded;
		entries.push(site_block(site, attuned, demo, ruled));
	}

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("rifts")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-4 pb-6 gap-3",
						space::COLUMN_OUTER,
						space::MARGIN
					))
					.child(
						View()
							.class("w-full flex-row items-center justify-between gap-3")
							.child(label(words.rifts_overline(), Step::S2.size(), ASH))
							.child(figure(
								words
									.rifts_attuned_count(attuned_count, RiftSite::ALL.len() as i64),
								Step::S2.size(),
								PAPER,
							)),
					)
					.child(fitted_title(
						words.rifts_title(),
						measure(),
						Step::S6,
						PAPER,
					))
					.children(entries),
			),
		)
		.child(
			View()
				.class("w-full shrink-0")
				.child(app_tabs(TabIcon::Crack, spot)),
		)
}

/// The site's position as it would be written on a chart.
fn coordinates(site: RiftSite) -> String {
	let part = |value: f64, positive: char, negative: char| {
		format!(
			"{:.4}° {}",
			value.abs(),
			if value >= 0.0 { positive } else { negative }
		)
	};
	format!(
		"{}  {}",
		part(site.latitude(), 'N', 'S'),
		part(site.longitude(), 'E', 'W')
	)
}

/// One rift: the place, whose dead come through it, and a secondary entry
/// action (never a column of competing primary buttons) or a vault link
/// when not yet attuned.
fn site_block(site: RiftSite, attuned: bool, demo: bool, ruled: bool) -> Element {
	let words = use_l10n();
	let seed = seed_for(site.name());
	let way_in = if attuned {
		let mut button = Secondary::new(if demo {
			words.rifts_demo_open()
		} else {
			words.rifts_open()
		})
		.test_id(format!("rift-enter-{}", site.name()));
		if demo {
			button = button.detail(words.rifts_demo_detail());
		}
		button.on_press(move || {
			open(Rift {
				site: site.name().to_owned(),
			});
		})
	} else {
		View()
			.class("w-full gap-1")
			.child(
				aside(words.rifts_attune(site.collection().title()))
					.test_id(format!("rift-shut-{}", site.name())),
			)
			.child(Quiet::new(words.codex_go_vault()).on_press(|| open(Route::Vault)))
	};
	let title_size = fit_display(site.title(), measure(), Step::S6);
	let mut block = View().class(if ruled {
		"w-full pt-4 gap-2"
	} else {
		"w-full pt-2 gap-2"
	});
	if ruled {
		block = block.child(divider(seed));
	}
	block
		.child(
			View()
				.class("w-full gap-1 pt-1")
				.child(label(
					&words.rifts_site(site.city(), site.collection().title()),
					Step::S1.size(),
					ASH,
				))
				.child(figure(coordinates(site), Step::S1.size(), ASH)),
		)
		.child(heading(2, site.title(), title_size, PAPER))
		.child(View().class("w-full pt-1").child(way_in))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_site_is_written_as_on_a_chart() {
		let written = coordinates(RiftSite::ALL[0]);
		assert!(written.contains('°'));
		assert!(written.contains('N') || written.contains('S'));
	}
}
