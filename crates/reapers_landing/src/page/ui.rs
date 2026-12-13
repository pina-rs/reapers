//! The pieces every section is set with: the game's colours, its two kinds
//! of type, and the link into the game.
//!
//! The page is the game's funeral ledger at a larger size: bone on
//! blue-black ink, ruled with hairlines, names in Fraunces and everything
//! else in DM Sans. leptoskit has no utility for a typeface, a line height
//! or letter spacing, so `assets/app.css` sets those by element: headings in
//! Fraunces, paragraphs in DM Sans with room between their lines. Colours,
//! sizes and layout are leptoskit's own classes.

use leptoskit::native::Role;
use leptoskit::prelude::*;

/// Expands a named palette or layout token as a string literal so `concat!` can
/// assemble static Tailwind class lists at compile time without runtime
/// `format!`.
macro_rules! token {
	(INK) => {
		"#07080b"
	};
	(RAISED) => {
		"#0f1116"
	};
	(BONE) => {
		"#e9e4d4"
	};
	(ASH) => {
		"#8e897d"
	};
	(HAIRLINE) => {
		"#e9e4d42e"
	};
	(AMBER) => {
		"#ffb347"
	};
	(WOUND) => {
		"#d4553f"
	};
	(SOUL) => {
		"#ffc65a"
	};
	(COLUMN) => {
		"w-full max-w-[1120px] mx-auto px-6 md:px-10"
	};
}

/// Builds a static `"text-[<size>px] text-[<colour>]"` class list at compile
/// time from a pixel size and a `token!` palette name, with optional extra
/// classes appended.
macro_rules! text_class {
	($size:literal, $colour:ident) => {
		concat!(
			"text-[",
			$size,
			"px] text-[",
			$crate::page::ui::token!($colour),
			"]"
		)
	};
	($size:literal, $colour:ident, $extra:literal) => {
		concat!(
			"text-[",
			$size,
			"px] text-[",
			$crate::page::ui::token!($colour),
			"] ",
			$extra
		)
	};
}

pub(super) use text_class;
pub(super) use token;

/// The page: a blue-black, never a neutral one.
pub const INK: &str = token!(INK);
/// A surface raised off the page.
pub const RAISED: &str = token!(RAISED);
/// Text and rules.
pub const BONE: &str = token!(BONE);
/// Text that gives way to other text.
pub const ASH: &str = token!(ASH);
/// A rule that is barely there: bone at 18%.
pub const HAIRLINE: &str = token!(HAIRLINE);
/// A husk drawing breath: hold still.
pub const AMBER: &str = token!(AMBER);
/// A husk charging: swing.
pub const WOUND: &str = token!(WOUND);
/// A soul, and the light a sigil burns with.
pub const SOUL: &str = token!(SOUL);

/// The column every section's content keeps to.
pub const COLUMN: &str = token!(COLUMN);

/// A section of the page: a landmark named `name`, which in-page links
/// reach as `#id`.
pub fn section(id: &str, name: &str) -> Element {
	View()
		.role(Role::Region)
		.id(id)
		.aria_label(name)
		.class("relative w-full")
}

/// A section's title: the second level of the page's outline.
pub fn title(text: &str) -> Element {
	Heading(2, text).class(concat!(
		"text-[40px] md:text-[64px] font-normal text-[",
		token!(BONE),
		"]"
	))
}

/// A title inside a section.
pub fn subtitle(text: &str) -> Element {
	Heading(3, text).class(concat!(
		"text-[26px] md:text-[30px] font-normal text-[",
		token!(BONE),
		"]"
	))
}

/// A paragraph of running text, styled with a static Tailwind class list.
pub fn paragraph(text: &str, class: &str) -> Element {
	View().role(Role::Paragraph).class(class).child(Text(text))
}

/// Running text at the page's usual size.
pub fn prose(text: &str) -> Element {
	paragraph(text, text_class!(17, BONE))
}

/// Small capitals in the margin: what a group of things is.
pub fn label(text: &str, class: &str) -> Element {
	Text(text.to_ascii_uppercase()).class(class)
}

/// Small capitals in the margin, set in ash.
pub fn ash_label(text: &str) -> Element {
	label(
		text,
		concat!("text-[12px] font-semibold text-[", token!(ASH), "]"),
	)
}

/// How loud a link into the game is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
	/// Outlined in bone, the page's one call to act.
	Primary,
	/// Words alone.
	Quiet,
}

/// A link: to the game, or to a place on this page. External links open in a
/// new tab; in-page anchors stay on the page and work with the keyboard as any
/// link does.
pub fn link(text: &str, href: &str, weight: Weight) -> Element {
	let frame = match weight {
		Weight::Primary => {
			concat!(
				"min-h-[56px] px-6 justify-center items-center border border-[",
				token!(BONE),
				"b3] text-[",
				token!(BONE),
				"]"
			)
		}
		Weight::Quiet => {
			concat!(
				"min-h-[56px] min-w-[48px] px-3 justify-center items-center text-[",
				token!(ASH),
				"]"
			)
		}
	};
	let mut element = Pressable(text)
		.href(href)
		.class(frame)
		.child(Text(text).class("text-[16px] font-medium"));
	if !href.starts_with('#') {
		element = element.target(leptoskit::native::LinkTarget::NewTab);
	}
	element
}

/// A thin rule across the column.
pub fn rule() -> Element {
	View()
		.aria_hidden(true)
		.class(concat!("w-full h-[1px] bg-[", token!(HAIRLINE), "]"))
}
