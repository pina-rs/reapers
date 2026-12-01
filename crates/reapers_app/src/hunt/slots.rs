//! The marks on the weapon slots: what each holds, drawn in the same hand as
//! the rest of the interface, so a slot is found by its shape.

use leptoskit::prelude::*;
use reapers_rules::Archetype;
use reapers_rules::Arsenal;
use reapers_rules::Art;
use reapers_rules::ArtSkill;
use reapers_rules::WeaponKind;

use crate::theme::Rgb;
use crate::theme::seed_for;
use crate::theme::stroke;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;

/// The side of the box a mark is drawn in, in points.
const SIDE: f32 = 30.0;

/// A point of a mark, in its box.
type At = (f32, f32);

/// The strokes of what `slot` holds: lines, each through its points.
fn strokes(slot: usize, weapon: WeaponKind, art: Option<ArtSkill>) -> Vec<Vec<At>> {
	match Arsenal::archetype_of(slot) {
		Some(Archetype::Gun) => {
			vec![
				vec![(2.0, 9.0), (26.0, 8.0), (26.5, 13.0), (17.0, 13.5)],
				vec![(2.0, 9.0), (2.5, 13.0), (9.0, 13.5), (5.5, 25.0)],
				vec![(5.5, 25.0), (12.0, 26.0), (15.0, 14.0)],
				vec![(15.0, 18.5), (19.0, 18.0), (19.5, 13.5)],
			]
		}
		Some(Archetype::Blade) => {
			vec![
				vec![(27.0, 3.0), (11.0, 14.0), (15.0, 19.0), (27.0, 3.0)],
				vec![(9.0, 11.5), (18.0, 21.5)],
				vec![(12.5, 17.0), (4.5, 25.5), (2.5, 24.0), (6.5, 27.5)],
			]
		}
		Some(Archetype::Heavy) => heavy(weapon),
		Some(Archetype::Art) => art.map_or_else(Vec::new, |art| thrown(art.art)),
		None => Vec::new(),
	}
}

#[allow(clippy::too_many_lines, reason = "one table, weapon by weapon")]
fn heavy(weapon: WeaponKind) -> Vec<Vec<At>> {
	let pole = vec![(4.0, 28.0), (20.0, 5.0)];
	match weapon {
		WeaponKind::Scythe => {
			vec![
				vec![(8.0, 28.0), (17.0, 6.0)],
				vec![
					(17.0, 6.0),
					(8.0, 4.0),
					(1.5, 11.0),
					(9.0, 8.5),
					(16.0, 9.5),
				],
				vec![(11.0, 18.5), (14.5, 20.0)],
			]
		}
		WeaponKind::LanternPole => {
			vec![
				vec![(5.0, 28.0), (13.0, 4.0), (22.0, 6.0), (22.0, 11.0)],
				vec![
					(22.0, 11.0),
					(17.5, 15.0),
					(18.5, 23.0),
					(25.5, 23.0),
					(26.5, 15.0),
					(22.0, 11.0),
				],
				vec![(22.0, 16.0), (20.5, 20.0), (23.5, 20.0), (22.0, 16.0)],
			]
		}
		WeaponKind::BalanceFlail => {
			vec![
				vec![(15.0, 28.0), (15.0, 4.0)],
				vec![(4.0, 8.0), (26.0, 6.0)],
				vec![
					(4.0, 8.0),
					(1.5, 17.0),
					(4.5, 20.0),
					(7.5, 17.0),
					(4.0, 8.0),
				],
				vec![
					(26.0, 6.0),
					(22.5, 15.0),
					(25.5, 18.0),
					(28.5, 15.0),
					(26.0, 6.0),
				],
			]
		}
		WeaponKind::Spear => {
			vec![
				pole,
				vec![
					(20.0, 5.0),
					(17.5, 10.0),
					(27.0, 2.0),
					(23.0, 13.0),
					(20.0, 5.0),
				],
			]
		}
		WeaponKind::ChainWhip => {
			vec![
				vec![(3.0, 27.0), (8.0, 19.0)],
				vec![
					(8.0, 19.0),
					(14.0, 22.0),
					(19.0, 17.0),
					(12.0, 12.0),
					(15.0, 6.0),
					(23.0, 8.0),
					(27.0, 3.0),
				],
			]
		}
		WeaponKind::Bell => {
			vec![
				vec![
					(4.0, 23.0),
					(8.0, 18.0),
					(10.0, 8.0),
					(15.0, 5.0),
					(20.0, 8.0),
					(22.0, 18.0),
					(26.0, 23.0),
					(4.0, 23.0),
				],
				vec![(15.0, 23.0), (15.0, 28.0)],
				vec![(15.0, 5.0), (15.0, 1.5)],
			]
		}
		WeaponKind::Greatsword => {
			vec![
				vec![
					(27.0, 2.0),
					(9.0, 17.0),
					(13.0, 21.0),
					(27.0, 2.0),
					(27.0, 7.0),
				],
				vec![(5.0, 15.5), (14.5, 25.0)],
				vec![(10.5, 19.5), (3.0, 27.0)],
			]
		}
		WeaponKind::Axe => {
			vec![
				vec![(5.0, 28.0), (19.0, 3.0)],
				vec![
					(15.0, 10.0),
					(22.0, 14.0),
					(28.0, 10.5),
					(25.0, 3.0),
					(18.0, 5.0),
				],
			]
		}
	}
}

