//! Where anima is spent: weapons that change how a hunt plays, outfits that
//! only change how the reaper looks, and arts learned by absorbing husks.
//!
//! Whatever is tapped is tried on at once on the unobstructed Second Ink
//! stage above or beside the list, with a preview banner and reset control.

use leptoskit::prelude::*;
use reapers_rules::Art;
use reapers_rules::ArtRules;
use reapers_rules::HuntRules;
use reapers_rules::NftCollection;
use reapers_rules::Outfit;
use reapers_rules::PlayerState;
use reapers_rules::Progression;
use reapers_rules::ReaperClass;
use reapers_rules::ReaperState;
use reapers_rules::Temper;
use reapers_rules::Weapon;
use reapers_rules::WeaponKind;

use super::with_player;
use crate::l10n::Messages as _;
use crate::lookups::art_line;
use crate::lookups::art_name;
use crate::lookups::outfit_line;
use crate::lookups::outfit_name;
use crate::lookups::temper_name;
use crate::lookups::weapon_name;
use crate::lookups::weapon_trait;
use crate::platform;
use crate::seams::ReaperStageProps;
use crate::seams::reaper_stage;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::roman_numeral;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_title;
use crate::ui::kit::Chip;
use crate::ui::kit::Quiet;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::State;
use crate::ui::kit::SubTab;
use crate::ui::kit::Surface;
use crate::ui::kit::TabIcon;
use crate::ui::kit::app_tabs;
use crate::ui::kit::divider;
use crate::ui::kit::lamp;
use crate::ui::kit::measure;
use crate::ui::kit::stage_floor;
use crate::ui::kit::status_dot;
use crate::ui::kit::sub_tabs;
use crate::ui::label;
use crate::ui::light;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
	Weapons,
	Arts,
	Outfits,
}

/// The armory's own state: which tab is open, which reaper it was fitting,
/// and what the reaper is trying on. `None` means what it wields and
/// wears.
#[derive(Clone, Copy)]
struct Fitting {
	tab: RwSignal<Tab>,
	reaper_id: RwSignal<Option<String>>,
	weapon: RwSignal<Option<Weapon>>,
	outfit: RwSignal<Option<Outfit>>,
}

fn fitting() -> Fitting {
	thread_local! {
		static FITTING: Fitting = crate::ui::lasting(|| Fitting {
			tab: RwSignal::new(Tab::Weapons),
			reaper_id: RwSignal::new(None),
			weapon: RwSignal::new(None),
			outfit: RwSignal::new(None),
		});
	}
	FITTING.with(|fitting| *fitting)
}

/// Every kind of weapon, with the one this class was born holding first.
fn weapon_order(reaper_class: ReaperClass) -> Vec<WeaponKind> {
	std::iter::once(reaper_class.weapon())
		.chain(
			WeaponKind::ALL
				.into_iter()
				.filter(|kind| *kind != reaper_class.weapon()),
		)
		.collect()
}

/// The armory.
pub fn page() -> Element {
	with_player(armory_page)
}

