//! The kit page: every control and mark of Second Ink (the art bible, §8)
//! in every state it can be in, on the vigil page, for whoever builds a
//! screen and whoever checks one against the bible. Debug builds only: a
//! release sends `/kit` home.
//!
//! The first control of each kind is live: it answers a press and the
//! keyboard. The rest are prints of one state, held.

use leptoskit::prelude::*;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::ReaperClass;

use crate::l10n::Messages as _;
use crate::lookups::light_name;
use crate::state::Game;
use crate::theme;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::display;
use crate::ui::figure;
use crate::ui::fitted_title;
use crate::ui::ink;
use crate::ui::kit::BackButton;
use crate::ui::kit::Chip;
use crate::ui::kit::Field;
use crate::ui::kit::FieldState;
use crate::ui::kit::PaperSheet;
use crate::ui::kit::Primary;
use crate::ui::kit::Quiet;
use crate::ui::kit::Row;
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::Slip;
use crate::ui::kit::SlipState;
use crate::ui::kit::StatRow;
use crate::ui::kit::State;
use crate::ui::kit::StepRow;
use crate::ui::kit::SubTab;
use crate::ui::kit::Surface;
use crate::ui::kit::Tab;
use crate::ui::kit::TabIcon;
use crate::ui::kit::Toggle;
use crate::ui::kit::ToggleKind;
use crate::ui::kit::class_mark;
use crate::ui::kit::lamp;
use crate::ui::kit::meter;
use crate::ui::kit::pips;
use crate::ui::kit::pips_on;
use crate::ui::kit::rating_pips;
use crate::ui::kit::soul_dial;
use crate::ui::kit::stamp;
use crate::ui::kit::stamp_on;
use crate::ui::kit::status_dot;
use crate::ui::kit::sub_tabs;
use crate::ui::kit::tally;
use crate::ui::label;
use crate::ui::light as class_light;
use crate::ui::margin;

/// An optional class light override on `/kit` so every control and mark can
/// be inspected across all six lights (including Cobalt's 4.78:1 floor).
fn chosen_light() -> RwSignal<Option<ReaperClass>> {
	thread_local! {
		static CHOSEN: RwSignal<Option<ReaperClass>> =
			crate::ui::lasting(|| RwSignal::new(None));
	}
	CHOSEN.with(|signal| *signal)
}

