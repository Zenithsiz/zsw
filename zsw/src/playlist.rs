//! Playlist

mod player;
mod ser;

pub use self::player::PlaylistPlayer;

use {
	core::{clone::Share, str::FromStr},
	std::{
		borrow::Borrow,
		collections::BTreeMap,
		fmt,
		io,
		path::Path,
		sync::{Arc, OnceLock},
	},
	zsw_util::{AppError, WalkDir},
};

/// Playlists
pub type Playlists = BTreeMap<PlaylistName, Playlist>;

/// Playlist
#[derive(Debug)]
#[derive(serde::Deserialize)]
#[serde(from = "ser::Playlist")]
pub struct Playlist {
	/// All items
	items: Vec<PlaylistItem>,

	/// Filesystem paths
	fs_paths: OnceLock<Vec<Arc<Path>>>,
}

impl Playlist {
	/// Returns all filesystem paths from this playlist.
	///
	/// Caches the result for future calls.
	pub fn fs_paths(&self) -> Result<&[Arc<Path>], AppError> {
		self.fs_paths
			.get_or_try_init(|| self.read_fs_paths())
			.map(Vec::as_slice)
	}

	/// Reads all paths from this playlist
	fn read_fs_paths(&self) -> Result<Vec<Arc<Path>>, AppError> {
		let mut items = vec![];
		for item in &self.items {
			let builder = WalkDir::builder()
				.recurse_symlink(item.follow_symlinks)
				.max_depth(match item.recursive {
					true => None,
					false => Some(1),
				});

			let dir = match builder.build(item.path.as_path()) {
				Ok(dir) => dir,
				// If it wasn't a directory, just add it
				Err(err) if err.kind() == io::ErrorKind::NotADirectory => {
					items.push(item.path.share());
					continue;
				},
				// Otherwise, this is a fatal error
				Err(err) => {
					let err = AppError::new(&err);
					tracing::warn!("Unable to read directory {:?}: {err:?}", item.path);
					continue;
				},
			};

			for entry in dir {
				let entry = match entry {
					Ok(entry) => entry,
					Err(err) => {
						let err = AppError::new(&err);
						tracing::warn!("Unable to read directory entry: {err:?}");
						continue;
					},
				};

				let file_type = match entry.file_type() {
					Ok(file_type) => file_type,
					Err(err) => {
						let err = AppError::new(&err);
						tracing::warn!("Unable to read directory entry file: {err:?}");
						continue;
					},
				};

				if !file_type.is_dir() {
					items.push(entry.path().into());
				}
			}
		}

		Ok(items)
	}
}

/// Playlist item
#[derive(Clone, Debug)]
pub struct PlaylistItem {
	pub path:            Arc<Path>,
	pub follow_symlinks: bool,
	pub recursive:       bool,
}

impl From<ser::Playlist> for Playlist {
	fn from(playlist: ser::Playlist) -> Self {
		Self {
			items:    playlist
				.items
				.into_iter()
				.map(|item| PlaylistItem {
					path:            item.path.into(),
					follow_symlinks: item.follow_symlinks,
					recursive:       item.recursive,
				})
				.collect(),
			fs_paths: OnceLock::new(),
		}
	}
}

/// Playlist name
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Hash)]
pub struct PlaylistName(Arc<str>);

impl FromStr for PlaylistName {
	type Err = !;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		Ok(Self(Arc::from(s)))
	}
}

impl AsRef<str> for PlaylistName {
	fn as_ref(&self) -> &str {
		&self.0
	}
}

impl Borrow<str> for PlaylistName {
	fn borrow(&self) -> &str {
		&self.0
	}
}

impl fmt::Display for PlaylistName {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		self.0.fmt(f)
	}
}

impl fmt::Debug for PlaylistName {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		self.0.fmt(f)
	}
}
