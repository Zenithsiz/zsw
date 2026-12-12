//! Uniforms

pub mod fade;

use {
	bytemuck::{Pod, Zeroable},
	euclid::default::{Transform2D, Vector2D},
};

/// `vec2<f32>`
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C, align(8))]
pub struct Vec2(pub Vector2D<f32>);

/// `vec4<f32>`
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C, align(16))]
pub struct Vec4(pub [f32; 4]);

/// `mat3x2<f32>`
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C, align(8))]
pub struct Matrix3x2(pub Transform2D<f32>);

/// None
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C)]
pub struct None {
	pub pos_matrix:       Matrix3x2,
	pub _padding:         [u32; 2],
	pub background_color: Vec4,
}

/// Slide
#[derive(PartialEq, Clone, Copy, Default, Debug)]
#[derive(Zeroable, Pod)]
#[repr(C)]
pub struct Slide {
	pub pos_matrix:  Matrix3x2,
	pub image_ratio: Vec2,
	pub offset:      Vec2,
}
