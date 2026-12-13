//! Moments in time, as the rules are handed them.
//!
//! The rules read no clock. Whoever calls them says what time it is, as a
//! [`Timestamp`], and that is the only time there is.

use core::fmt;
use core::time::Duration;

use serde::Deserialize;
use serde::Deserializer;
use serde::Serialize;
use serde::Serializer;

use crate::error::FormatError;

/// A moment, in microseconds since 1970 began in UTC.
///
/// Saves write it as ISO 8601 text, as they always have:
/// `2026-10-01T12:00:00.000Z`, with three more digits when there are
/// microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Timestamp {
	micros: i64,
}

const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;

impl Timestamp {
	/// The moment `micros` microseconds after 1970 began.
	pub const fn from_micros(micros: i64) -> Self {
		Self { micros }
	}

	/// The moment `millis` milliseconds after 1970 began.
	pub const fn from_millis(millis: i64) -> Self {
		Self {
			micros: millis.saturating_mul(1000),
		}
	}

	/// The moment `seconds` seconds after 1970 began.
	pub const fn from_unix_seconds(seconds: i64) -> Self {
		Self {
			micros: seconds.saturating_mul(MICROS_PER_SECOND),
		}
	}

	/// A moment on the calendar, in UTC. Out-of-range parts roll over into
	/// the next: month 13 is January of the year after.
	pub fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> Self {
		let (year, month) = (
			year + (month - 1).div_euclid(12),
			(month - 1).rem_euclid(12) + 1,
		);
		let days = days_from_civil(year, month, 1) + day - 1;
		let seconds = ((days * 24 + hour) * 60 + minute) * 60 + second;

		Self::from_unix_seconds(seconds)
	}

	/// Microseconds since 1970 began.
	pub const fn micros(self) -> i64 {
		self.micros
	}

	/// Milliseconds since 1970 began, rounded toward zero.
	pub const fn millis(self) -> i64 {
		self.micros / 1000
	}

	/// Whole seconds since 1970 began, rounded toward zero: what a receipt
	/// records.
	pub const fn unix_seconds(self) -> i64 {
		self.millis() / 1000
	}

	/// This moment `seconds` later.
	#[must_use]
	pub const fn plus_seconds(self, seconds: i64) -> Self {
		Self {
			micros: self
				.micros
				.saturating_add(seconds.saturating_mul(MICROS_PER_SECOND)),
		}
	}

	/// This moment `duration` later.
	#[must_use]
	pub fn plus(self, duration: Duration) -> Self {
		let micros = i64::try_from(duration.as_micros()).unwrap_or(i64::MAX);

		Self {
			micros: self.micros.saturating_add(micros),
		}
	}

	/// How long after `earlier` this is, in microseconds: negative when it
	/// came first.
	pub const fn micros_since(self, earlier: Self) -> i64 {
		self.micros.saturating_sub(earlier.micros)
	}

	pub const fn is_before(self, other: Self) -> bool {
		self.micros < other.micros
	}

	/// Reads ISO 8601 text: a date, optionally a time with fractional
	/// seconds, and optionally `Z` or an offset. Text with no offset is
	/// taken as UTC, never as the device's local time.
	pub fn parse(text: &str) -> Result<Self, FormatError> {
		parse_canonical_utc_millis(text.as_bytes())
			.or_else(|| parse_iso(text))
			.ok_or_else(|| FormatError::with_input("Invalid date format", text))
	}

