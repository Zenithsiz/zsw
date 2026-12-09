//! Menu

#![allow(unused_results)] // Egui produces a lot of results we don't need to use

mod panels;
mod profiles;

use {
	crate::{Zsw, panel::Panels, playlist::Playlists, profile::Profiles},
	app_error::app_error,
	core::{ops::RangeInclusive, time::Duration},
	egui::Widget,
	std::{path::Path, sync::Arc},
	strum::IntoEnumIterator,
	zsw_util::{AppError, SurfaceRect},
	zsw_wayland::{WaylandData, data::SurfaceId},
	zsw_wgpu::Wgpu,
};

/// Menu
#[derive(Debug)]
pub struct Menu {
	/// Surface we're open on
	open_at: Option<SurfaceId>,

	/// Current tab
	cur_tab: Tab,
}

impl Menu {
	/// Creates the menu
	pub fn new() -> Self {
		Self {
			open_at: None,
			cur_tab: Tab::Panels,
		}
	}

	/// Draws the menu
	#[expect(clippy::too_many_arguments, reason = "TODO: Package some together")]
	pub fn draw(
		&mut self,
		ctx: &egui::Context,
		surface_id: &SurfaceId,
		wayland_data: &mut WaylandData<Zsw>,
		wgpu: &Arc<Wgpu>,
		playlists: &Playlists,
		profiles: &Profiles,
		panels: &mut Panels,
		surface_geometry: SurfaceRect,
	) {
		let mut egui_window = egui::Window::new("Menu");

		// Open the window at the mouse if pressed
		if !ctx.is_pointer_over_egui() &&
			ctx.input(|input| input.pointer.secondary_pressed()) &&
			let Some(pointer_pos) = ctx.input(|input| input.pointer.latest_pos())
		{
			egui_window = egui_window.fixed_pos(pointer_pos);
			self.open_at = Some(surface_id.clone());
		}

		let was_open = self
			.open_at
			.as_ref()
			.is_some_and(|open_surface_id| open_surface_id == surface_id);
		let mut is_open = was_open;
		egui_window.open(&mut is_open).show(ctx, |ui| {
			ui.horizontal(|ui| {
				for tab in Tab::iter() {
					ui.selectable_value(&mut self.cur_tab, tab, tab.to_string());
				}
			});
			ui.separator();

			match self.cur_tab {
				Tab::Panels => panels::draw_panels_tab(ui, wgpu, panels, surface_geometry),
				Tab::Profiles => profiles::draw_profiles_tab(ui, playlists, profiles, panels),
				Tab::Settings => self::draw_settings_tab(ui, wayland_data),
			}
		});

		// Note: Only remove the window if it was open
		//       If we only checked `!is_open`, then we'd close the window
		//       on the 1st monitor when rendering the 2nd monitor.
		if was_open && !is_open {
			self.open_at = None;
		}

		let err = self
			.errs(panels)
			.map(Err)
			.collect::<app_error::AllErrs<()>>()
			.context("Errors");

		if let Err(err) = err {
			egui::Window::new("Error")
				.anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
				.title_bar(false)
				.resizable(false)
				.frame(
					egui::Frame::new()
						.fill(egui::Color32::from_rgb(10, 10, 10))
						.corner_radius(2.0)
						.inner_margin(10.0),
				)
				.order(egui::Order::Background)
				.show(ctx, |ui| {
					self.draw_err(ui, &err, 0);
					ui.weak("Right click anywhere for settings");
				});
		}
	}

	/// Draws an error
	#[expect(clippy::self_only_used_in_recursion, reason = "We'll use it eventually")]
	fn draw_err(&self, ui: &mut egui::Ui, err: &AppError, depth: usize) {
		match err.sources().next().is_none() {
			true => _ = ui.label(err.to_string()),
			false =>
				for source in err.sources() {
					egui::CollapsingHeader::new(err.to_string())
						.default_open(depth == 0)
						.show(ui, |ui| self.draw_err(ui, &source, depth + 1));
				},
		}
	}

	/// Returns a list of errors to show in the error window
	gen fn errs(&self, panels: &Panels) -> AppError {
		let Some(profile_name) = panels.profile_name() else {
			yield app_error!("No profile selected");
			return;
		};

		if panels.get().is_empty() {
			yield app_error!("Current profile ({profile_name}) has no panels");
		}
	}
}


/// Draws the settings tab
fn draw_settings_tab(ui: &mut egui::Ui, wayland_data: &mut WaylandData<Zsw>) {
	if ui.button("Quit").clicked() {
		wayland_data.should_quit = true;
	}
}

/// Draws an openable path
pub fn draw_openable_path(ui: &mut egui::Ui, path: &Path) {
	ui.horizontal(|ui| {
		// TODO: Not use lossy conversion to display it?
		if ui.link(path.to_string_lossy()).clicked() &&
			let Err(err) = opener::open(path)
		{
			let err = AppError::new(&err);
			tracing::warn!("Unable to open file {path:?}: {err:?}");
		}
	});
}

/// Draws a geometry rectangle
pub fn draw_rect(ui: &mut egui::Ui, geometry: SurfaceRect) {
	ui.label(format!(
		"{}x{}+{}+{}",
		geometry.size.x, geometry.size.y, geometry.pos.x, geometry.pos.y
	));
}

/// Draws a duration slider
// TODO: Allow setting the clamping mode by using a builder instead
// TODO: This always modifies the value each frame and rounds it.
pub fn draw_duration(ui: &mut egui::Ui, duration: &mut Duration, range: RangeInclusive<Duration>) {
	let mut secs = duration.as_secs_f32();

	let start = range.start().as_secs_f32();
	let end = range.end().as_secs_f32();
	egui::Slider::new(&mut secs, start..=end)
		.custom_formatter(|secs, _| {
			// Note: We round any durations to the nearest millisecond to avoid displaying
			//       numbers that are too big
			let duration = Duration::from_secs_f64(secs);
			let nanos_per_ms = Duration::from_millis(1).subsec_nanos();
			let duration = Duration::new(
				duration.as_secs(),
				duration.subsec_nanos().next_multiple_of(nanos_per_ms),
			);
			humantime::format_duration(duration).to_string()
		})
		.custom_parser(|s| humantime::parse_duration(s).ok().map(|d| d.as_secs_f64()))
		.clamping(egui::SliderClamping::Never)
		.ui(ui);
	secs = secs.max(0.0);
	*duration = Duration::from_secs_f32(secs);
}

/// Tab
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[derive(derive_more::Display)]
#[derive(strum::EnumIter)]
enum Tab {
	#[display("Panels")]
	Panels,

	#[display("Profiles")]
	Profiles,

	#[display("Settings")]
	Settings,
}
