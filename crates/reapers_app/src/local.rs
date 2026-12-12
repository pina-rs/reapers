//! Thread-local slots a `Send + Sync` handle can name.
//!
//! The owned leptoskit runtime requires every context value and handler
//! closure to be `Send + Sync`, but the game keeps values the browser owns
//! (`Rc`, `RefCell`, and closures over them) that are neither. A
//! [`LocalSlot`] is a small `Copy` handle into the registry of the thread that
//! made it: the value never leaves that thread, and asking for it from another
//! thread panics rather than touching it.
//!
//! The value itself is a [`LocalStoredValue`], so it still belongs to the
//! reactive owner that was active when the slot was made. Make one per app,
//! not one per render: the registry entry lives for the thread's life and the
//! value lives with its owner.
//!
//! A closure passed to [`LocalSlot::with`] or [`LocalSlot::update`] runs while
//! the value's arena is borrowed. Another slot touched inside it borrows the
//! same arena and panics, so touch one slot at a time. [`LocalSlot::set`]
//! replaces the value inside that borrow too, so a value whose `Drop` touches
//! another slot also panics.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use leptoskit::reactive::LocalStoredValue;

/// The next id. Ids are unique across threads, so a handle moved to another
/// thread can only miss, never find a slot that is not its own.
static NEXT: AtomicU64 = AtomicU64::new(1);

thread_local! {
	/// The slots this thread made. A handle is the key.
	static SLOTS: RefCell<HashMap<u64, Box<dyn Any>>> = RefCell::new(HashMap::new());
}

/// A handle to a value owned by the thread that made it.
///
/// It is `Send + Sync` so it can travel inside [`crate::state::Game`] and
/// [`crate::screens::rift::Seat`], which the runtime hands to handlers. The
/// value it names does not travel: the handle only carries an id, and only
/// the creating thread's registry can resolve it.
pub struct LocalSlot<T: 'static> {
	id: u64,
	_marker: PhantomData<fn() -> T>,
}

impl<T: 'static> LocalSlot<T> {
	/// Stores `value` on this thread, owned by the current reactive owner.
	pub fn new(value: T) -> Self {
		let id = NEXT.fetch_add(1, Ordering::Relaxed);
		let slot = LocalStoredValue::new(value);
		SLOTS.with(|slots| {
			slots.borrow_mut().insert(id, Box::new(slot));
		});
		Self {
			id,
			_marker: PhantomData,
		}
	}

	/// The value this handle names, on the thread that made it.
	fn slot(self) -> LocalStoredValue<T> {
		SLOTS.with(|slots| {
			slots
				.borrow()
				.get(&self.id)
				.and_then(|slot| slot.downcast_ref::<LocalStoredValue<T>>())
				.copied()
				.expect("a LocalSlot is used on the thread that made it")
		})
	}

	/// Borrows the value.
	///
	/// Do not touch another slot inside `fun`: the arena is borrowed.
	pub fn with<U>(self, fun: impl FnOnce(&T) -> U) -> U {
		self.slot()
			.try_with_value(fun)
			.expect("a LocalSlot outlives its reactive owner")
	}

	/// A copy of the value.
	pub fn get(self) -> T
	where
		T: Clone,
	{
		self.with(T::clone)
	}

	/// Replaces the value.
	pub fn set(self, value: T) {
		self.slot()
			.try_update_value(|slot| *slot = value)
			.expect("a LocalSlot outlives its reactive owner");
	}

	/// Mutates the value in place.
	///
	/// Do not touch another slot inside `fun`: the arena is borrowed.
	pub fn update<U>(self, fun: impl FnOnce(&mut T) -> U) -> U {
		self.slot()
			.try_update_value(fun)
			.expect("a LocalSlot outlives its reactive owner")
	}
}

impl<T: 'static> Clone for LocalSlot<T> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<T: 'static> Copy for LocalSlot<T> {}

impl<T: 'static> std::fmt::Debug for LocalSlot<T> {
	fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		formatter
			.debug_struct("LocalSlot")
			.field("id", &self.id)
			.finish()
	}
}

#[cfg(test)]
mod tests {
	use std::rc::Rc;

	use leptoskit::reactive::Owner;

	use super::LocalSlot;

	#[test]
	fn stores_reads_and_updates_a_value() {
		let slot = LocalSlot::new(1_u32);

		assert_eq!(slot.get(), 1);
		slot.set(2);
		assert_eq!(slot.with(|value| *value), 2);
		slot.update(|value| *value += 3);
		assert_eq!(slot.get(), 5);
	}

	#[test]
	fn two_slots_keep_their_own_values() {
		let first = LocalSlot::new(String::from("first"));
		let second = LocalSlot::new(String::from("second"));

		assert_eq!(first.get(), "first");
		assert_eq!(second.get(), "second");
	}

	#[test]
	fn a_slot_holding_a_rc_is_send_and_sync() {
		fn assert_send_sync<T: Send + Sync>(_: &T) {}

		let slot = LocalSlot::new(Rc::new(1_u32));
		assert_send_sync(&slot);
		assert_eq!(*slot.get(), 1);
	}

	#[test]
	fn disposing_the_owner_disposes_the_value() {
		let owner = Owner::new();
		let slot = owner.with(|| LocalSlot::new(1_u32));

		owner.dispose();

		let accessed = std::panic::catch_unwind(|| slot.get());

		assert!(accessed.is_err(), "a disposed slot was still readable");
	}

	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn another_thread_cannot_reach_the_value() {
		let slot = LocalSlot::new(1_u32);

		let accessed = std::thread::spawn(move || slot.get()).join();

		assert!(accessed.is_err(), "another thread reached the value");
	}
}
