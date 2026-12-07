//! Build script

use {
	app_error::{AppError, Context},
	std::{
		env,
		fs,
		path::{Path, PathBuf},
		thread,
	},
};

fn main() {
	let out_dir = env::var_os("OUT_DIR").expect("Missing `OUT_DIR`");
	let out_dir = PathBuf::from(out_dir);

	let shaders_out_dir = out_dir.join("shaders");

	// Compile all panel shaders
	let shaders = [
		PanelShader::None,
		PanelShader::Fade(PanelFadeShader::Basic),
		PanelShader::Fade(PanelFadeShader::Out),
		PanelShader::Slide(PanelSlideShader::Basic),
	];

	let root_dir = Path::new("shaders");
	thread::scope(|s| {
		for shader in shaders {
			let root_dir = &root_dir;
			let pkg_dir = root_dir.join(shader.pkg_dir());
			let output_path = shaders_out_dir.join(shader.out_path());

			_ = thread::Builder::new()
				.spawn_scoped(s, move || {
					if let Err(err) = self::compile(shader, &pkg_dir, &output_path) {
						panic!("Unable to compile shader package {pkg_dir:?} ({shader:?}): {err:?}");
					}
				})
				.expect("Unable to spawn thread to parse shader");
		}
	});
}

/// Panel shader
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum PanelShader {
	None,
	Fade(PanelFadeShader),
	Slide(PanelSlideShader),
}

/// Panel fade shader
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum PanelFadeShader {
	Basic,
	Out,
}

/// Panel slide shader
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum PanelSlideShader {
	Basic,
}


impl PanelShader {
	/// Returns this shader's package directory
	pub fn pkg_dir(self) -> &'static Path {
		match self {
			Self::None => Path::new("panels/none"),
			Self::Fade(_) => Path::new("panels/fade"),
			Self::Slide(_) => Path::new("panels/slide"),
		}
	}

	/// Returns this shader's output directory, relative to the shaders path
	pub fn out_path(self) -> &'static Path {
		match self {
			Self::None => Path::new("panels/none.wgsl"),
			Self::Fade(fade) => match fade {
				PanelFadeShader::Basic => Path::new("panels/fade.wgsl"),
				PanelFadeShader::Out => Path::new("panels/fade-out.wgsl"),
			},
			Self::Slide(slide) => match slide {
				PanelSlideShader::Basic => Path::new("panels/slide.wgsl"),
			},
		}
	}
}

/// Compiles a shader and writes it
fn compile(shader: PanelShader, pkg_dir: &Path, output: &Path) -> Result<(), AppError> {
	let mut options = wesl::CompileOptions {
		condcomp: true,
		..Default::default()
	};

	// Add any constants depending on the shader kind
	match shader {
		PanelShader::None => (),
		PanelShader::Fade(fade) => match fade {
			PanelFadeShader::Basic => options.features.set("FADE_BASIC", true),
			PanelFadeShader::Out => options.features.set("FADE_OUT", true),
		},
		PanelShader::Slide(slide) => match slide {
			PanelSlideShader::Basic => options.features.set("SLIDE_BASIC", true),
		},
	}

	let resolver = wesl::resolver::StandardResolver::new(pkg_dir);

	// Then compile
	let compiler = wesl::Compiler::new_with_resolver(options, resolver);
	let res = compiler.compile_root()?;

	// And output the file
	res.emit_rerun_if_changed();
	fs::create_dir_all(output.parent().context("Output path had no parent")?)
		.context("Unable to create output parent directory")?;
	res.write_to_file(output).context("Unable to write shader to file")?;

	Ok(())
}
