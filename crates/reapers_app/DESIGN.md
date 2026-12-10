---
name: Reapers
description: Second Ink, a two-plate relief print on a dark page, whose second ink is the bound reaper's own light.
colors:
  paper: "#ECE3CF"
  ash: "#A39C93"
  raised: "#454042"
  vigil: "#342F33"
  scrim: "#2B272C"
  key: "#16121A"
  wound: "#B92A20"
  chaff: "#F4CD50"
  lantern: "#F07428"
  verdigris: "#2FBD9F"
  cobalt: "#477FE4"
  wisp: "#A8F2D8"
  mauve: "#CDB2F6"
typography:
  display-s7:
    fontFamily: "Skribble Black"
    fontSize: "40px"
    lineHeight: "38px"
  display-s6:
    fontFamily: "Skribble Black"
    fontSize: "30px"
    lineHeight: "30px"
  display-s5:
    fontFamily: "Skribble Black"
    fontSize: "22px"
    lineHeight: "24px"
  text-s4:
    fontFamily: "Skribble Noto Sketch"
    fontSize: "1.0625rem"
    lineHeight: 1.294
  text-s3:
    fontFamily: "Skribble Noto Sketch"
    fontSize: "0.875rem"
    lineHeight: 1.357
  figures-s2:
    fontFamily: "Skribble Mono Gentle"
    fontSize: "12px"
    fontWeight: 700
    lineHeight: "16px"
  figures-s1:
    fontFamily: "Skribble Mono Gentle"
    fontSize: "11px"
    fontWeight: 700
    lineHeight: "14px"
    letterSpacing: "0.1em"
rounded:
  none: "0px"
spacing:
  s1: "4px"
  s2: "8px"
  s3: "12px"
  s4: "16px"
  margin: "20px"
  s6: "24px"
  s7: "32px"
  s8: "40px"
  column: "520px"
  target: "44px"
components:
  primary:
    backgroundColor: "{colors.lantern}"
    textColor: "{colors.key}"
    rounded: "{rounded.none}"
    height: "54px"
  secondary:
    backgroundColor: "transparent"
    textColor: "{colors.paper}"
    rounded: "{rounded.none}"
    height: "46px"
  quiet:
    backgroundColor: "transparent"
    textColor: "{colors.paper}"
    rounded: "{rounded.none}"
    height: "44px"
  slip:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.key}"
    rounded: "{rounded.none}"
  sheet:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.key}"
    rounded: "{rounded.none}"
  tab:
    backgroundColor: "transparent"
    textColor: "{colors.ash}"
    width: "78px"
    height: "56px"
---

# Design System: Reapers

## Overview

**Creative North Star: "Second Ink"**

The interface is a relief print pulled from two plates on a dark page. The first plate, key, prints every line and the words on paper; the second, the spot, is the bound reaper's own light, so a screen is printed in the colour of whoever the player swore to. Strokes are drawn by hand (Skribble's rough paths), seeded so every mark is always the same mark, and set slightly out of register where the print should feel pressed.

This document is the contract the code keeps. The section numbers (§) are the art bible's, which it condenses; the bible and its boards (`ui-sanctum.png`, `ui-hunt-*.png`, `ui-result.png`) live with the design work, outside the repository. Where the code departs from the bible, the departure is listed at the end, with why.

[PRODUCT.md](PRODUCT.md) owns product truth; [README](../../README.md), [gameplay](../../docs/gameplay.md) and [architecture](../../docs/architecture.md) own the rules and the build. Visual authority in code:

| Where | What it holds |
| --- | --- |
| [`src/theme.rs`](src/theme.rs) | Every colour, face, step of the type scale, space, stroke width and timing. The one place they are written; a contrast test holds the allowed pairs to §15.1. [`src/ink.rs`](src/ink.rs) only lends the hunt's marks their old names for the same tokens. |
| [`src/ui/ink.rs`](src/ui/ink.rs) | The strokes: `Mark` (what to draw), `Recipe` (a mark, a seed, one pass or two), `Plate` (a box of strokes, floods and fills). |
| [`src/ui/kit/`](src/ui/kit) | The kit (§8): buttons, rows, tabs, sub-tabs, chips, slips, the modal paper sheet, fields, toggles, stat/step rows, stage floor, and marks, with every state and both `Surface::Vigil` and `Surface::Paper` polarity. |
| [`src/dev/kit.rs`](src/dev/kit.rs) | `/kit`, debug builds only: every component in every state on vigil and paper, an interactive 6-class light switcher, and the strokes its build drew. |
| [`src/screens/`](src/screens), [`src/studio/`](src/studio), [`src/hunt/`](src/hunt), [`src/rift/`](src/rift) | Every screen, studio tab, hunt/rift surface, and dev bench built on the Second Ink kit. |

