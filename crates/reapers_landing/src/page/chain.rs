//! Built on Solana: what happens to a husk's NFT, as four ruled entries in
//! the ledger, and an honest line on where that stands.

use leptoskit::native::Role;
use leptoskit::native::vector::Point;
use leptoskit::prelude::*;

use super::art::colour;
use super::ui::BONE;
use super::ui::paragraph;
use super::ui::prose;
use super::ui::section;
use super::ui::text_class;
use super::ui::title;
use super::ui::token;
use crate::l10n::En;
use crate::l10n::Messages as _;

const ENTRY_CLASS: &str = concat!(
	"w-full flex-row flex-wrap md:flex-nowrap items-center gap-x-4 gap-y-1 py-5 \
	 border-b border-[",
	token!(HAIRLINE),
	"]"
);
const DIAMOND_CLASS: &str = concat!("w-2 h-2 rotate-45 bg-[", token!(SOUL), "]");
const STEP_CLASS: &str = concat!(
	"min-w-[130px] md:w-[150px] text-[26px] md:text-[30px] font-normal text-[",
	token!(BONE),
	"]"
);
const DETAIL_CLASS: &str = concat!(
	"w-full md:w-auto md:shrink pl-6 md:pl-0 text-[16px] text-[",
	token!(ASH),
	"]"
);

/// The dotted leader a ledger runs from a name to its figure.
fn leader() -> Element {
	let dots = Stroke::new(colour(BONE, 0x55), 1.0)
		.expect("a positive width")
		.round()
		.dashes(&[0.1, 6.0], 0.0)
		.expect("positive dashes");
	let line = PathData::line(Point::new(0.0, 1.0), Point::new(100.0, 1.0)).expect("a line");
	Vector(ViewBox::new(0.0, 0.0, 100.0, 2.0).expect("a positive size"))
		.aria_hidden(true)
		.scaling(VectorScaling::Stretch)
		.path(VectorPath::new(line).stroke(dots))
		.class("hidden md:flex flex-1 min-w-[24px] h-[2px] mx-4")
}

/// One entry: a diamond, what happened to the NFT, and how.
fn entry(step: &str, detail: &str) -> Element {
	View()
		.role(Role::ListItem)
		.class(ENTRY_CLASS)
		.child(View().aria_hidden(true).class(DIAMOND_CLASS))
		.child(Heading(3, step).class(STEP_CLASS))
		.child(leader())
		.child(Text(detail).class(DETAIL_CLASS))
}

/// The dead stay dead.
pub fn chain() -> Element {
	let words = &En;
	let entries = View()
		.role(Role::List)
		.class(concat!("w-full border-t border-[", token!(HAIRLINE), "]"))
		.child(entry(
			words.solana_released(),
			words.solana_released_detail(),
		))
		.child(entry(words.solana_hunted(), words.solana_hunted_detail()))
		.child(entry(words.solana_signed(), words.solana_signed_detail()))
		.child(entry(words.solana_burned(), words.solana_burned_detail()));
	section("solana", words.solana_title()).child(
		View()
			.class(concat!(
				token!(COLUMN),
				" py-20 md:py-28 gap-12 md:flex-row md:gap-16 md:items-start"
			))
			.child(
				View()
					.class("w-full md:w-[42%] gap-6")
					.child(title(words.solana_title()))
					.child(prose(words.solana_intro())),
			)
			.child(
				View()
					.class("w-full md:flex-1 gap-8 md:pt-3")
					.child(entries)
					.child(paragraph(words.solana_status(), text_class!(15, ASH))),
			),
	)
}