#[allow(
	clippy::too_many_lines,
	reason = "one fitting room, read top to bottom"
)]
fn armory_page(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	let (Some(reaper), Some(wielded)) = (player.active_reaper().cloned(), player.weapon()) else {
		return View();
	};
	let fitting = fitting();
	// Reset unsaved try-on previews whenever the player switches active reapers.
	let current_id = reaper.id().to_owned();
	if fitting.reaper_id.get_untracked().as_deref() != Some(current_id.as_str()) {
		fitting.reaper_id.set(Some(current_id));
		fitting.weapon.set(None);
		fitting.outfit.set(None);
	}
	let tried_weapon = fitting.weapon.get().unwrap_or(wielded);
	let tried_outfit = fitting.outfit.get().unwrap_or(player.outfit());
	let tab = fitting.tab.get();
	let spot = light();

	let mut preview_parts = Vec::with_capacity(2);
	if tried_weapon != wielded {
		preview_parts.push(format!(
			"{} {}",
			temper_name(words, tried_weapon.temper),
			weapon_name(words, tried_weapon.kind)
		));
	}
	if tried_outfit != player.outfit() {
		preview_parts.push(outfit_name(words, tried_outfit).to_owned());
	}
	let preview_item = (!preview_parts.is_empty()).then(|| preview_parts.join(" · "));

	let rows: Vec<Element> = match tab {
		Tab::Arts => {
			std::iter::once(
				View()
					.class("w-full pt-3")
					.child(aside(words.armory_art_note())),
			)
			.chain(
				Art::ALL
					.into_iter()
					.map(|art| art_row(game, art, &reaper, spot)),
			)
			.collect()
		}
		Tab::Outfits => {
			std::iter::once(
				View()
					.class("w-full pt-3")
					.child(aside(words.armory_outfit_note())),
			)
			.chain(
				Outfit::ALL
					.into_iter()
					.map(|outfit| outfit_row(game, player, outfit, tried_outfit == outfit, spot)),
			)
			.collect()
		}
		Tab::Weapons => {
			let mut rows = Vec::new();
			for kind in weapon_order(player.genome().reaper_class) {
				let tempo = HuntRules::TICK_RATE as f64
					/ reapers_rules::weapon_profile(kind).swing_ticks as f64;
				rows.push(
					View().class("w-full pt-4").child(
						SectionHeading::new(weapon_name(words, kind))
							.detail(words.armory_tempo(&format!("{tempo:.1}")))
							.view(),
					),
				);
				if let Some(trait_text) = weapon_trait(words, kind) {
					rows.push(View().class("w-full pb-1").child(aside(trait_text)));
				}
				for temper in Temper::ALL {
					let weapon = Weapon::new(kind, temper);
					rows.push(weapon_row(
						game,
						player,
						weapon,
						tried_weapon == weapon,
						spot,
					));
				}
			}
			rows
		}
	};

	let tabs = sub_tabs(
		vec![
			SubTab::new(
				words.armory_weapons(),
				"armory-tab-weapons",
				tab == Tab::Weapons,
				move || fitting.tab.set(Tab::Weapons),
			),
			SubTab::new(
				words.armory_arts(),
				"armory-tab-arts",
				tab == Tab::Arts,
				move || fitting.tab.set(Tab::Arts),
			),
			SubTab::new(
				words.armory_outfits(),
				"armory-tab-outfits",
				tab == Tab::Outfits,
				move || fitting.tab.set(Tab::Outfits),
			),
		],
		spot,
		Surface::Vigil,
		words.armory_overline(),
	);

	let (vw, vh) = platform::viewport();
	let show_stage = tab != Tab::Arts;
	let wide = show_stage && vw >= f64::from(2 * space::COLUMN_OUTER);
	let (page_width, direction) = if wide {
		(2 * space::COLUMN_OUTER, "flex-row")
	} else {
		(space::COLUMN_OUTER, "flex-col")
	};
	// A square at most beside the list. Above it, leave room for the
	// category strip and three full equipment rows even on a 320 × 568 phone.
	let stage_height = if wide {
		(vh as f32 * 0.68).min(space::COLUMN_OUTER as f32)
	} else {
		(vh as f32 * 0.27).min(space::COLUMN_OUTER as f32 / 2.0)
	};
	let lamp_radius = (stage_height * 0.30)
		.min(vw as f32 * 0.24)
		.min(space::LAMP_RADIUS)
		.round();
	let lamp_progress = Progression::level_progress(player.xp());

	// Keep Scene3d mounted in one stable DOM slot across viewport resizes and
	// Arts tab toggles: under WebGL2 a scene's renderer stays bound to its
	// first canvas, so moving or unmounting Scene3d blanks the stage.
	let height = if show_stage {
		stage_height.round()
	} else {
		0.0
	};
	let mut stage = View()
		.class(format!(
			"relative w-full max-w-[{}px] h-[{height}px] max-h-full self-center shrink-0 overflow-hidden",
			space::COLUMN_OUTER
		))
		.child(
			View()
				.class("absolute inset-0 items-center justify-center")
				.enabled(false)
				.aria_hidden(true)
				.child(lamp(
					lamp_radius,
					lamp_progress,
					spot,
					seed_for("armory-lamp"),
				)),
		)
		.child(stage_floor(seed_for("armory-floor")))
		.child(reaper_stage(&ReaperStageProps::new(
			player.genome(),
			tried_weapon,
			tried_outfit,
		)));
	if !show_stage {
		stage = stage.enabled(false).aria_hidden(true);
	}

	let mut tab_strip = View()
		.class(format!(
			"w-full max-w-[{}px] self-center shrink-0 px-[{}px]",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.child(tabs);
	if let Some(item) = preview_item {
		tab_strip = tab_strip.child(
			View()
				.class(format!(
					"w-full flex-row items-center justify-between gap-2 px-3 py-1 mt-2 {}",
					class::SCRIM_BG
				))
				.test_id("armory-preview-bar")
				.child(
					label(&words.armory_previewing(&item), Step::S2.size(), PAPER)
						.class("flex-1 min-w-0 truncate"),
				)
				.child(
					Quiet::new(words.armory_reset_preview())
						.test_id("armory-reset-preview")
						.on_press(move || {
							fitting.weapon.set(None);
							fitting.outfit.set(None);
						}),
				),
		);
	}

	let rows_column = View()
		.class(format!(
			"w-full max-w-[{}px] self-center px-[{}px] pt-1 pb-6",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.children(rows);

	// Keep the categories and reset in reach while browsing. On a short
	// landscape phone let them scroll too, so a preview can't crowd out the list.
	let equipment = if !wide && vh < 480.0 {
		ScrollView()
			.class("flex-1 min-h-0 w-full")
			.child(View().class("w-full").child(tab_strip).child(rows_column))
	} else {
		View()
			.class("flex-1 min-h-0 min-w-0")
			.child(tab_strip)
			.child(
				ScrollView()
					.class("flex-1 min-h-0 w-full")
					.child(rows_column),
			)
	};

	View()
		.class(format!(
			"flex-1 min-h-screen w-full {}",
			class::VIGIL_BG
		))
		.test_id("armory")
		.child(
			// Header sits cleanly above the 3D stage so nothing prints over the reaper.
			View()
				.class(format!(
					"w-full max-w-[{page_width}px] self-center shrink-0 flex-row items-center justify-between gap-3 px-[{}px] pt-safe-offset-4 pb-2",
					space::MARGIN
				))
				.child(fitted_title(
					words.armory_overline(),
					(measure() - 120.0).max(120.0),
					Step::S6,
					PAPER,
				))
				.child(
					figure(words.armory_anima(player.anima()), Step::S3.size(), PAPER)
						.test_id("armory-anima"),
				),
		)
		.child(
			View()
				.class(format!(
					"flex-1 min-h-0 w-full max-w-[{page_width}px] self-center items-stretch {direction}"
				))
				.child(stage)
				.child(equipment),
		)
		.child(
			View()
				.class("w-full shrink-0")
				.child(app_tabs(TabIcon::Blade, spot)),
		)
}

/// What the trailing control of an armory row shows.
enum RowAction {
	/// An actionable chip (buy, wield, wear, or attune).
	Button {
		label: String,
		accessibility_label: String,
		on_press: Box<dyn Fn() + Send + Sync>,
	},
	/// A visible but currently unaffordable price chip.
	Disabled {
		label: String,
		accessibility_label: String,
	},
	/// A passive status readout (wielded, worn, or level-gated).
	Passive(String),
}

/// One thing the armory sells: press the row (≥ 48 pt tall) to try it on,
/// press the chip on the right to buy or wield it. No small text is ever
/// printed in the spot colour (§15.1).
#[allow(
	clippy::too_many_arguments,
	reason = "one row, laid out from its parts"
)]
fn armory_row(
	id: &str,
	title: &str,
	preview_label: String,
	detail: Element,
	action: RowAction,
	tried: bool,
	on_try: impl Fn() + Send + Sync + 'static,
	spot: Rgb,
) -> Element {
	let seed = seed_for(id);
	let action_control = match action {
		RowAction::Button {
			label: text,
			accessibility_label,
			on_press,
		} => {
			Chip::new(text, false, spot)
				.action()
				.accessibility_label(accessibility_label)
				.on_press(on_press)
		}
		RowAction::Disabled {
			label: text,
			accessibility_label,
		} => {
			Chip::new(text, false, spot)
				.action()
				.state(State::Disabled)
				.accessibility_label(accessibility_label)
				.print()
		}
		RowAction::Passive(text) => {
			View()
				.class("min-h-[44px] min-w-[76px] items-end justify-center px-2")
				.child(label(&text, Step::S2.size(), ASH))
		}
	};
	View()
		.class("relative w-full flex-row items-center gap-3 py-1")
		.test_id(id.to_owned())
		.child(
			Pressable(preview_label)
				.class(format!(
					"flex-1 min-w-0 min-h-[48px] flex-row items-center gap-3 px-1 py-2 active:bg-[{}]",
					SCRIM.hex()
				))
				.aria_pressed(tried)
				.on_press(move || {
					platform::tap();
					on_try();
				})
				.child(
					View()
						.class("shrink-0")
						.aria_hidden(true)
						.child(status_dot(tried, spot, seed)),
				)
				.child(
					View()
						.class("flex-1 min-w-0 gap-1")
						.child(body(title, Step::S4.size(), PAPER))
						.child(detail),
				),
		)
		.child(View().class("shrink-0").child(action_control))
		.child(
			View()
				.class("absolute left-0 right-0 bottom-[-2px]")
				.child(divider(seed)),
		)
}

fn weapon_row(game: Game, player: &PlayerState, weapon: Weapon, tried: bool, spot: Rgb) -> Element {
	let words = crate::app::messages();
	let owned = player.weapons().contains(&weapon);
	let price = weapon.price_for(player.genome().reaper_class);
	let reachable = player.level() >= weapon.level_required();
	let affordable = player.anima() >= price;
	let temper = temper_name(words, weapon.temper);
	let full_name = format!("{temper} {}", weapon_name(words, weapon.kind));
	let strike = format!("{:.2}", weapon.profile().strike * weapon.temper.strike());
	let buy = move || {
		game.change_optimistic(
			move |state| state.buy_weapon(weapon),
			move |keeper| async move { keeper.buy_weapon(weapon).await },
			|_| {},
		);
	};
	let wield = move || {
		game.change_optimistic(
			move |state| state.wield(weapon),
			move |keeper| async move { keeper.wield(weapon).await },
			|_| {},
		);
	};
	let action = if player.weapon() == Some(weapon) {
		RowAction::Passive(words.armory_wielded().to_owned())
	} else if owned {
		RowAction::Button {
			label: words.armory_wield().to_owned(),
			accessibility_label: words.armory_wield_action(&full_name),
			on_press: Box::new(wield),
		}
	} else if !reachable {
		RowAction::Passive(words.armory_needs_level(&roman_numeral(weapon.level_required())))
	} else if price == 0 {
		RowAction::Button {
			label: words.armory_free().to_owned(),
			accessibility_label: format!("{full_name}, {}", words.armory_free()),
			on_press: Box::new(buy),
		}
	} else {
		let price_text = words.armory_anima(price);
		if affordable {
			RowAction::Button {
				accessibility_label: words.armory_buy_action(&full_name, price),
				label: price_text,
				on_press: Box::new(buy),
			}
		} else {
			RowAction::Disabled {
				label: price_text,
				accessibility_label: format!("{full_name}, {}", words.armory_needs_anima(price)),
			}
		}
	};
	armory_row(
		&format!("armory-weapon-{}", weapon.id()),
		temper,
		words.armory_preview_action(&full_name),
		figure(words.armory_strike(&strike), Step::S2.size(), ASH),
		action,
		tried,
		move || fitting().weapon.set(Some(weapon)),
		spot,
	)
}

fn outfit_row(game: Game, player: &PlayerState, outfit: Outfit, tried: bool, spot: Rgb) -> Element {
	let words = crate::app::messages();
	let owned = player.outfits().contains(&outfit);
	let reachable = player.level() >= outfit.level_required();
	let price = outfit.price();
	let affordable = player.anima() >= price;
	let name = outfit_name(words, outfit);
	let buy = move || {
		game.change_optimistic(
			move |state| state.buy_outfit(outfit),
			move |keeper| async move { keeper.buy_outfit(outfit).await },
			|_| {},
		);
	};
	let wear = move || {
		game.change_optimistic(
			move |state| state.wear(outfit),
			move |keeper| async move { keeper.wear(outfit).await },
			|_| {},
		);
	};
	let action = if player.outfit() == outfit {
		RowAction::Passive(words.armory_worn().to_owned())
	} else if owned {
		RowAction::Button {
			label: words.armory_wear().to_owned(),
			accessibility_label: words.armory_wear_action(name),
			on_press: Box::new(wear),
		}
	} else if !reachable {
		RowAction::Passive(words.armory_needs_level(&roman_numeral(outfit.level_required())))
	} else {
		let price_text = words.armory_anima(price);
		if affordable {
			RowAction::Button {
				accessibility_label: words.armory_buy_action(name, price),
				label: price_text,
				on_press: Box::new(buy),
			}
		} else {
			RowAction::Disabled {
				label: price_text,
				accessibility_label: format!("{name}, {}", words.armory_needs_anima(price)),
			}
		}
	};
	View().class("w-full pt-1").child(armory_row(
		&format!("armory-outfit-{}", outfit.name()),
		name,
		words.armory_preview_action(name),
		aside(outfit_line(words, outfit)),
		action,
		tried,
		move || fitting().outfit.set(Some(outfit)),
		spot,
	))
}

/// One art: what it does, how deep the reaper knows it, and whether it is
/// the one the reaper throws.
fn art_row(game: Game, art: Art, reaper: &ReaperState, spot: Rgb) -> Element {
	let words = crate::app::messages();
	let rank = reaper.art_rank(art);
	let absorbed = reaper.art_absorbed_count(art);
	let seed = seed_for(art.name());
	let name = art_name(words, art);
	// How many more it takes to go deeper, once the art is known at all.
	let next = (rank > 0 && rank < ArtRules::MAX_RANK)
		.then(|| ArtRules::ABSORBED_FOR_RANK[rank as usize] as i64 - absorbed as i64);
	let carriers = NftCollection::ALL
		.into_iter()
		.filter(|collection| art.vessels().contains(&collection.vessel()))
		.map(NftCollection::title)
		.collect::<Vec<_>>()
		.join(", ");
	let mut facts = Vec::new();
	if rank > 0 {
		facts.push(words.armory_art_rank(rank));
	}
	if let Some(next) = next {
		facts.push(words.armory_art_next(next));
	}

	let ready = reaper.art() == Some(art);
	let action_control = if !ready && rank > 0 {
		Chip::new(words.armory_art_take(), false, spot)
			.action()
			.accessibility_label(words.armory_ready_action(name))
			.on_press(move || {
				game.change_optimistic(
					move |state| state.attune(art),
					move |keeper| async move { keeper.attune(art).await },
					|_| {},
				);
			})
	} else {
		let word = if ready {
			words.armory_art_ready()
		} else {
			words.armory_art_unlearned()
		};
		View()
			.class("min-h-[44px] min-w-[76px] items-end justify-center px-2")
			.child(label(
				word,
				Step::S2.size(),
				if ready { PAPER } else { ASH },
			))
	};

	let mut details = View()
		.class("flex-1 min-w-0 gap-1")
		.child(body(
			name,
			Step::S4.size(),
			if rank > 0 { PAPER } else { ASH },
		))
		.child(aside(art_line(words, art)));
	if !facts.is_empty() {
		details = details.child(figure(facts.join(" · "), Step::S2.size(), PAPER));
	}
	details = details.child(aside(words.armory_art_source(&carriers)));

	View()
		.class("relative w-full flex-row items-start gap-3 py-3")
		.test_id(format!("armory-art-{}", art.name()))
		.child(
			View()
				.class("pt-1 shrink-0")
				.aria_hidden(true)
				.child(status_dot(ready, spot, seed)),
		)
		.child(details)
		.child(View().class("shrink-0").child(action_control))
		.child(
			View()
				.class("absolute left-0 right-0 bottom-[-2px]")
				.child(divider(seed)),
		)
}
