//! Fade uniforms

use {
	super::{Matrix3x2, Matrix4x4},
	bytemuck::{Pod, Zeroable},
};

/// Image
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C)]
pub struct Image {
	pub uvs_matrix: Matrix3x2,
	pub alpha:      f32,

	pub _unused: [u32; 1],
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
	pub pos_matrix: Matrix4x4,
	pub images:     Images,
}
