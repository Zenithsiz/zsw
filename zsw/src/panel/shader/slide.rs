//! Slide shader

// TODO: Many functions here need to be de-duplicated with `./fade.rs`.

use {
	crate::{
		menu,
		panel::{geometry, renderer::uniform},
		playlist::PlaylistPlayer,
	},
	app_error::Context,
	chrono::TimeDelta,
	core::{clone::Share, time::Duration},
	euclid::default::{Point2D, Vector2D},
	image::imageops,
	std::{
		collections::VecDeque,
		path::Path,
		sync::{Arc, OnceLock},
	},
	zsw_util::{AppError, Loadable, Rect},
	zsw_wgpu::Wgpu,
};

/// Shader
#[derive(Debug)]
pub struct Shader {
	/// Geometries
	geometries: Vec<Geometry>,

	/// If paused
	paused: bool,

	/// Kind
	kind: Kind,

	/// Progress in the first image
	progress: Duration,

	/// Duration of each image
	duration: Duration,

	/// Images
	images: VecDeque<Image>,

	/// Max images
	// TODO: This isn't actually enforced, maybe
	//       we should instead just have a `max_backlog`,
	//       and track how many old images we keep instead.
	max_images: usize,

	/// Image sampler
	image_sampler: OnceLock<wgpu::Sampler>,

	/// Playlist player
	playlist_player: PlaylistPlayer,

	/// Previous image
	prev_image: Loadable<ImageLoadRes>,

	/// Next image
	next_image: Loadable<ImageLoadRes>,
}

impl Shader {
	/// Creates a new shader
	pub fn new(geometries: Vec<Geometry>, duration: Duration, playlist_player: PlaylistPlayer, kind: Kind) -> Self {
		Self {
			geometries,
			paused: false,
			kind,
			progress: Duration::ZERO,
			duration,
			images: VecDeque::new(),
			// TODO: Adjust this?
			max_images: 3,
			image_sampler: OnceLock::new(),
			playlist_player,
			prev_image: Loadable::new(),
			next_image: Loadable::new(),
		}
	}