## Colours (§3)

Every neutral is key printed over paper at a coverage.

| Token | Hex | Coverage | Use |
| --- | --- | --- | --- |
| Paper | `#ECE3CF` | 0 | Slips, sheets, plates; words on every dark ground. |
| Ash | `#A39C93` | about .34 | Labels and asides on vigil and scrim; disabled words; marks. Never on paper. |
| Raised | `#454042` | .78 | Cards, rules, quiet words and muted rules on paper, disabled labels on paper. |
| Vigil | `#342F33` | .86 | The page. Every screen is printed on it. |
| Scrim | `#2B272C` | .90 | Wells, a disabled primary's ground (5.41:1 with Ash), pressed row ground, disabled dial fill. |
| Key | `#16121A` | 1 | Every line; words on paper and on a light. |
| Wound | `#B92A20` | — | Loss and error only. Words only on paper; on a dark ground only as a mark (a strike, a tear, a cross) beside paper words. |

Before an oath is taken, `UNBOUND` is `PAPER`, so nothing borrows a light not yet sworn.

The spot is the **bound reaper's own light** and nothing else's: one colour per class, chosen by `theme::light`, and a screen prints in it only where the reaper's own light is meant (its marks, its stamp, its flood, its tally's newest stroke). A screen never invents an accent, never prints a second light beside the bound reaper's, and never prints the spot on paper. The only exception is a screen that shows several reapers at once (the roster), where each card prints in its own light and names it. **Wound is only for loss and error** — a strike, a tear, a disabled loss, a refusal — never for decoration, never for a selected state, and never as words on a dark ground.

**The six lights** (§3.2), one per class, from `theme::light`:

| Class | Light | Hex |
| --- | --- | --- |
| Harvester | Chaff | `#F4CD50` |
| Ferryman | Lantern | `#F07428` |
| Weigher | Verdigris | `#2FBD9F` |
| Chooser | Cobalt | `#477FE4` |
| Hollow | Wisp | `#A8F2D8` |
| Mourner | Mauve | `#CDB2F6` |

**The Borrowed Light Rule.** A screen prints in one spot: the bound reaper's (`ui::light`). Before the oath it is paper (`UNBOUND`), so nothing borrows a light not yet sworn. Only a screen that shows several reapers at once (the roster) prints several lights, each named. The kit page prints in the Ferryman's lantern until a reaper is bound, so a flood is never paper on paper.

**Contrast** (§15.1, held by `theme::tests::every_allowed_pair_holds_its_contrast` and `the_forbidden_pairs_fail`):

| Pair | Ratio | Allowed |
| --- | --- | --- |
| Paper on vigil, raised, scrim, key | 10.28, 7.97, 11.51, 14.49 | All text |
| Key on paper | 14.49 | All text |
| Ash on vigil, scrim, key | 4.83, 5.41, 6.81 | All text |
| Ash on raised | 3.75 | Display s5 and up, and marks |
| Wound on paper | 4.82 | Text |
| Key on a light | 4.78 (cobalt) to 14.40 (wisp) | All text |
| A light on vigil | 3.39 (cobalt) to 10.22 (wisp) | Display s5 and up only |
| Wound on any dark ground; ash on paper; a light on paper | under 4.5 | Never text |

## Type (§7)

Three faces, each with one weight; nothing is made bold. They are set with `font-[var(--display)]`, `font-[var(--text)]` and `font-[var(--figures)]` (`theme::Face`); the faces are declared once in `leptoskit.toml`'s `[theme.fonts]` tables, and every build writes the web's `@font-face` rules and the native hosts' `fonts.json` from them. The web shell keeps their fallback chains in `assets/app.css` and preloads the files. The faces are OFL 1.1 ([`assets/fonts/CREDITS.md`](../../assets/fonts/CREDITS.md)).

