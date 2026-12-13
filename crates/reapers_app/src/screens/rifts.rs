//! Every rift there is, where each one opens, and whether it will open for
//! this reaper — printed on the vigil page with the persistent tab bar.

use leptoskit::prelude::*;
use reapers_rules::PlayerState;
use reapers_rules::RiftSite;

use super::open;
use super::with_player;
use crate::l10n::Messages as _;
use crate::platform;
use crate::routes::Rift;
use crate::routes::Route;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::fit_display_line;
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
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::kit::status_dot;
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
	let words = crate::app::messages();
	let spot = light();
	let demo = game.flags.demo_rift;
	let expanded = how_open().get();
	// Two phone-sized columns with a gutter, each still capped at the kit's measure.
	let wide = platform::viewport().0 >= 840.0;
	let outer = if wide {
		space::COLUMN_OUTER + space::COLUMN + space::S7
	} else {
		space::COLUMN_OUTER
	};

	let mut sites: Vec<(RiftSite, bool)> = RiftSite::ALL
		.into_iter()
		.map(|site| (site, demo || player.attuned_to(site)))
		.collect();
	// Show attuned sites first while keeping the catalogue's order within each group.
	sites.sort_by_key(|&(_, attuned)| !attuned);
	let attuned_count = sites.iter().filter(|&&(_, attuned)| attuned).count() as i64;

	let progress = View().class("flex-row items-center gap-1").children(
		sites
			.iter()
			.map(|&(site, attuned)| status_dot(attuned, spot, seed_for(site.name()))),
	);
	let mut title = View()
		.class("w-full gap-2")
		.child(
			View()
				.class("w-full flex-row flex-wrap items-center justify-between gap-2")
				.child(
					View()
						.class("flex-row items-center gap-2")
						.child(class_mark(spot, seed_for(words.rifts_overline())))
						.child(label(words.rifts_overline(), Step::S2.size(), PAPER)),
				)
				.child(
					View()
						.class("flex-row flex-wrap items-center gap-2")
						.child(progress)
						.child(figure(
							words.rifts_attuned_count(attuned_count, RiftSite::ALL.len() as i64),
							Step::S2.size(),
							PAPER,
						)),
				),
		)
		.child(fitted_title(
			words.rifts_title(),
			column_width(wide),
			if wide { Step::S7 } else { Step::S6 },
			PAPER,
		));
	// Continue the disclosure row's bottom rule across the facing column.
	if wide && !expanded && !demo {
		title = title.child(divider(seed_for(words.rifts_overline())));
	}
	let alignment = if expanded || demo {
		"items-start"
	} else {
		"items-end"
	};
	let mut entries = vec![pair(wide, title, instructions(expanded, demo), alignment)];
	for (index, (site, attuned)) in sites.into_iter().enumerate() {
		if index > 0 || demo || expanded {
			entries.push(divider(seed_for(site.name())));
		}
		entries.push(site_block(site, attuned, demo, wide));
	}

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("rifts")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{outer}px] self-center px-[{}px] pt-safe-offset-4 pb-6 gap-2",
						space::MARGIN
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

fn column_width(wide: bool) -> f32 {
	if wide {
		let insets = 2 * space::MARGIN + space::S7;
		((platform::viewport().0 as f32 - insets as f32) / 2.0).min(space::COLUMN as f32)
	} else {
		measure()
	}
}

/// Keep each place and its action adjacent in reading order at either width.
fn pair(wide: bool, place: Element, action: Element, alignment: &str) -> Element {
	if wide {
		View()
			.class(format!("w-full flex-row {alignment} gap-8"))
			.child(View().class("flex-1 min-w-0").child(place))
			.child(View().class("flex-1 min-w-0").child(action))
	} else {
		View().class("w-full gap-2").child(place).child(action)
	}
}

fn instructions(expanded: bool, demo: bool) -> Element {
	let words = crate::app::messages();
	let open_signal = how_open();
	let mut how_block = View()
		.class("w-full gap-1")
		.child(aside(words.rifts_lead()))
		.child(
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

	if demo {
		how_block = how_block.child(
			View().class("w-full pt-1").child(
				Slip::new(words.rifts_demo_note())
					.full_width()
					.test_id("rifts-demo-note")
					.view(),
			),
		);
	}
	how_block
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
fn site_block(site: RiftSite, attuned: bool, demo: bool, wide: bool) -> Element {
	let words = crate::app::messages();
	let seed = seed_for(site.name());
	let spot = light();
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
	let title_step = if wide { Step::S6 } else { Step::S5 };
	let title_size = fit_display_line(site.title(), column_width(wide), title_step);
	let place = View()
		.class("w-full gap-1")
		.child(
			View()
				.class("w-full flex-row items-center gap-2")
				.child(status_dot(attuned, spot, seed))
				.child(View().class("flex-1 min-w-0").child(label(
					&words.rifts_site(site.city(), site.collection().title()),
					Step::S1.size(),
					if attuned { PAPER } else { ASH },
				))),
		)
		.child(heading(
			2,
			site.title(),
			title_size,
			if attuned { spot } else { PAPER },
		))
		.child(figure(coordinates(site), Step::S2.size(), ASH));
	pair(wide, place, way_in, "items-center")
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