	/// Formats the moment as ISO 8601 text in UTC into a fixed ASCII buffer.
	fn format_iso8601(self, buf: &mut [u8; 40]) -> &str {
		let days = self.micros.div_euclid(MICROS_PER_DAY);
		let within = self.micros.rem_euclid(MICROS_PER_DAY);
		let (year, month, day) = civil_from_days(days);
		let seconds = within / MICROS_PER_SECOND;
		let fraction = within % MICROS_PER_SECOND;
		let hour = seconds / 3600;
		let minute = (seconds / 60) % 60;
		let second = seconds % 60;

		let mut len = if (0..=9999).contains(&year) {
			let y = year as u32;
			buf[0] = b'0' + (y / 1000) as u8;
			buf[1] = b'0' + ((y / 100) % 10) as u8;
			buf[2] = b'0' + ((y / 10) % 10) as u8;
			buf[3] = b'0' + (y % 10) as u8;
			4
		} else {
			buf[0] = if year < 0 { b'-' } else { b'+' };
			let mut pos = 1;
			let mut abs_year = year.unsigned_abs();
			let mut digits = [0_u8; 20];
			let mut count = 0;
			while abs_year > 0 || count < 6 {
				digits[count] = b'0' + (abs_year % 10) as u8;
				abs_year /= 10;
				count += 1;
			}
			for &digit in digits[..count].iter().rev() {
				buf[pos] = digit;
				pos += 1;
			}
			pos
		};

		buf[len] = b'-';
		buf[len + 1] = b'0' + (month / 10) as u8;
		buf[len + 2] = b'0' + (month % 10) as u8;
		buf[len + 3] = b'-';
		buf[len + 4] = b'0' + (day / 10) as u8;
		buf[len + 5] = b'0' + (day % 10) as u8;
		buf[len + 6] = b'T';
		buf[len + 7] = b'0' + (hour / 10) as u8;
		buf[len + 8] = b'0' + (hour % 10) as u8;
		buf[len + 9] = b':';
		buf[len + 10] = b'0' + (minute / 10) as u8;
		buf[len + 11] = b'0' + (minute % 10) as u8;
		buf[len + 12] = b':';
		buf[len + 13] = b'0' + (second / 10) as u8;
		buf[len + 14] = b'0' + (second % 10) as u8;
		buf[len + 15] = b'.';
		len += 16;

		if fraction % 1000 == 0 {
			let millis = (fraction / 1000) as u32;
			buf[len] = b'0' + (millis / 100) as u8;
			buf[len + 1] = b'0' + ((millis / 10) % 10) as u8;
			buf[len + 2] = b'0' + (millis % 10) as u8;
			buf[len + 3] = b'Z';
			len += 4;
		} else {
			let frac = fraction as u32;
			buf[len] = b'0' + (frac / 100_000) as u8;
			buf[len + 1] = b'0' + ((frac / 10_000) % 10) as u8;
			buf[len + 2] = b'0' + ((frac / 1_000) % 10) as u8;
			buf[len + 3] = b'0' + ((frac / 100) % 10) as u8;
			buf[len + 4] = b'0' + ((frac / 10) % 10) as u8;
			buf[len + 5] = b'0' + (frac % 10) as u8;
			buf[len + 6] = b'Z';
			len += 7;
		}

		core::str::from_utf8(&buf[..len]).unwrap_or("")
	}

	/// The moment as ISO 8601 text in UTC, as saves write it.
	pub fn to_iso8601(self) -> String {
		let mut buf = [0_u8; 40];
		self.format_iso8601(&mut buf).to_owned()
	}
}

impl fmt::Display for Timestamp {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		let mut buf = [0_u8; 40];
		formatter.write_str(self.format_iso8601(&mut buf))
	}
}

impl Serialize for Timestamp {
	fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		let mut buf = [0_u8; 40];
		serializer.serialize_str(self.format_iso8601(&mut buf))
	}
}

impl<'de> Deserialize<'de> for Timestamp {
	fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
		struct Visitor;

		impl serde::de::Visitor<'_> for Visitor {
			type Value = Timestamp;

			fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
				formatter.write_str("an ISO 8601 timestamp")
			}

			fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
				Timestamp::parse(value).map_err(E::custom)
			}
		}

		deserializer.deserialize_str(Visitor)
	}
}

/// Days since 1970-01-01 of a date on the proleptic Gregorian calendar.
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
	let year = if month <= 2 { year - 1 } else { year };
	let era = year.div_euclid(400);
	let of_era = year - era * 400;
	let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
	let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;

	era * 146_097 + of_cycle - 719_468
}

/// The date `days` after 1970-01-01.
const fn civil_from_days(days: i64) -> (i64, i64, i64) {
	let days = days + 719_468;
	let era = days.div_euclid(146_097);
	let of_era = days - era * 146_097;
	let of_cycle = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
	let of_year = of_era - (365 * of_cycle + of_cycle / 4 - of_cycle / 100);
	let shifted = (5 * of_year + 2) / 153;
	let day = of_year - (153 * shifted + 2) / 5 + 1;
	let month = if shifted < 10 {
		shifted + 3
	} else {
		shifted - 9
	};
	let year = of_cycle + era * 400 + if month <= 2 { 1 } else { 0 };

	(year, month, day)
}

/// A cursor over ISO 8601 text.
struct Reader<'a> {
	text: &'a [u8],
	at: usize,
}

impl Reader<'_> {
	fn peek(&self) -> Option<u8> {
		self.text.get(self.at).copied()
	}

	fn eat(&mut self, byte: u8) -> bool {
		if self.peek() == Some(byte) {
			self.at += 1;
			true
		} else {
			false
		}
	}

	fn digits(&mut self, count: usize) -> Option<i64> {
		let digits = self.text.get(self.at..self.at + count)?;

		if !digits.iter().all(u8::is_ascii_digit) {
			return None;
		}

		self.at += count;

		Some(
			digits
				.iter()
				.fold(0, |value, digit| value * 10 + i64::from(digit - b'0')),
		)
	}
}