| Face | Family | For |
| --- | --- | --- |
| Display | Skribble Black | Names, stamps and chops, the one primary action per screen, the dial's words, stamped figures. Nothing else. |
| Text | Skribble Noto Sketch | Sentences, secondary and quiet buttons, notices, errors. |
| Figures | Skribble Mono Gentle | Every number, and every uppercase label (tracked 0.1 em on the web; the face is monospaced everywhere). |

| Step | Size / leading | Face | For |
| --- | --- | --- | --- |
| s7 | 40 / 38 | Display | Names, result tallies |
| s6 | 30 / 30 | Display | The primary action |
| s5 | 22 / 24 | Display | Dial words, sheet titles; the smallest the spot may carry |
| s4 | 17 / 22 | Text, Figures | Secondary buttons, lead sentences, a row's name |
| s3 | 14 / 19 | Text, Figures | Sentences, the SOL balance, notices |
| s2 | 12 / 16 | Figures | Captions, field labels, the hunt's smallest |
| s1 | 11 / 14 | Figures | Labels; the smallest anywhere, never in the hunt |

- **Fitted Display.** A name is set at its step and shrunk a point at a time until it takes no more than two lines, never under s5 (`theme::fit_display`). A button's label keeps to one line (`fit_display_line`). The widths come from Skribble Black's own advances.
- **Text size.** Sentences are sized in rem and grow with the reader's text size up to 200%. Display, Figures and labels are in points and hold their size (see the departures).

## Ink: how a stroke is drawn

- Every stroke is a `Recipe`: a `Mark` (a line, frame, circle, arc, path, hatch, halftone, waxing disc), a seed, and one pass or two. Two passes for outlines that carry state, one for rules and ticks; never three.
- `leptoskit_skribble::rough` turns a recipe into a rough path. The path is generated once and kept for the life of the game: the same recipe always draws the same stroke, and a screen built again draws none. `ui::ink::drawn()` counts strokes generated and `asked()` counts strokes asked for; `tests/screens.rs` (`a_screen_built_again_draws_no_new_ink`) fails if a second build generates one, and `/kit` prints both counts.
- Seeds come from the words a mark belongs to (`theme::seed_for`) or a fixed number, so a mark is the same mark on every device and every build.
- Ink moves by transform only. Nothing is redrawn to animate; boil (the one redraw the bible allows) is not built.
- A `Plate` lays strokes over its box (`over()`) or takes their size (`sized()`). `Ink::Current` paints in the element's text colour, which is how a press reveals a layer (`active:text-[…]`) without a second stroke.

| Stroke | Width (pt) |
| --- | --- |
| Primary frame | 2.4 |
| Emphasis: active tab underline, focused field, pressed link, wound strike, stamp ring | 2.2 |
| Slip, secondary, field outline | 1.8 |
| Toggles, icons | 1.7 |
| Card, tally, tab rule, class mark | 1.6 |
| Meter | 1.5 |
| Divider | 1.4 |
| Link underline at rest | 1.2 |

## Layout and spacing (§9)

- Every rebuilt screen is the vigil page, with content inside 20 pt side margins and a column no wider than 520 pt (`ui::kit::measure`). Plates are drawn to the measure, so a rule is as long as it is shown.
- Spacing is the 4 pt grid in `theme::space`, and nothing is spaced off it:

| Token | Points | Use |
| --- | --- | --- |
| `space::S1` | 4 | A mark and its word |
| `space::S2` | 8 | A label and what it labels |
| `space::S3` | 12 | Lines of one group |
| `space::S4` | 16 | One group and the next |
| `space::S5` / `MARGIN` | 20 | A screen's side margins |
| `space::S6` | 24 | One section and the next |
| `space::S7` | 32 | Around the primary |
| `space::S8` | 40 | A screen's head and its body |
| `space::COLUMN` | 520 | The widest a content column's interior measure grows |
| `space::COLUMN_OUTER` | 560 | Column container width including `2 * MARGIN` padding |
| `space::TARGET` | 44 | The smallest touch target |
| `space::PRIMARY` | 54 | The primary button's height |
| `space::SECONDARY` | 46 | A secondary button's height |
| `space::TAB_WIDTH`, `TAB_HEIGHT` | 78 × 56 | A tab's target |
| `space::REGISTER` | 3 | How far the spot plate sits out of register |
| `space::LAMP_RADIUS` | 132 | The sanctum's lamp disc on a phone |