	/// Returns the bind group layouts for this shader
	#[expect(clippy::unused_self, reason = "We want to make sure the user has a shader")]
	pub fn bind_group_layouts<'a>(&self, shared: &'a Shared, wgpu: &Wgpu) -> [Option<&'a wgpu::BindGroupLayout>; 2] {
		[
			Some(shared.geometry_uniforms_bind_group_layout(wgpu)),
			Some(shared.image_bind_group_layout(wgpu)),
		]
	}

	/// Returns if any geometries in this panel intersects `rect`
	pub fn any_intersects(&self, rect: Rect<i32, u32>) -> bool {
		self.geometries.iter().any(|geometry| geometry.rect.intersects(rect))
	}

	/// Returns if any geometries in this panel contain `pos`
	pub fn any_contain(&self, pos: Point2D<i32>) -> bool {
		self.geometries.iter().any(|geometry| geometry.rect.contains(pos))
	}

	/// Returns the panel kind
	pub fn kind(&self) -> Kind {
		self.kind
	}

	/// Returns the image duration
	pub fn duration(&self) -> Duration {
		self.duration
	}

	/// Toggles pause of this shader
	pub fn toggle_paused(&mut self) {
		self.paused.toggle();
	}

	/// Skips to the next image.
	pub fn skip(&mut self) {
		self.progress = self.duration;
	}

	/// Schedules a previous next image.
	fn schedule_load_prev_image(&mut self, wgpu: &Arc<Wgpu>) -> Option<&mut ImageLoadRes> {
		// If we're loaded, just return it
		// Note: We can't use if-let due to a borrow-checker limitation
		if self.prev_image.get().is_some() {
			return self.prev_image.get_mut();
		}

		let (_, path) = self.playlist_player.get(-self.images.len().cast_signed() - 1)?;

		let max_image_size = wgpu.device.limits().max_texture_dimension_2d;

		self.prev_image.try_load(|tx| {
			let wgpu_shared = wgpu.share();
			let path = path.share();
			zsw_util::spawn_task(format!("Load image {path:?}"), move || {
				let image_res = self::load(&wgpu_shared, &path, max_image_size);
				_ = tx.send(ImageLoadRes { path, image_res });

				Ok(())
			});
		})
	}

	/// Schedules a new next image.
	fn schedule_load_next_image(&mut self, wgpu: &Arc<Wgpu>) -> Option<&mut ImageLoadRes> {
		// If we're loaded, just return it
		// Note: We can't use if-let due to a borrow-checker limitation
		if self.next_image.get().is_some() {
			return self.next_image.get_mut();
		}

		let (_, path) = self.playlist_player.get(0)?;

		let max_image_size = wgpu.device.limits().max_texture_dimension_2d;

		self.next_image.try_load(|tx| {
			let wgpu_shared = wgpu.share();
			let path = path.share();
			zsw_util::spawn_task(format!("Load image {path:?}"), move || {
				let image_res = self::load(&wgpu_shared, &path, max_image_size);
				_ = tx.send(ImageLoadRes { path, image_res });

				Ok(())
			});
		})
	}

	/// Loads more images
	pub fn load_next(&mut self, wgpu: &Arc<Wgpu>) {
		_ = self.schedule_load_next_image(wgpu);
	}

	/// Steps this shader by a certain number of frames (potentially negative).
	pub fn step(&mut self, wgpu: &Arc<Wgpu>, delta: TimeDelta) {
		let (delta_abs, delta_is_positive) = self::time_delta_to_duration(delta);
		let next_progress = match delta_is_positive {
			true => Some(self.progress.saturating_add(delta_abs)),
			false => self.progress.checked_sub(delta_abs),
		};

		self.progress = match next_progress {
			Some(progress) => progress,
			None => match self.prev_image.take() {
				Some(res) => match res.image_res {
					Ok(image) => {
						self.images.push_front(image);
						self.duration.saturating_sub(delta_abs)
					},
					Err(err) => {
						tracing::warn!("Unable to load image {:?}, removing it from player: {err:?}", res.path);
						_ = self.schedule_load_next_image(wgpu);
						self.playlist_player.remove(&res.path);

						Duration::ZERO
					},
				},
				None => {
					_ = self.schedule_load_prev_image(wgpu);
					Duration::ZERO
				},
			},
		};

		while self.images.len() > self.max_images && self.progress > self.duration {
			_ = self.images.pop_front();
			self.progress = self.progress.saturating_sub(self.duration);
		}

		if let Some(res) = self.next_image.take() {
			self.playlist_player.step_next();
			match res.image_res {
				Ok(image) => self.images.push_back(image),
				Err(err) => {
					tracing::warn!("Unable to load image {:?}, removing it from player: {err:?}", res.path);
					_ = self.schedule_load_next_image(wgpu);
					self.playlist_player.remove(&res.path);
				},
			}
		}
	}

	/// Updates this shader with a delta
	pub fn update(&mut self, wgpu: &Arc<Wgpu>, delta: Duration) {
		// Note: We always load images, even if we're paused, since the user might be
		//       moving around manually.
		//self.images.load_missing(&mut self.playlist_player, wgpu);

		// If we're paused, don't update anything
		if self.paused {
			return;
		}

		let delta = TimeDelta::from_std(delta).expect("Duration since last update didn't fit into a time delta");
		self.step(wgpu, delta);
	}

	/// Renders a panel slide's geometry
	pub fn render(
		&mut self,
		shared: &Shared,
		wgpu: &Arc<Wgpu>,
		surface_geometry: Rect<i32, u32>,
		render_pass: &mut wgpu::RenderPass<'_>,
	) {
		let img_offset = self.progress.div_duration_floor(self.duration) as usize;

		// Note: We iterate like this because we need `&mut self` later.
		for geometry_idx in 0..self.geometries.len() {
			let geometry = &mut self.geometries[geometry_idx];
			let mut missing_images = true;
			let mut cur_global_offset = 0.0;

			// TODO: Deduplicate this with below
			let local_offset = match self.images.get(img_offset) {
				Some(image) => {
					let image_size = image.texture_view.texture().size();
					let image_size = Vector2D::new(image_size.width, image_size.height);
					let image_ratio = geometry::image_ratio(geometry.rect, image_size);

					let ratio = match geometry.dir.is_horizontal() {
						true => image_ratio.y / image_ratio.x,
						false => image_ratio.x / image_ratio.y,
					};

					let offset_abs = self.progress.as_secs_f32() / self.duration.as_secs_f32() - img_offset as f32;
					offset_abs * ratio * 2.0
				},
				None => 0.0,
			};

			for (image_idx, image) in self.images.iter().enumerate().skip(img_offset) {
				// Calculate the position matrix for the panel
				let image_size = image.texture_view.texture().size();
				let image_size = Vector2D::new(image_size.width, image_size.height);
				let image_ratio = geometry::image_ratio(geometry.rect, image_size);

				let offset_abs = cur_global_offset - local_offset;
				if offset_abs > 2.0 {
					missing_images = false;
					break;
				}

				// Bind the geometry uniforms
				let geometry_uniforms = match geometry.uniforms.get_mut(image_idx) {
					Some(uniforms) => uniforms,
					None => {
						geometry
							.uniforms
							.resize_with(image_idx + 1, || self::create_geometry_uniforms(wgpu, shared));
						&mut geometry.uniforms[image_idx]
					},
				};
				render_pass.set_bind_group(0, &geometry_uniforms.bind_group, &[]);

				let ratio = match geometry.dir.is_horizontal() {
					true => image_ratio.y / image_ratio.x,
					false => image_ratio.x / image_ratio.y,
				};

				// TODO: This should be baked into the position matrix instead.
				let mut offset: Vector2D<f32> = match geometry.dir {
					Dir::LeftRight => euclid::vec2(offset_abs, 0.0),
					Dir::RightLeft => euclid::vec2(2.0 * (1.0 - ratio) - offset_abs, 0.0),
					Dir::DownUp => euclid::vec2(0.0, offset_abs),
					Dir::UpDown => euclid::vec2(0.0, 2.0 * (1.0 - ratio) - offset_abs),
				};
				// Note: We nudge 0 values since that's how the shader checks which direction we're
				//       going in.
				// TODO: This is obviously not the correct solution. Move everything over from the shader
				//       to here and just pass in the position matrix (+ maybe a uv matrix) so it doesn't
				//       need to derive information like that.
				if offset.x == 0.0 && geometry.dir.is_horizontal() {
					offset.x = 0.001;
				}
				if offset.y == 0.0 && geometry.dir.is_vertical() {
					offset.y = 0.001;
				}

				let pos_matrix = geometry::pos_matrix(geometry.rect, surface_geometry);
				wgpu.write_buffer(&geometry_uniforms.buffer, &uniform::Slide {
					pos_matrix:  uniform::Matrix4x4(pos_matrix.to_arrays()),
					image_ratio: uniform::Vec2(image_ratio.into()),
					offset:      uniform::Vec2(offset.to_array()),
				});

				cur_global_offset += ratio * 2.0;

				let sampler = self.image_sampler.get_or_init(|| self::create_image_sampler(wgpu));
				render_pass.set_bind_group(1, image.bind_group(wgpu, sampler, shared), &[]);

				render_pass.draw_indexed(0..6, 0, 0..1);
			}

			if missing_images {
				self.load_next(wgpu);
			}
		}
	}

	#[expect(unused_results, reason = "egui")]
	pub fn draw_editor(&mut self, ui: &mut egui::Ui, surface_geometry: Rect<i32, u32>) {
		ui.checkbox(&mut self.paused, "Paused");
		ui.collapsing("Geometries", |ui| {
			for (geometry_idx, geometry) in self.geometries.iter().enumerate() {
				ui.horizontal(|ui| {
					let mut name = egui::WidgetText::from(format!("#{}: ", geometry_idx + 1));
					if !geometry.rect.intersects(surface_geometry) {
						name = name.weak();
					}

					ui.label(name);
					menu::draw_rect(ui, geometry.rect);
				});
			}
		});

		ui.horizontal(|ui| {
			ui.label("Cur progress");

			// Note: We only allow up until the duration - 1 so that you don't get stuck
			//       skipping images when you hold it at the max value
			// TODO: This max needs to be `duration - min_frame_duration` to not skip ahead.
			let max = self.duration.mul_f32(0.99);
			menu::draw_duration(ui, &mut self.progress, Duration::ZERO..=max);
		});

		ui.horizontal(|ui| {
			ui.label("Duration");
			menu::draw_duration(ui, &mut self.duration, Duration::ZERO..=Duration::from_secs_f32(180.0));
		});

		ui.collapsing("Images", |ui| {
			for image in &self.images {
				ui.horizontal(|ui| {
					menu::draw_openable_path(ui, &image.path);
					let texture = image.texture_view.texture();
					ui.label(format!("{}x{}", texture.width(), texture.height()));
				});
			}
		});
	}
}


