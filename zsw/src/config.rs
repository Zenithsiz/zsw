//! Configuration

use {
	crate::profile::ProfileName,
	app_error::Context,
	std::{
		fs,
		path::{Path, PathBuf},
	},
	zsw_util::AppError,
};

/// Configuration
#[derive(Default, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Config {
	/// Default config file.
	///
	/// Will be overridden by command-line arguments
	#[serde(default)]
	pub log_file: Option<PathBuf> = None,

	/// Profile to load, if any.
	#[serde(default)]
	pub profile: Option<ProfileName> = None,
}

impl Config {
	/// Tries to load the config
	///
	/// If unable to, attempts to create a default config
	pub fn get_or_create_default(path: &Path) -> Self {
		match Self::load(path) {
			Ok(config) => config,
			Err(err) => {
				tracing::warn!("Unable to load config from {path:?}, using default: {err:?}");
				let config = Self::default();

				// If the config file doesn't exist, write the default
				// Note: If we're unable to check for existence, we assume it does exist, so we don't override anything
				if !fs::exists(path).unwrap_or(true) &&
					let Err(err) = config.write(path)
				{
					tracing::warn!("Unable to write default config to {path:?}: {err:?}");
				}

				config
			},
		}
	}

	/// Loads the config
	fn load(path: &Path) -> Result<Self, AppError> {
		tracing::debug!("Loading config from path: {path:?}");

		let config_toml = fs::read_to_string(path).context("Unable to open file")?;
		let config = toml::from_str(&config_toml).context("Unable to parse config")?;
		Ok(config)
	}

	/// Writes the config
	fn write(&self, path: &Path) -> Result<(), AppError> {
		let config_toml = toml::to_string(self).context("Unable to serialize config")?;
		fs::write(path, config_toml.as_bytes()).context("Unable to write config")?;

		Ok(())
	}
}