- One primary action per screen, at most.
- Safe areas: the top of a screen pads with `pt-safe-offset-*`, the tab bar with `pb-safe`.

### The hunt

A fight keeps its words and controls in two bands and leaves the rest of the screen to the room, the husk and the hand ([`src/hunt/layout.rs`](src/hunt/layout.rs): `HAND`, `HUSK`, `EDGE`; §10.1).

- **Top** ([`hud.rs`](src/hunt/hud.rs)): one paper slip (leave, the husk's name, the clock, its ward, the reaper's resolve), and under it one words slip. There is one line at a time and nowhere else to say anything; `hud::line` is the order of what is most pressing.
- **Foot** ([`controls.rs`](src/hunt/controls.rs)): ORB, the weapons, FIRE, in one row. FIRE carries its own readout. Weapons are drawn marks ([`slots.rs`](src/hunt/slots.rs)) in 44 pt squares; one press draws any of them.
- **Room** ([`room.rs`](src/hunt/room.rs)): with no camera picture, the drawn room of §10.5, and the level guide over it while the phone finds its bearings.
- The screen tests hold every frame of a fight to that layout on four phones. A new word or control goes in one of the two bands.

## Elevation and shape

Flat. There are no shadows, no blur, no rounded corners and no gradients. Depth is the print's: a plate out of register (the primary's spot sits 3 pt down and right of its key frame), paper laid on the page, a deckled edge, a hatch. The 3D stage and the hunt keep their real light and shadow; this is the interface only.

## Components (§8)