fn thrown(art: Art) -> Vec<Vec<At>> {
	match art {
		// A flame.
		Art::Cinder => {
			vec![
				vec![
					(15.0, 28.0),
					(6.0, 22.0),
					(8.0, 12.0),
					(12.0, 15.0),
					(14.0, 2.0),
					(21.0, 11.0),
					(23.0, 9.0),
					(25.0, 21.0),
					(15.0, 28.0),
				],
				vec![(15.0, 28.0), (12.0, 22.0), (15.5, 17.0), (18.0, 23.0)],
			]
		}
		// A star of ice.
		Art::Rime => {
			vec![
				vec![(15.0, 2.0), (15.0, 28.0)],
				vec![(4.0, 8.5), (26.0, 21.5)],
				vec![(26.0, 8.5), (4.0, 21.5)],
				vec![(11.5, 5.0), (15.0, 8.0), (18.5, 5.0)],
				vec![(11.5, 25.0), (15.0, 22.0), (18.5, 25.0)],
			]
		}
		// Three gusts, curling over.
		Art::Gale => {
			vec![
				vec![
					(2.0, 10.0),
					(18.0, 10.0),
					(22.0, 6.5),
					(18.5, 3.0),
					(16.0, 5.5),
				],
				vec![
					(2.0, 16.0),
					(24.0, 15.0),
					(28.0, 18.5),
					(25.0, 22.0),
					(22.0, 20.0),
				],
				vec![(4.0, 21.5), (14.0, 22.0), (17.0, 25.0), (13.5, 28.0)],
			]
		}
	}
}

/// The mark of what `slot` holds, in `ink`; a dashed ring where it holds
/// nothing.
pub fn mark(slot: usize, weapon: WeaponKind, art: Option<ArtSkill>, ink: Rgb) -> Element {
	let seed = seed_for("hunt-slot").wrapping_add(slot as u32 * 7);
	let drawn = strokes(slot, weapon, art);
	let plate = Plate::new(SIDE, SIDE);
	if drawn.is_empty() {
		let ring = Recipe::once(Mark::circle(SIDE / 2.0, SIDE / 2.0, 10.0), seed);
		return plate.dashed(&ring, ink, stroke::ICON, 3.0, 4.0).sized();
	}
	drawn
		.iter()
		.enumerate()
		.fold(plate, |plate, (index, points)| {
			let line = Recipe::once(Mark::path(points, false), seed.wrapping_add(index as u32));
			plate.stroke(&line, ink, stroke::ICON)
		})
		.sized()
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Every weapon and every art has a mark of its own, inside its box.
	#[test]
	fn every_weapon_has_a_mark_of_its_own_inside_its_box() {
		let heavy = (0..Arsenal::SLOTS)
			.find(|&slot| Arsenal::archetype_of(slot) == Some(Archetype::Heavy))
			.unwrap();
		let mut marks: Vec<Vec<Vec<At>>> = WeaponKind::ALL
			.iter()
			.map(|&weapon| strokes(heavy, weapon, None))
			.collect();
		marks.extend([Art::Cinder, Art::Rime, Art::Gale].map(thrown));
		marks.extend((0..2).map(|slot| strokes(slot, WeaponKind::Scythe, None)));
		for (index, mark) in marks.iter().enumerate() {
			assert!(
				mark.iter().flatten().count() > 3,
				"{index} is not a drawing"
			);
			assert!(!marks[..index].contains(mark), "{index} is another's mark");
			for &(x, y) in mark.iter().flatten() {
				assert!((1.0..=SIDE - 1.0).contains(&x) && (1.0..=SIDE - 1.0).contains(&y));
			}
		}
	}
}
