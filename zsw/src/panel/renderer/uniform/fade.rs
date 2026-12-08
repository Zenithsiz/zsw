//! Fade uniforms

use {
	super::Matrix3x2,
	bytemuck::{Pod, Zeroable},
};

/// Image
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C)]
pub struct Image {
	pub uvs_matrix: Matrix3x2,
	pub alpha:      f32,

	pub _padding: [u32; 1],
}

/// Images
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C)]
pub struct Images {
	pub prev: Image,
	pub cur:  Image,
	pub next: Image,
}

/// Fade (Basic / Out)
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C)]
pub struct Fade {
	pub pos_matrix: Matrix3x2,

	// TODO: Until wgpu supports `uniform_buffer_standard_layout`,
	//       we need this padding to ensure that `images` has an
	//       alignment of 16 bytes.
	pub _padding: [u32; 2],

	pub images: Images,
}