Every control prints each state it can be in and supports both `Surface::Vigil` (default) and `Surface::Paper` (`.on_paper()`) polarity so words, rules, and crop marks hold WCAG AA contrast on both grounds. `kit::State` names the states: **Rest** (the only state that takes a press), **Pressed**, **Focused**, **Busy** (takes no press, says `aria-busy`) and **Disabled**. Every press calls `platform::tap()` before its action. A control is built once, with `on_press` for a live one and `print` for a state held on `/kit` (a slip's words alone are `Slip::view`).

### Buttons

**Primary** (`kit::Primary`). The one primary action on a screen, at most: 54 tall (80 when stacked with a detail line), the full measure. A spot flood 3 pt out of register under a key frame of 2.4, a key hatch on the lower 10 pt (the lip), the label in Display fitted to one line from s6, and a detail in Figures s2 with a drawn arrow ("2 nearby →"). States: **Rest** (the flood out of register), **Pressed** (the flood and label come into register over 120 ms), **Focused** (crop marks 5 pt outside corners), **Busy** (`aria-busy`, no second press, the lip held dark in register) and **Disabled** (a scrim ground — 5.41:1 for ash — under a key hatch, an ash label, and the reason in words beneath it). Under reduced motion it rests in register and a press darkens the lip.

```rust
Primary::new(words.sanctum_go_hunting(), light)
    .detail(words.sanctum_nearby(count))
    .test_id("sanctum-hunt")
    .on_press(|| open(Hunt { sighting }))
```

**Secondary** (`kit::Secondary`). 46 tall, a rough outline of 1.8 (`PAPER` on vigil, `KEY` on paper), the label in Text s4, a figure or a drawn arrow at the right edge. States: **Rest**, **Pressed** (a 22% hatch inside so labels stay legible), **Focused** (crop marks), **Busy** (the hatch held, no second press) and **Disabled** (a dashed muted outline, 5 on and 5 off). As a destructive action (`.destructive()`) a wound strike of 2.2 runs under the words, and the words say what is lost; a sheet confirms it.

```rust
Secondary::new(words.vault_release())
    .destructive()
    .test_id("vault-release")
    .on_press(|| open(Route::Vault))
```

**Quiet** (`kit::Quiet`). A text link: Text s3 with an underline of 1.2 at rest, thickening to 2.2 while pressed. At least 44 × 44 pt. States: **Rest**, **Pressed**, **Focused** (crop marks), **Busy** and **Disabled** (muted words, no underline). Use it for the lesser of two choices, never for the only way off a screen.

```rust
Quiet::new(words.sanctum_colophon())
    .state(State::Rest)
    .test_id("sanctum-colophon")
    .on_press(|| open(Route::Colophon))
```

**BackButton** (`kit::BackButton`). Hand-drawn left arrow with optional Figures s2 label in a ≥ 44 × 44 pt target, shifting −2 pt on press (disabled under reduced motion). Defaults to `test_id("ledger-back")` and `.back_or_home()`.

**Chip** (`kit::Chip`). Flat option or compact action button (0 px radius, ≥ 44 × 44 pt): toggle chips carry `aria-pressed`, action chips (`.action()`) omit it. Chosen chips flood in the spot with a two-pass key frame and key Figures s2 text (≥ 4.78:1 across all six lights); unchosen chips draw an ash rough frame (4.83:1 on vigil), pressed/busy chips add a 22% hatch, and disabled chips draw a dashed frame.

### Surfaces

**Row** (`kit::Row`). One line of a ledger, at least 56 tall: optional `.leading(mark)`, a name in Text s4, an optional status label in Figures s2 under it, a figure in Figures s3 at the right, and a drawn arrow or `.disclosure(open)` (`aria-expanded`) toggle, over a `divider_on`. States: **Rest**, **Pressed** (scrim ground on vigil, 14% key on paper), **Focused** (crop marks), **Busy** (`aria-busy`, printed pressed) and **Disabled** (muted words, no arrow).

```rust
Row::new(words.roster_title())
    .figure(words.sanctum_roster(count))
    .test_id("sanctum-roster")
    .on_press(|| open(Route::Roster))
```

**Tabs** (`kit::app_tabs`, `kit::tab_bar`, `kit::Tab`, `kit::TabIcon`). Persistent five-tab navigation across Sanctum, Vault, Armory, Codex, and Rifts: responsive targets (`min-w-[44px] max-w-[78px] flex-1` × 56) under a raised rule so narrow 320–360 pt phones never overflow. Icons are two passes of 1.7. States: **Inactive** (ash icon and label), **Active** (paper icon and label, a spot hachure inside the icon, a centred spot underline 28 pt long at 2.2, `aria-current="page"`), **Pressed** (the hachure prints at once) and **Focused** (inset crop marks via `[role="navigation"] button:focus-visible`). The bar carries `role="navigation"` and a localized accessible name.

**Sub-tabs** (`kit::sub_tabs`, `kit::SubTab`). In-page WAI-ARIA `role="tablist"` / `role="tab"` (`aria-selected`) strip for Vault filters, Armory categories, and Studio sections: neutral ink labels (≥ 44 pt tall), a 2.2 pt active underline (spot on vigil, key on paper), inset crop marks on focus, and a rough divider underneath.

**SectionHeading, StatRow, StepRow, LoadingNotice, ErrorPage** (`kit`). Semantic `<h2>` section headings over rough dividers, ruled key-value stat rows (with `.address()` wrapping for long Solana addresses), numbered instruction steps, and calm vigil loading/error states.

**Slip** (`kit::Slip`). A notice on paper: key words in Text s3 inside a key frame of 1.8, two passes, turned up to 2° either way by its seed (capped to 300 pt wide, or held square at full column width via `.full_width()`). States: **Rest** (rises 8 pt over 333 ms), **Entering**, **Leaving** and **Pressed** (a 22% key hatch when interactive). `.torn()` tears its left edge in wound and marks non-interactive error slips with `role="alert"`.

```rust
Slip::new(words.sanctum_sighted_banner(&title))
    .test_id("sanctum-sighted-banner")
    .on_press(move || open(Hunt { sighting }))
```

**Sheet** (`kit::PaperSheet`). Full opaque cream paper risen from the foot of the screen (`.bg-[#ece3cf]`, `max-h-[78vh]` internal `ScrollView` when presented as a modal overlay, capped to the 520 pt measure via `COLUMN_OUTER`): a full-width deckled top cut by its seed, a key handle 36 × 3, an optional semantic `.title(...)`, key words, and **nothing dimmed behind it**. `.overlay(on_dismiss)` presents inside a native `Modal(true)` (`<dialog>` with a transparent `::backdrop`), giving focus trapping, Escape/Android Back dismissal, and inert background without breaking the flat un-dimmed print.

```rust
PaperSheet::new(seed_for("vault-sheet"), vec![
    body(words.vault_stand_in(), Step::S3.size(), KEY),
    Secondary::new(words.common_dismiss()).on_paper().on_press(|| close()),
])
.title(title)
.overlay(move || close())
```

**Field** (`kit::Field`). A text input on vigil or paper: a rough outline of 1.8 under a Figures s2 label, the words in Text s4 (`1.0625rem` / `1.294`), with `.autocomplete(...)` and `.read_only()` support. States (`kit::FieldState`): **Empty**, **Focused** (crop marks via `div:has(> input:not([type="range"]):focus-visible)` in `assets/app.css`), **Filled**, **Error** (a torn wound underline, a live `role="alert"` reason beside a drawn wound cross — in paper on vigil, wound on paper — plus `aria-invalid` and `aria-description`), and **Disabled** (dashed muted).

**Toggle** (`kit::Toggle`, `kit::ToggleKind`). A switch, checkbox or radio drawn at 1.7 with optional `.help(...)` copy, "On" or "Off" in Figures s1 beside the mark, and a target at least 44 pt tall. States: **On** (spot hachure on vigil, key hachure on paper; filled knob/tick/dot), **Off** (muted outline and hollow switch knob at `(4, 4)`), **Pressed**, **Focused**, **Busy** (`aria-busy`), and **Disabled** (dashed outline preserving checked/unchecked geometry). Carries its ARIA role (`switch`, `checkbox`, `radio`) and `aria-checked`.

### Marks

Marks are drawn, not typed: every one takes its seed and prints in a token's colour. They are re-exported from `kit`, and `/kit` prints each across all six class lights.

- **`divider(seed)` / `divider_on(surface, seed)`** — a raised rule of 1.4 with a slight bow, drawn at the measure.
- **`stage_floor(seed)`** — the shared key floor stroke and hatched cast shadow placed beneath 3D reapers on Sanctum, Oath, Armory, and Studio.
- **`class_mark(spot, seed)`** — the class's registration mark: a spot circle of r 6 crossed by an 18 pt hair.
- **`status_dot(active, spot, seed)`** — unified 14 × 14 status mark: solid spot disc inside a key ring when active, bare ash ring (4.83:1 on vigil) when inactive.
- **`stamp(numeral, spot, seed)` / `stamp_on(...)`** — the 72 × 72 level chop: a spot ring of 2.2 in two passes, turned −6° to −9° by its seed, "Level" and the Roman numeral fitted for every level `1..=30` (including `"XXVIII"`), switching to neutral ink if a wide numeral drops below s5 so Cobalt always holds contrast. Lands from 1.15× over 166 ms.
- **`tally(count, gates, spot, seed)`** — gates of five paper strokes at 1.6, the newest in the spot at 2.2, at most `gates` gates drawn (`TALLY_GATE = 29.0`); the figure beside it says the whole count.
- **`pips(count, seed)` / `pips_on(...)` / `rating_pips(...)`** — 1 to 4 registration marks beside a name (no rarity colour), plus `role="meter"` rating rows pairing pips (spot filled, ash unfilled on vigil) with numeric values (`"3 / 4"`).
- **`lamp(radius, fraction, spot, seed)`** — experience to the next level as a disc: the earned part solid spot, the rest a spot halftone, in a rough two-pass ring at R + 3; full, the ring doubles.
- **`soul_dial(soul, spot, seed)`** — a key ring of 7.5 under a 4 pt spot arc (closed full circle at 100%), with a paper notch at 40 (an orb's cost). Under 40 the arc is ash and the dial says what it needs at s2 (12 pt, the hunt's floor); `role="meter"`.
- **`meter(fraction, figure, warning, width, seed)` / `meter_with(...)`** — a paper strip in a key outline of 1.5, what remains hatched in key at 60°, the figure beside it, with explicit `accessibility_label`. A loss under 15% strikes the figure in wound and says so at s2 beside a wound cross; a husk's ward is never struck.
- **`arrow(colour, seed)` / `back_arrow(colour, seed)` / `disclosure_mark(open, colour, seed)`** — drawn navigation and disclosure marks at 1.7.
- **`crop_marks()` / `crop_marks_on(surface)`** — 2 pt wide and 6 long, 5 pt outside each corner (paper on vigil, key on paper). A live control gets the same marks from `assets/app.css` (`:focus-visible`, switching `--focus-ink` automatically inside `.bg-[#ece3cf]` paper sheets and slips).

**`kit::measure()`** is the reactive column width in points (the screen less its margins, never over 520); **`kit::steady()`** is the reactive reduced-motion setting.

## The sanctum (§9)

The screen a player comes home to, built on the kit to the board `ui-sanctum.png`:

1. **The stage** takes the top 46% on tall phones (`44vh` on compact portrait phones, scrolling with the page on short landscape viewports), keeping the reaper well above 340 pt on a standard phone while showing what is loose above the fold. Behind the reaper, the lamp disc in the spot (up to r 132 on a phone), a little right of centre and a little above it, waxing with the experience to the next level. Under its feet `stage_floor` draws a key floor stroke and a cast shadow hatched in key. Nothing is printed over the model.
2. **The stage's top right corner:** the SOL balance in Figures s3, as §9 and the board print it. Nothing else is printed on the stage, so the rest of it still turns the reaper under a finger.
3. **Who it is**, under the floor: the class mark and class with its spot light name (`HOLLOW · WISP`), the name in fitted Display `<h1>` from s7 beside the level stamp, and "214/400 XP to V · the lamp is waxing" in Figures s2 ash.
4. **Taken:** the tally of the codex, with the whole count beside it.
5. **Loose in the veil**, with "2 / 3": up to three husk ghosts at 48 pt (a press hunts one once it has surfaced; until then it shows its countdown), a sentence naming them (beside one ghost, under several), and a dashed ash ring with a plus for the next empty place, which opens the vault.
6. **The rows** at the foot of the page, each a ledger row: the studio, the roster with a figure of "1 reaper" or "N reapers", a practice hunt, the colophon, and the simnet ledger in a simnet build.
7. **The primary**, "Go hunting", with how many husks are near. It hunts the first; with none near it sends the reaper after a stray, so the way out is never shut.
8. **The tab bar**, with the sanctum active — carried continuously across Vault, Armory, Codex, and Rifts.

Below the stage the page scrolls when it must; the primary and the tab bar stay where the hand finds them.

## Motion (§13) and reduced motion (§14)

| Motion | As built |
| --- | --- |
| A press | The snap: a 120 ms ease-out transform |
| A slip or sheet rising | 8 pt (a sheet 120 pt) over 333 ms, ease-out |
| A stamp landing | From 1.15 times its size over 166 ms |
| Springs | `theme::motion`: snap, arm, settle, carry, for what follows a finger or the world |

Nothing idles on the interface: the lamp, the marks and the page are still; only the reaper on its stage breathes.

**Reduced motion** (`kit::steady`, from `platform::reduced_motion`): nothing slides, rises or scales.

- The primary prints in register; a press darkens its lip instead.
- Stamps, slips and sheets appear in place.
- On the web, `assets/app.css` holds every transition/animation duration and delay to zero under `prefers-reduced-motion`, and `platform::reduced_motion()` listens reactively to `matchMedia` changes.
- The native shells do not report the setting yet, so a native player sees full motion; that is the bible's stated dependency.

## Accessibility (§15)

- Contrast: the table above, tested across both Vigil and Paper surfaces.
- Targets: at least 44 pt everywhere (tested in `kit::tests`), responsive tabs 44–78 × 56.
- Text: at least 11 pt (enforced by a floor clamp in `ui::text`), 12 pt in hunts/rifts; sentences grow to 200%.
- State is never colour alone: rings are shapes, wound is a strike plus words, toggles say "On" and "Off", ratings show numeric counts beside pips, and lights are named wherever shown.
- Roles: buttons and links are `Pressable`s with their words as their names; the dial, meters and ratings are `meter`s with values; toggles carry their role and `aria-checked`; the tab bar is `navigation` with `aria-current="page"`; in-page tab strips are `tablist`/`tab` (`aria-selected`); sheets use native `Modal(true)` (`<dialog>`) with focus trapping and Escape dismissal; notices use `role="status"` and errors use `role="alert"`; screen titles are `<h1>` and section titles are `<h2>`.

## Departures from the bible

| Departure | Why |
| --- | --- |
| The kit draws with `leptoskit_skribble::rough` and its own cache, not leptoskit_skribble's `Wired*` components. | Those regenerate their strokes on every build; the bible wants a mark drawn once and kept. |
| Labels are tracked at 0.1 em on the web only. | Tailwind's widest tracking is web-only at the pinned leptoskit; Figures is monospaced, so a native label still holds its shape without it. |
| Display, Figures and labels are in points and do not grow with the text size. | Sentences carry the reading; Display is fitted to its box, and the HUD's 130% cap needs per-step scaling leptoskit does not offer yet. |
| A pressed primary's label moves 3 pt with its flood, not 1.5. | The label rides on the flood's layer; splitting it would draw the plate twice. |
| The busy lip is held dark, not stepped. | leptoskit has no `steps()` timing or keyframes. |
| Rises are smooth eases over their duration, not 4 held steps on twos. | The same: no stepped timing. |
| Slips and sheets leave by a cut. | leptoskit has no exit transition. |
| A sheet cannot be dragged and has no settle. | leptoskit has no drag gesture a sheet can follow. |
| The soul dial's arc does not animate. | It is kept to whole hundredths so a dial draws at most a hundred arcs. |
| Focus marks are drawn on the web only. | leptoskit has no focus variant; native focus is the platform's. |
| The sheet's deckle is a plain polygon. | A filled rough shape would cost a stroke per sheet. |
| The lamp line counts XP ("214/400 XP to V"), not soul. | Soul is the hunt's orb energy (the dial); the lamp is the level. |
| The ghosts are the vault's portrait plates, not the ghost wash (§3.6). | The wash needs the portraits rebuilt without their ground by the art build, which this work does not touch. |
| The reaper stands about 270 pt tall on a 439 pt stage, not about 400. | The stage camera (`render/camera.rs`) is shared with the oath and the armory; framing it closer is the 3D look's own change (the bible's appendix A). |
| Studio, roster, practice, colophon and the simnet ledger are rows under the fold. | The board leaves room only for the primary and the tab bar above them; a phone scrolls the page for the rest. |
| No sound or haptic was added for the stamp. | Sounds and haptics are not changed by the interface work. |

## Do's and don'ts

### Do

- Take every colour, size, space, stroke and timing from `theme`, and every control from the kit.
- Give every control each state it can be in, and print a new one on `/kit`.
- Seed every stroke, so it is drawn once and kept; check `/kit`'s counts after adding marks.
- Put every word a player reads in `locales/en.arb`, plurals included.
- Keep one primary per screen, and the spot to the bound reaper's light.
- Use a `Row` or a `Secondary` for every destination that is not the screen's one primary.
- Keep every target at least 44 pt tall, and every sentence in rem so it grows.
- Look at the result at a phone's size, with reduced motion and at 200% text.

### Don't

- Don't print words in wound, ash or a light where §15.1 forbids it.
- Don't print the spot on paper, in a second light beside the bound reaper's, or as decoration.
- Don't use wound for anything but a loss, an error or a refusal, and never as words on a dark ground.
- Don't round a corner, cast a shadow, blur or add a gradient.
- Don't redraw a stroke to animate it; move it by transform.
- Don't print over the reaper on its stage.
- Don't add a second primary, a second tab bar, or a new colour the palette does not hold.
- Don't add a per-scene environment map for a stage; the Seeker's GPU is fragile (`docs/environment.md`).