/// Geometry shared
#[derive(Debug)]
pub struct Geometry {
	rect:     Rect<i32, u32>,
	dir:      Dir,
	uniforms: Vec<GeometryUniforms>,
}

impl Geometry {
	pub fn new(rect: Rect<i32, u32>, dir: Dir) -> Self {
		Self {
			rect,
			dir,
			uniforms: vec![],
		}
	}
}


/// Shared
#[derive(Debug)]
pub struct Shared {
	/// Geometry uniforms bind group layout
	geometry_uniforms_bind_group_layout: OnceLock<wgpu::BindGroupLayout>,

	/// Image bind group layout
	image_bind_group_layout: OnceLock<wgpu::BindGroupLayout>,
}

impl Shared {
	/// Creates the shared
	pub fn new() -> Self {
		Self {
			geometry_uniforms_bind_group_layout: OnceLock::new(),
			image_bind_group_layout:             OnceLock::new(),
		}
	}

	pub fn geometry_uniforms_bind_group_layout(&self, wgpu: &Wgpu) -> &wgpu::BindGroupLayout {
		self.geometry_uniforms_bind_group_layout
			.get_or_init(|| self::create_geometry_uniforms_bind_group_layout(wgpu))
	}

	/// Gets the image bind group layout, or initializes it, if uninitialized
	pub fn image_bind_group_layout(&self, wgpu: &Wgpu) -> &wgpu::BindGroupLayout {
		self.image_bind_group_layout
			.get_or_init(|| self::create_bind_group_layout(wgpu))
	}
}

