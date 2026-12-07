//! Playlist player

use {
	super::Playlist,
	core::{clone::Share, hash::BuildHasher},
	std::{hash::RandomState, path::Path, sync::Arc},
	zsw_util::AppError,
};

/// Playlist player.
///
/// A player over a list of shuffled playlist items,.
// Note: Shuffling is achieved by converting "user indices" (the indices
//       passed into `PlaylistPlayer::get`) into "item indices" by hashing
//       them using our `random_state` (which is randomized when creating the
//       player, ensuring any two players have different shuffle orders),
//       and using the hash to index the items (modulo their length).
//       This implies that the items cannot change length, because that
//       would change all the indices. To achieve this, we use a vector
//       with holes `Vec<Option<_>>`.
#[derive(Debug)]
pub struct PlaylistPlayer {
	items:        Vec<Option<Arc<Path>>>,
	cur_pos:      usize,
	random_state: RandomState,
}

impl PlaylistPlayer {
	/// Creates a new player.
	pub fn new(playlist: &Playlist) -> Result<Self, AppError> {
		Ok(Self {
			items:        playlist.fs_paths()?.iter().map(Share::share).map(Some).collect(),
			cur_pos:      0,
			random_state: RandomState::new(),
		})
	}

	/// Returns the current position in the playlist
	pub fn cur_pos(&self) -> usize {
		self.cur_pos
	}

	/// Removes an item from the playlist.
	///
	/// # Time complexity
	/// This is an `O(N)` operation, with `N` being the number
	/// of items in this player plus the number of removed items.
	pub fn remove(&mut self, path: &Arc<Path>) {
		// Note: Item removal won't happen often (only when an item has errors),
		//       so this `O(N)` approach is fine.
		for item_opt in &mut self.items {
			let Some(item) = item_opt else { continue };
			if !Arc::ptr_eq(item, path) {
				continue;
			}

			*item_opt = None;
			return;
		}

		// TODO: Do we care if the path didn't exist?
	}

	/// Steps the player backwards.
	///
	/// Returns `Err(())` if there is no previous item.
	pub fn step_prev(&mut self) -> Result<(), ()> {
		self.cur_pos = self.cur_pos.checked_sub(1).ok_or(())?;
		Ok(())
	}

	/// Steps the player forward
	pub fn step_next(&mut self) {
		self.cur_pos += 1;
	}

	/// Gets an item in this player by index.
	///
	/// `rel_idx == 0` is the current item, with negative indices
	/// corresponding to past items, and positive indices to future
	/// items.
	///
	/// # Return
	/// The *absolute* index of the item alongside it
	pub fn get(&self, rel_idx: isize) -> Option<(usize, &Arc<Path>)> {
		// Note: This check is needed because we do `% self.items.len()`, which
		//       would panic when empty
		if self.items.is_empty() {
			return None;
		}

		let user_idx = self.cur_pos.checked_add_signed(rel_idx)?;
		let item_idx = self.random_state.hash_one(user_idx);
		let item_idx = item_idx as usize % self.items.len();

		let item = self.items[item_idx].as_ref()?;

		Some((user_idx, item))
	}
}
