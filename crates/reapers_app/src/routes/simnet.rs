//! `/simnet`: the simnet's explorer.

use leptoskit::prelude::*;

/// The simnet ledger.
#[component]
pub fn Page() -> Element {
	#[cfg(any(debug_assertions, test, reapers_simnet))]
	{
		crate::screens::simnet::page()
	}
	#[cfg(not(any(debug_assertions, test, reapers_simnet)))]
	{
		crate::screens::home::page()
	}
}