/// Image
#[derive(Debug)]
struct Image {
	/// Texture view
	texture_view: wgpu::TextureView,

	/// Bind group
	bind_group: OnceLock<wgpu::BindGroup>,

	/// Path
	path: Arc<Path>,
}

impl Image {
	/// Gets the bind group, or initializes it, if uninitialized
	fn bind_group(&self, wgpu: &Wgpu, sampler: &wgpu::Sampler, shared: &Shared) -> &wgpu::BindGroup {
		self.bind_group.get_or_init(|| {
			let layout = shared.image_bind_group_layout(wgpu);
			self::create_image_bind_group(wgpu, layout, &self.texture_view, sampler)
		})
	}
}

/// Panel geometry slide uniforms
#[derive(Debug)]
struct GeometryUniforms {
	/// Buffer
	buffer: wgpu::Buffer,

	/// Bind group
	bind_group: wgpu::BindGroup,
}

/// Direction
#[derive(Clone, Copy, Debug)]
pub enum Dir {
	LeftRight,
	RightLeft,
	UpDown,
	DownUp,
}

impl Dir {
	/// Returns if this direction is horizontal.
	pub fn is_horizontal(self) -> bool {
		matches!(self, Self::LeftRight | Self::RightLeft)
	}

	/// Returns if this direction is vertical.
	pub fn is_vertical(self) -> bool {
		matches!(self, Self::UpDown | Self::DownUp)
	}
}


/// Kind
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Kind {
	Basic,
}

impl Kind {
	/// Returns this kind's name
	pub fn name(self) -> &'static str {
		match self {
			Self::Basic => "Slide",
		}
	}

	/// Returns this kind's module as json
	pub fn module_json(self) -> &'static str {
		match self {
			Self::Basic => include_str!(concat!(env!("OUT_DIR"), "/shaders/panels/slide.json")),
		}
	}
}


/// Creates the geometry uniforms bind group layout
fn create_geometry_uniforms_bind_group_layout(wgpu: &Wgpu) -> wgpu::BindGroupLayout {
	let descriptor = wgpu::BindGroupLayoutDescriptor {
		label:   Some("zsw-panel-slide-geometry-uniforms-bind-group-layout"),
		entries: &[wgpu::BindGroupLayoutEntry {
			binding:    0,
			visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
			ty:         wgpu::BindingType::Buffer {
				ty:                 wgpu::BufferBindingType::Uniform,
				has_dynamic_offset: false,
				min_binding_size:   None,
			},
			count:      None,
		}],
	};

	wgpu.device.create_bind_group_layout(&descriptor)
}

/// Creates the panel none geometry uniforms
fn create_geometry_uniforms(wgpu: &Wgpu, shared: &Shared) -> GeometryUniforms {
	// Create the uniforms
	let buffer_descriptor = wgpu::BufferDescriptor {
		label:              Some("zsw-panel-none-geometry-uniforms-buffer"),
		usage:              wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
		size:               u64::try_from(
			zsw_util::array_max(&[size_of::<uniform::Slide>()]).expect("No max uniform size"),
		)
		.expect("Maximum uniform size didn't fit into a `u64`"),
		mapped_at_creation: false,
	};
	let buffer = wgpu.device.create_buffer(&buffer_descriptor);

	// Create the uniform bind group
	let bind_group_descriptor = wgpu::BindGroupDescriptor {
		label:   Some("zsw-panel-none-geometry-uniforms-bind-group"),
		layout:  shared.geometry_uniforms_bind_group_layout(wgpu),
		entries: &[wgpu::BindGroupEntry {
			binding:  0,
			resource: buffer.as_entire_binding(),
		}],
	};
	let bind_group = wgpu.device.create_bind_group(&bind_group_descriptor);

	GeometryUniforms { buffer, bind_group }
}