/// Centers a normal specimen band to the 520 pt measure (`COLUMN_OUTER`
/// with 20 pt side margins). Full-bleed paper sheets sit outside this band
/// so their deckled edge runs cleanly from edge to edge.
fn band(element: Element) -> Element {
	View()
		.class(format!(
			"w-full max-w-[{}px] self-center px-[{}px]",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.child(element)
}

/// The page, or home in a release build.
pub fn page() -> Element {
	let game = Game::get();
	if game.flags.release {
		return crate::screens::home::page();
	}
	let words = crate::app::messages();
	let spot = light();
	let before = (ink::drawn(), ink::asked());
	let sections = vec![
		band(section("type", words.kit_section_type(), type_scale(spot))),
		band(section(
			"primary",
			words.kit_section_primary(),
			primaries(spot),
		)),
		band(section(
			"secondary",
			words.kit_section_secondary(),
			secondaries(),
		)),
		band(section("quiet", words.kit_section_quiet(), quiets())),
		band(section("rows", words.kit_section_rows(), rows())),
		band(section("tabs", words.kit_section_tabs(), tabs(spot))),
		band(section("chrome", words.kit_section_chrome(), chrome(spot))),
		band(section("slips", words.kit_section_slips(), slips())),
		band(section("stamps", words.kit_section_stamps(), stamps(spot))),
		band(section("dial", words.kit_section_dial(), dials(spot))),
		band(section("lamp", words.kit_section_lamp(), lamps(spot))),
		band(section("meter", words.kit_section_meter(), meters())),
		band(section("tally", words.kit_section_tally(), tallies(spot))),
		full_bleed_section(
			"sheet",
			words.kit_section_sheet(),
			words.kit_state_open(),
			sheet_specimen(),
		),
		full_bleed_section(
			"paper",
			words.kit_section_paper(),
			words.kit_state_rest(),
			on_paper_specimen(spot),
		),
		band(section("fields", words.kit_section_fields(), fields())),
		band(section(
			"toggles",
			words.kit_section_toggles(),
			toggles(spot),
		)),
	];
	let drawn = ink::drawn() - before.0;
	let asked = ink::asked() - before.1;
	let ink_line = words.kit_ink(drawn as i64, asked as i64, ink::drawn() as i64);
	crate::platform::log(&format!("kit: {ink_line}"));

	let header = band(
		View()
			.class("w-full")
			.child(BackButton::new().back_or_home())
			.child(margin(words.kit_overline()).class("mt-4"))
			.child(
				fitted_title(
					words.kit_title(),
					crate::ui::kit::measure(),
					Step::S7,
					PAPER,
				)
				.class("mt-2"),
			)
			.child(aside(words.kit_intro()).class("mt-3"))
			.child(light_switcher(spot)),
	);
	let footer = band(
		section_frame("ink", words.kit_section_ink())
			.child(body(ink_line, Step::S3.size(), PAPER).test_id("kit-ink")),
	);
	let column = View()
		.class("w-full pt-safe-offset-2 pb-16")
		.child(header)
		.children(sections)
		.child(footer);
	View()
		.class(format!("flex-1 w-full h-full {}", class::VIGIL_BG))
		.test_id("kit")
		.child(ScrollView().class("flex-1 w-full").child(column))
}

/// The spot the specimens are printed in: the switcher's chosen class light,
/// or the bound reaper's light, or the Ferryman's lantern before an oath.
fn light() -> theme::Rgb {
	if let Some(calling) = chosen_light().get() {
		return theme::light(calling);
	}
	let bound = class_light();
	if bound == theme::UNBOUND {
		theme::LANTERN
	} else {
		bound
	}
}

/// Live switcher across all six class lights so every specimen can be
/// checked in Chaff, Lantern, Verdigris, Cobalt, Wisp, and Mauve.
fn light_switcher(current: theme::Rgb) -> Element {
	let words = crate::app::messages();
	let row = ReaperClass::ALL.into_iter().fold(
		View().class("w-full flex-row flex-wrap gap-2"),
		|row, calling| {
			let spot = theme::light(calling);
			row.child(
				Chip::new(light_name(words, calling), spot == current, spot)
					.test_id(format!("kit-light-{}", calling.name()))
					.on_press(move || chosen_light().set(Some(calling))),
			)
		},
	);
	View()
		.class("w-full gap-2 pt-5")
		.child(margin(words.kit_light()))
		.child(row)
}

/// A section's frame: a semantic `<h2>` over a rough rule.
fn section_frame(slug: &str, title: &str) -> Element {
	View()
		.class("w-full gap-4 pt-10 pb-4")
		.test_id(format!("kit-section-{slug}"))
		.child(SectionHeading::new(title).view())
}

/// A section of specimens.
fn section(slug: &str, title: &str, specimens: Vec<Element>) -> Element {
	section_frame(slug, title).children(specimens)
}

/// A full-bleed paper section: heading and state label sit inside the standard
/// column measure while the deckled [`PaperSheet`] spans the full viewport.
fn full_bleed_section(slug: &str, title: &str, state: &str, sheet: Element) -> Element {
	View()
		.class("w-full pt-10 pb-4 gap-3")
		.test_id(format!("kit-section-{slug}"))
		.child(band(
			View()
				.class("w-full gap-3")
				.child(SectionHeading::new(title).view())
				.child(margin(state)),
		))
		.child(sheet)
}

/// One specimen under the name of its state.
fn specimen(state: &str, element: Element) -> Element {
	View()
		.class("w-full gap-3 pt-2")
		.child(margin(state))
		.child(element)
}

/// The name of a control's state, in the kit's words.
fn state_name(state: State) -> &'static str {
	let words = crate::app::messages();
	match state {
		State::Rest => words.kit_state_rest(),
		State::Pressed => words.kit_state_pressed(),
		State::Focused => words.kit_state_focused(),
		State::Busy => words.kit_state_busy(),
		State::Disabled => words.kit_state_disabled(),
	}
}

/// A step's caption, from its tokens: "s7 40/38 · Display".
fn step_caption(index: usize, step: Step, face: &str) -> String {
	format!("s{} {}/{} · {face}", index + 1, step.size(), step.leading())
}

fn type_scale(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	let name = words.kit_sample_field_value();
	let caption = |step: Step, face: &str| {
		let index = Step::ALL
			.iter()
			.position(|each| *each == step)
			.unwrap_or_default();
		step_caption(index, step, face)
	};
	vec![
		specimen(
			&caption(Step::S7, "Display"),
			display(name, Step::S7.size(), PAPER),
		),
		specimen(
			&caption(Step::S6, "Display"),
			display(name, Step::S6.size(), PAPER),
		),
		specimen(
			&caption(Step::S5, "Display"),
			display(name, Step::S5.size(), spot),
		),
		specimen(
			&caption(Step::S4, "Text"),
			body(words.kit_sample_slip(), Step::S4.size(), PAPER),
		),
		specimen(
			&caption(Step::S3, "Text"),
			body(words.kit_intro(), Step::S3.size(), PAPER),
		),
		specimen(&caption(Step::S3, "Text"), aside(words.kit_intro())),
		specimen(
			&caption(Step::S2, "Figures"),
			figure("214/400 · 1:47 · 3.00", Step::S2.size(), PAPER),
		),
		specimen(
			&caption(Step::S1, "Figures"),
			label(words.sanctum_loose(), Step::S1.size(), ASH),
		),
	]
}

fn primaries(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	State::ALL
		.into_iter()
		.map(|state| {
			let primary =
				Primary::new(words.kit_sample_primary(), spot).detail(words.kit_sample_nearby());
			let primary = match state {
				State::Rest => primary.test_id("kit-live-primary").on_press(|| {}),
				State::Disabled => primary.disabled(words.kit_sample_reason()).print(),
				_ => primary.state(state).print(),
			};
			specimen(state_name(state), primary)
		})
		.collect()
}

fn secondaries() -> Vec<Element> {
	let words = crate::app::messages();
	let mut specimens: Vec<Element> = State::ALL
		.into_iter()
		.map(|state| {
			let secondary = Secondary::new(words.kit_sample_secondary());
			let secondary = if state == State::Rest {
				secondary.test_id("kit-live-secondary").on_press(|| {})
			} else {
				secondary.state(state).print()
			};
			specimen(state_name(state), secondary)
		})
		.collect();
	specimens.push(specimen(
		words.kit_state_destructive(),
		Secondary::new(words.vault_release()).destructive().print(),
	));
	specimens
}

fn quiets() -> Vec<Element> {
	let words = crate::app::messages();
	State::ALL
		.into_iter()
		.map(|state| {
			let quiet = Quiet::new(words.sanctum_colophon());
			let quiet = if state == State::Rest {
				quiet.test_id("kit-live-quiet").on_press(|| {})
			} else {
				quiet.state(state).print()
			};
			specimen(state_name(state), quiet)
		})
		.collect()
}

fn rows() -> Vec<Element> {
	let words = crate::app::messages();
	let title = Nft::new(NftCollection::PeskyPenguins, 1).title();
	State::ALL
		.into_iter()
		.map(|state| {
			let row = Row::new(title.clone())
				.status(words.kit_sample_status())
				.figure("1:47");
			let row = if state == State::Rest {
				row.test_id("kit-live-row").on_press(|| {})
			} else {
				row.state(state).print()
			};
			specimen(state_name(state), row)
		})
		.collect()
}

/// The five tabs, with the sanctum active, the vault in `vault` and the
/// codex in `codex`.
fn tab_set(vault: State, codex: State, live: bool) -> Vec<Tab> {
	let words = crate::app::messages();
	[
		(
			TabIcon::Lamp,
			words.sanctum_overline(),
			"sanctum",
			State::Rest,
		),
		(TabIcon::Box, words.sanctum_vault(), "vault", vault),
		(
			TabIcon::Blade,
			words.sanctum_armory(),
			"armory",
			State::Rest,
		),
		(TabIcon::Book, words.sanctum_codex(), "codex", codex),
		(TabIcon::Crack, words.sanctum_rifts(), "rifts", State::Rest),
	]
	.into_iter()
	.enumerate()
	.map(|(index, (icon, text, slug, state))| {
		Tab {
			icon,
			label: text.to_owned(),
			test_id: if live && index == 1 {
				"kit-live-tab".to_owned()
			} else {
				format!("kit-tab-{slug}-{}", if live { "live" } else { "print" })
			},
			active: index == 0,
			state: if live { State::Rest } else { state },
			open: Box::new(|| {}),
		}
	})
	.collect()
}

fn tabs(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	vec![
		specimen(
			&format!("{} · {}", words.kit_state_active(), words.kit_state_rest()),
			crate::ui::kit::tab_bar(tab_set(State::Rest, State::Rest, true), spot),
		),
		specimen(
			&format!(
				"{} · {}",
				words.kit_state_pressed(),
				words.kit_state_focused()
			),
			crate::ui::kit::tab_bar(tab_set(State::Pressed, State::Focused, false), spot),
		),
	]
}

fn chrome(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	vec![
		specimen(
			words.kit_state_active(),
			sub_tabs(
				vec![
					SubTab::new(words.vault_filter_all(), "kit-subtab-all", true, || {}),
					SubTab::new(words.vault_filter_yours(), "kit-subtab-yours", false, || {}),
					SubTab::new(
						words.vault_filter_market(),
						"kit-subtab-market",
						false,
						|| {},
					),
				],
				spot,
				Surface::Vigil,
				words.sanctum_vault(),
			),
		),
		specimen(
			&format!(
				"{} · {} · {} · {} · {} · {}",
				words.kit_state_active(),
				words.kit_state_rest(),
				words.kit_state_pressed(),
				words.kit_state_focused(),
				words.kit_state_busy(),
				words.kit_state_disabled()
			),
			View()
				.class("flex-row flex-wrap gap-4 py-3")
				.child(Chip::new(words.studio_spirit(), true, spot).print())
				.child(Chip::new(words.studio_humanoid(), false, spot).print())
				.child(
					Chip::new(words.kit_state_pressed(), false, spot)
						.state(State::Pressed)
						.print(),
				)
				.child(
					Chip::new(words.kit_state_focused(), false, spot)
						.state(State::Focused)
						.print(),
				)
				.child(
					Chip::new(words.kit_state_busy(), false, spot)
						.state(State::Busy)
						.print(),
				)
				.child(
					Chip::new(words.studio_no_robe(), false, spot)
						.state(State::Disabled)
						.print(),
				),
		),
		specimen(
			words.sanctum_codex(),
			View()
				.class("w-full gap-2")
				.child(StatRow::new(words.studio_strength(), words.studio_stronger(120)).view())
				.child(StepRow::new("I", words.hunt_how_fire()).view())
				.child(rating_pips(
					words.sanctum_stat_reach(),
					3,
					4,
					spot,
					Surface::Vigil,
					seed_for("kit-rating"),
				)),
		),
	]
}

fn slips() -> Vec<Element> {
	let words = crate::app::messages();
	vec![
		specimen(
			words.kit_state_rest(),
			Slip::new(words.kit_sample_slip()).view(),
		),
		specimen(
			words.kit_state_entering(),
			Slip::new(words.kit_sample_slip())
				.state(SlipState::Entering)
				.view(),
		),
		specimen(
			words.kit_state_leaving(),
			Slip::new(words.kit_sample_slip())
				.state(SlipState::Leaving)
				.view(),
		),
		specimen(
			words.kit_state_pressed(),
			Slip::new(words.kit_sample_slip())
				.state(SlipState::Pressed)
				.view(),
		),
		specimen(
			words.kit_state_error(),
			Slip::new(words.kit_sample_error()).torn().view(),
		),
	]
}

fn stamps(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	vec![
		specimen(
			"IV · V · XII · XXVIII",
			View()
				.class("flex-row flex-wrap gap-4 items-center")
				.child(stamp("IV", spot, 3))
				.child(stamp("V", spot, 8))
				.child(stamp("XII", spot, 13))
				.child(stamp("XXVIII", spot, 28)),
		),
		specimen(
			&format!("1 · 2 · 3 · 4 · {}", words.kit_status_dot()),
			View()
				.class("flex-row flex-wrap gap-6 items-center")
				.child(class_mark(spot, 5))
				.child(status_dot(true, spot, 11))
				.child(status_dot(false, spot, 12))
				.child(pips(1, 21))
				.child(pips(2, 22))
				.child(pips(3, 23))
				.child(pips(4, 24)),
		),
	]
}

fn dials(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	vec![specimen(
		&format!("{} · {}", words.kit_state_under(), words.kit_state_ready()),
		View()
			.class("flex-row gap-8 items-start")
			.child(soul_dial(22.0, spot, 31))
			.child(soul_dial(40.0, spot, 32))
			.child(soul_dial(86.0, spot, 33)),
	)]
}

fn lamps(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	vec![specimen(
		&format!("{} · {}", words.kit_state_waxing(), words.kit_state_full()),
		View()
			.class("flex-row gap-6 items-center")
			.child(lamp(60.0, 0.62, spot, 41))
			.child(lamp(60.0, 1.0, spot, 42)),
	)]
}

fn meters() -> Vec<Element> {
	let words = crate::app::messages();
	vec![
		specimen(
			words.kit_state_draining(),
			meter(0.6, "60%", Some(words.kit_sample_resolve()), 200.0, 51),
		),
		specimen(
			words.kit_state_critical(),
			meter(0.1, "1/6", Some(words.kit_sample_resolve()), 200.0, 52),
		),
		specimen(words.kit_state_ward(), meter(0.1, "10%", None, 200.0, 53)),
	]
}

fn tallies(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	vec![specimen(
		words.kit_state_newest(),
		View()
			.class("gap-4")
			.child(
				View()
					.class("flex-row items-center gap-4")
					.child(tally(38, 8, spot, 61))
					.child(figure("38", Step::S4.size(), PAPER)),
			)
			.child(
				View()
					.class("flex-row items-center gap-4")
					.child(tally(40, 8, spot, 62))
					.child(figure("40", Step::S4.size(), PAPER)),
			)
			.child(
				View()
					.class("flex-row items-center gap-4")
					.child(tally(3, 8, spot, 63))
					.child(figure("3", Step::S4.size(), PAPER)),
			),
	)]
}

fn sheet_specimen() -> Element {
	let words = crate::app::messages();
	PaperSheet::new(
		71,
		vec![
			body(words.kit_sample_sheet(), Step::S4.size(), KEY),
			label(words.vault_release(), Step::S2.size(), KEY),
		],
	)
	.view(false)
}

fn on_paper_specimen(spot: theme::Rgb) -> Element {
	let words = crate::app::messages();
	let title = Nft::new(NftCollection::PeskyPenguins, 1).title();
	PaperSheet::new(
		72,
		vec![
			StatRow::new(words.studio_strength(), words.studio_stronger(120))
				.on_paper()
				.view(),
			Row::new(title)
				.status(words.kit_sample_status())
				.figure("1:47")
				.on_paper()
				.print(),
			Primary::new(words.kit_sample_primary(), spot)
				.on_paper()
				.print(),
			Secondary::new(words.vault_release())
				.destructive()
				.on_paper()
				.print(),
			Quiet::new(words.kit_sample_cancel()).on_paper().print(),
			Field::new(words.kit_sample_field(), "field-kit-paper")
				.value("  ")
				.on_paper()
				.state(FieldState::Error(words.kit_sample_field_error().to_owned()))
				.print(),
			Toggle::new(ToggleKind::Switch, words.kit_sample_switch(), true, spot)
				.on_paper()
				.print(),
			View()
				.class("flex-row items-center gap-4")
				.child(stamp_on("XII", spot, Surface::Paper, 73))
				.child(pips_on(3, Surface::Paper, 74)),
		],
	)
	.view(false)
}

fn fields() -> Vec<Element> {
	let words = crate::app::messages();
	let name = words.kit_sample_field();
	let value = words.kit_sample_field_value();
	vec![
		specimen(
			words.kit_state_empty(),
			Field::new(name, "field-kit-live")
				.placeholder(value)
				.on_change(|_| {}),
		),
		specimen(
			words.kit_state_focused(),
			Field::new(name, "field-kit-focused")
				.value(value)
				.state(FieldState::Focused)
				.print(),
		),
		specimen(
			words.kit_state_filled(),
			Field::new(name, "field-kit-filled")
				.value(value)
				.state(FieldState::Filled)
				.print(),
		),
		specimen(
			words.kit_state_error(),
			Field::new(name, "field-kit-error")
				.value("  ")
				.state(FieldState::Error(words.kit_sample_field_error().to_owned()))
				.print(),
		),
		specimen(
			words.kit_state_disabled(),
			Field::new(name, "field-kit-disabled")
				.value(value)
				.state(FieldState::Disabled)
				.print(),
		),
	]
}

fn toggles(spot: theme::Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	let kinds = [
		(ToggleKind::Switch, words.kit_sample_switch()),
		(ToggleKind::Checkbox, words.kit_sample_checkbox()),
		(ToggleKind::Radio, words.kit_sample_radio()),
	];
	let mut specimens = Vec::new();
	for (kind, name) in kinds {
		specimens.push(specimen(
			&format!("{} · {}", words.kit_state_on(), words.kit_state_off()),
			View()
				.class("w-full gap-1")
				.child(Toggle::new(kind, name, true, spot).on_press(|| {}))
				.child(Toggle::new(kind, name, false, spot).on_press(|| {})),
		));
		specimens.push(specimen(
			&format!(
				"{} · {} · {}",
				words.kit_state_pressed(),
				words.kit_state_focused(),
				words.kit_state_disabled()
			),
			View()
				.class("w-full gap-1")
				.child(
					Toggle::new(kind, name, false, spot)
						.state(State::Pressed)
						.print(),
				)
				.child(
					Toggle::new(kind, name, true, spot)
						.state(State::Focused)
						.print(),
				)
				.child(
					Toggle::new(kind, name, true, spot)
						.state(State::Disabled)
						.print(),
				),
		));
	}
	specimens
}
