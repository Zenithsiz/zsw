//! Panel geometry

// TODO: Move these out of here elsewhere. Some are generic, but some are shader specific

use {
	euclid::default::{Transform2D, Vector2D},
	num_rational::Rational32,
	zsw_util::Rect,
};

/// Creates a transformation that goes from a unit square (`[0..1] x [0..1]`)
/// to NDC coordinates (`[-1..1] x [-1..1]`)
pub fn unit_to_ndc() -> Transform2D<f32> {
	Transform2D::identity()
		.then_scale(2.0, -2.0)
		.then_translate(euclid::vec2(-1.0, 1.0))
}

/// Zooms a transformation from `geometry` into `surface_geometry`
#[must_use]
pub fn zoom_from_to(geometry: Rect<i32, u32>, surface_geometry: Rect<i32, u32>) -> Transform2D<f32> {
	let geometry = geometry.unit_relative_to(&surface_geometry);

	Transform2D::identity()
		.then_scale(geometry.size.x, geometry.size.y)
		.then_translate(geometry.pos.to_vector().cast_unit())
}

/// Calculates an image's ratio for this panel geometry
///
/// This ratio is multiplied by the base uvs to fix the stretching
/// that comes from having a square coordinate system [0.0 .. 1.0] x [0.0 .. 1.0]
pub fn image_ratio(geometry: Rect<i32, u32>, image_size: Vector2D<u32>) -> Vector2D<f32> {
	let image_size = image_size.cast();
	let panel_size = geometry.size.cast();

	// If either the image or our panel have a side with 0, return a square ratio
	// TODO: Check if this is the right thing to do
	if panel_size.x == 0 || panel_size.y == 0 || image_size.x == 0 || image_size.y == 0 {
		return Vector2D::new(0.0, 0.0);
	}

	// Image and panel ratios
	let image_ratio = Rational32::new(image_size.x, image_size.y);
	let panel_ratio = Rational32::new(panel_size.x, panel_size.y);

	// Ratios between the image and panel
	let width_ratio = Rational32::new(panel_size.x, image_size.x);
	let height_ratio = Rational32::new(panel_size.y, image_size.y);

	// X-axis ratio, if image scrolls horizontally
	let x_ratio = self::ratio_as_f32(width_ratio / height_ratio);

	// Y-axis ratio, if image scrolls vertically
	let y_ratio = self::ratio_as_f32(height_ratio / width_ratio);

	match image_ratio >= panel_ratio {
		true => Vector2D::new(x_ratio, 1.0),
		false => Vector2D::new(1.0, y_ratio),
	}
}

/// Converts a `Ratio<i32>` to `f32`, rounding
// TODO: Although image and surface sizes fit into an `f32`, maybe a
//       rational of the two wouldn't fit properly when in a num / denom
//       format, since both may be bigger than `2^24`, check if this is fine.
fn ratio_as_f32(ratio: Rational32) -> f32 {
	*ratio.numer() as f32 / *ratio.denom() as f32
}