/// Creates the image sampler
fn create_image_sampler(wgpu: &Wgpu) -> wgpu::Sampler {
	let descriptor = wgpu::SamplerDescriptor {
		label: Some("zsw-panel-slide-image-sampler"),
		address_mode_u: wgpu::AddressMode::ClampToEdge,
		address_mode_v: wgpu::AddressMode::ClampToEdge,
		address_mode_w: wgpu::AddressMode::ClampToEdge,
		mag_filter: wgpu::FilterMode::Linear,
		min_filter: wgpu::FilterMode::Linear,
		mipmap_filter: wgpu::MipmapFilterMode::Linear,
		..wgpu::SamplerDescriptor::default()
	};
	wgpu.device.create_sampler(&descriptor)
}

/// Creates the image bind group
fn create_image_bind_group(
	wgpu: &Wgpu,
	bind_group_layout: &wgpu::BindGroupLayout,
	view: &wgpu::TextureView,
	sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
	let descriptor = wgpu::BindGroupDescriptor {
		label:   Some("zsw-panel-slide-image-bind-group"),
		layout:  bind_group_layout,
		entries: &[
			wgpu::BindGroupEntry {
				binding:  0,
				resource: wgpu::BindingResource::TextureView(view),
			},
			wgpu::BindGroupEntry {
				binding:  1,
				resource: wgpu::BindingResource::Sampler(sampler),
			},
		],
	};
	wgpu.device.create_bind_group(&descriptor)
}

/// Creates the slide image bind group layout
fn create_bind_group_layout(wgpu: &Wgpu) -> wgpu::BindGroupLayout {
	let descriptor = wgpu::BindGroupLayoutDescriptor {
		label:   Some("zsw-panel-slide-image-bind-group-layout"),
		entries: &[
			wgpu::BindGroupLayoutEntry {
				binding:    0,
				visibility: wgpu::ShaderStages::FRAGMENT,
				ty:         wgpu::BindingType::Texture {
					multisampled:   false,
					view_dimension: wgpu::TextureViewDimension::D2,
					sample_type:    wgpu::TextureSampleType::Float { filterable: true },
				},
				count:      None,
			},
			wgpu::BindGroupLayoutEntry {
				binding:    1,
				visibility: wgpu::ShaderStages::FRAGMENT,
				ty:         wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
				count:      None,
			},
		],
	};

	wgpu.device.create_bind_group_layout(&descriptor)
}

#[derive(Debug)]
pub struct ImageLoadRes {
	path:      Arc<Path>,
	image_res: Result<Image, AppError>,
}

/// Loads an image
fn load(wgpu: &Wgpu, path: &Arc<Path>, max_image_size: u32) -> Result<Image, AppError> {
	// Load the image
	tracing::trace!("Loading image {:?}", path);
	let mut image = image::open(path).context("Unable to open image")?;
	tracing::trace!("Loaded image {:?} ({}x{})", path, image.width(), image.height());

	// If the image is too big, resize it
	if image.width() >= max_image_size || image.height() >= max_image_size {
		tracing::trace!(
			"Resizing image {:?} ({}x{}) to at most {max_image_size}x{max_image_size}",
			path,
			image.width(),
			image.height()
		);
		image = image.resize(max_image_size, max_image_size, imageops::FilterType::Nearest);
		tracing::trace!("Resized image {:?} to {}x{}", path, image.width(), image.height());
	}

	let texture_label = format!("zsw-panel-slide-image-texture[path={path:?}]");
	let (_texture, texture_view) = wgpu
		.create_texture_from_image(&texture_label, image)
		.context("Unable to create texture for image")?;

	let image = Image {
		texture_view,
		bind_group: OnceLock::new(),
		path: path.share(),
	};

	Ok(image)
}

/// Converts a chrono time delta into a duration, indicating whether it's positive or negative
fn time_delta_to_duration(delta: TimeDelta) -> (Duration, bool) {
	match delta.to_std() {
		Ok(delta) => (delta, true),
		Err(_) => ((-delta).to_std().expect("Duration should fit"), false),
	}
}