/// Fast path for canonical 24-byte `YYYY-MM-DDTHH:MM:SS.mmmZ` timestamps.
#[inline]
fn parse_canonical_utc_millis(bytes: &[u8]) -> Option<Timestamp> {
	if bytes.len() != 24
		|| bytes[4] != b'-'
		|| bytes[7] != b'-'
		|| bytes[10] != b'T'
		|| bytes[13] != b':'
		|| bytes[16] != b':'
		|| bytes[19] != b'.'
		|| bytes[23] != b'Z'
	{
		return None;
	}

	let d = |index: usize| -> Option<i64> {
		let byte = bytes[index];
		byte.is_ascii_digit().then(|| i64::from(byte - b'0'))
	};

	let year = d(0)? * 1000 + d(1)? * 100 + d(2)? * 10 + d(3)?;
	let month = d(5)? * 10 + d(6)?;
	let day = d(8)? * 10 + d(9)?;
	let hour = d(11)? * 10 + d(12)?;
	let minute = d(14)? * 10 + d(15)?;
	let second = d(17)? * 10 + d(18)?;
	let millis = d(20)? * 100 + d(21)? * 10 + d(22)?;

	if !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
		return None;
	}

	if hour >= 24 || minute > 59 || second > 59 {
		return None;
	}

	let days = days_from_civil(year, month, day);
	let seconds = ((days * 24 + hour) * 60 + minute) * 60 + second;

	Some(Timestamp::from_micros(
		seconds * MICROS_PER_SECOND + millis * 1000,
	))
}

fn parse_iso(text: &str) -> Option<Timestamp> {
	let mut reader = Reader {
		text: text.trim().as_bytes(),
		at: 0,
	};
	let year = match reader.peek()? {
		sign @ (b'+' | b'-') => {
			reader.at += 1;
			let year = reader.digits(6)?;
			if sign == b'-' { -year } else { year }
		}
		_ => reader.digits(4)?,
	};
	let dashed = reader.eat(b'-');
	let month = reader.digits(2)?;
	if dashed && !reader.eat(b'-') {
		return None;
	}
	let day = reader.digits(2)?;

	if !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
		return None;
	}

	let (mut hour, mut minute, mut second, mut micros) = (0, 0, 0, 0);

	if reader.eat(b'T') || reader.eat(b't') || reader.eat(b' ') {
		hour = reader.digits(2)?;
		let colons = reader.eat(b':');
		if let Some(value) = reader.digits(2) {
			minute = value;
			if colons {
				reader.eat(b':');
			}
			if let Some(value) = reader.digits(2) {
				second = value;
				if reader.eat(b'.') || reader.eat(b',') {
					let start = reader.at;
					while reader.peek().is_some_and(|byte| byte.is_ascii_digit()) {
						reader.at += 1;
					}
					let fraction = &reader.text[start..reader.at];
					if fraction.is_empty() {
						return None;
					}
					for place in 0..6 {
						let digit = fraction
							.get(place)
							.map_or(0, |digit| i64::from(digit - b'0'));
						micros = micros * 10 + digit;
					}
				}
			}
		}
	}

	let midnight_end = hour == 24 && minute == 0 && second == 0 && micros == 0;
	if (!midnight_end && hour >= 24) || minute > 59 || second > 59 {
		return None;
	}

	let mut offset = 0;

	match reader.peek() {
		None => {}
		Some(b'Z' | b'z') => reader.at += 1,
		Some(sign @ (b'+' | b'-')) => {
			reader.at += 1;
			let hours = reader.digits(2)?;
			let has_colon = reader.eat(b':');
			let minutes = match reader.digits(2) {
				Some(value) => value,
				None if has_colon => return None,
				None => 0,
			};
			if hours > 23 || minutes > 59 {
				return None;
			}
			offset = (hours * 60 + minutes) * 60 * if sign == b'-' { -1 } else { 1 };
		}
		Some(_) => return None,
	}

	if reader.peek().is_some() {
		return None;
	}

	let days = days_from_civil(year, month, day);
	let seconds = days
		.checked_mul(24)?
		.checked_add(hour)?
		.checked_mul(60)?
		.checked_add(minute)?
		.checked_mul(60)?
		.checked_add(second)?
		.checked_sub(offset)?;

	Some(Timestamp::from_micros(
		seconds
			.checked_mul(MICROS_PER_SECOND)?
			.checked_add(micros)?,
	))
}

fn days_in_month(year: i64, month: i64) -> i64 {
	match month {
		1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
		4 | 6 | 9 | 11 => 30,
		2 => {
			let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
			if leap { 29 } else { 28 }
		}
		_ => 0,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn writes_and_reads_what_dart_wrote() {
		let at = Timestamp::utc(2026, 10, 1, 12, 0, 0);

		assert_eq!(at.to_iso8601(), "2026-10-01T12:00:00.000Z");
		assert_eq!(Timestamp::parse("2026-10-01T12:00:00.000Z"), Ok(at));
		assert_eq!(Timestamp::parse("2026-10-01T13:00:00+01:00"), Ok(at));
		assert_eq!(Timestamp::parse("2026-10-01 12:00:00"), Ok(at));

		let fine = Timestamp::from_micros(at.micros() + 1_234_567);

		assert_eq!(fine.to_iso8601(), "2026-10-01T12:00:01.234567Z");
		assert_eq!(Timestamp::parse(&fine.to_iso8601()), Ok(fine));
		assert_eq!(
			Timestamp::from_micros(-1).to_iso8601(),
			"1969-12-31T23:59:59.999999Z"
		);
		assert!(Timestamp::parse("yesterday").is_err());
	}
}
