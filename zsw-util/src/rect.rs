//! Rect

use {
	crate::AppError,
	app_error::Context,
	core::ops,
	euclid::default::{Point2D, Transform2D, Vector2D},
	serde::de,
	std::{borrow::Cow, fmt, str::FromStr},
};

/// A rectangle
#[derive(PartialEq, Eq, Clone, Copy, Hash, Debug)]
pub struct Rect<P, S = P> {
	/// Position
	pub pos: Point2D<P>,

	/// Size
	pub size: Vector2D<S>,
}

impl Rect<f32, f32> {
	/// Returns a unit rectangle at position 0 with size 1.
	#[must_use]
	pub fn unit() -> Self {
		Self {
			pos:  Point2D::zero(),
			size: Vector2D::one(),
		}
	}
}

impl Rect<i32, u32> {
	/// Returns a rect with 0 in position and size
	#[must_use]
	pub fn zero() -> Self {
		Self {
			pos:  Point2D::new(0, 0),
			size: Vector2D::new(0, 0),
		}
	}

	/// Merges two rectangles and returns a rectangle containing both
	#[must_use]
	pub fn merge(self, rhs: Self) -> Self {
		let lhs = self;

		// Get the min/max of each
		let lhs_min = lhs.min();
		let rhs_min = rhs.min();
		let lhs_max = lhs.max();
		let rhs_max = rhs.max();

		// Clamp them to enclose them all
		let merged_min = Point2D::new(lhs_min.x.min(rhs_min.x), lhs_min.y.min(rhs_min.y));
		let merged_max = Point2D::new(lhs_max.x.max(rhs_max.x), lhs_max.y.max(rhs_max.y));

		// Then reconstruct
		Self::from_min_max(merged_min, merged_max)
	}

	/// Creates a rectangle from min/max
	///
	/// # Panics
	/// Panics if any component of `max` is less than any corresponding component of `min`
	#[must_use]
	pub fn from_min_max(min: Point2D<i32>, max: Point2D<i32>) -> Self {
		Self {
			pos:  min,
			size: (max - min).cast(),
		}
	}

	/// Returns the min position of this rectangle
	#[must_use]
	pub fn min(self) -> Point2D<i32> {
		self.pos
	}

	/// Returns the max position of this rectangle
	///
	/// # Panics
	/// Panics if the max point would overflow a `i32::MAX`
	#[must_use]
	pub fn max(self) -> Point2D<i32> {
		Point2D::new(
			self.pos.x.checked_add_unsigned(self.size.x).expect("Overflow"),
			self.pos.y.checked_add_unsigned(self.size.y).expect("Overflow"),
		)
	}

	/// Returns the center of this rectangle
	///
	/// # Panics
	/// Panics if the middle point would overflow a `i32::MAX`
	#[must_use]
	pub fn center(self) -> Point2D<i32> {
		Point2D::new(
			self.pos.x.checked_add_unsigned(self.size.x / 2).expect("Overflow"),
			self.pos.y.checked_add_unsigned(self.size.y / 2).expect("Overflow"),
		)
	}

	/// Returns the width of this rectangle
	#[must_use]
	pub fn width(self) -> u32 {
		self.size.x
	}

	/// Returns the height of this rectangle
	#[must_use]
	pub fn height(self) -> u32 {
		self.size.y
	}

	/// Gets the relative rectangle from this rect to `other`.
	#[must_use]
	pub fn unit_relative_to(&self, other: &Self) -> Rect<f32> {
		Rect {
			pos:  euclid::point2(
				(self.pos.x - other.pos.x) as f32 / other.size.x as f32,
				(self.pos.y - other.pos.y) as f32 / other.size.y as f32,
			),
			size: euclid::vec2(
				self.size.x as f32 / other.size.x as f32,
				self.size.y as f32 / other.size.y as f32,
			),
		}
	}

	/// Returns if a point is contained in this rectangle
	///
	/// # Panics
	/// Panics if the max point would overflow a `i32::MAX`
	#[must_use]
	pub fn contains(self, point: Point2D<i32>) -> bool {
		point.x >= self.pos.x &&
			point.x <= self.pos.x.checked_add_unsigned(self.size.x).expect("Overflow") &&
			point.y >= self.pos.y &&
			point.y <= self.pos.y.checked_add_unsigned(self.size.y).expect("Overflow")
	}

	/// Returns the intersection of this rectangle and another, if any
	#[must_use]
	pub fn intersection(self, other: Self) -> Option<Self> {
		let lhs_min = self.min();
		let rhs_min = other.min();

		let lhs_max = self.max();
		let rhs_max = other.max();

		let min = Point2D::new(lhs_min.x.max(rhs_min.x), lhs_min.y.max(rhs_min.y));
		let max = Point2D::new(lhs_max.x.min(rhs_max.x), lhs_max.y.min(rhs_max.y));

		(min.x < max.x && min.y < max.y).then(|| Self::from_min_max(min, max))
	}

	/// Returns if this rectangle intersects another
	#[must_use]
	pub fn intersects(self, other: Self) -> bool {
		self.intersection(other).is_some()
	}
}

impl ops::Mul<Rect<f32, f32>> for Transform2D<f32> {
	type Output = Rect<f32, f32>;

	fn mul(self, rect: Rect<f32, f32>) -> Self::Output {
		let min = rect.pos;
		let max = rect.pos + rect.size;

		let min = self.transform_point(min);
		let max = self.transform_point(max);

		Rect {
			pos:  min,
			size: max - min,
		}
	}
}

impl fmt::Display for Rect<i32, u32> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}x{}", self.size.x, self.size.y)?;

		if self.pos.x != 0 || self.pos.y != 0 {
			write!(f, "+{}+{}", self.pos.x, self.pos.y)?;
		}

		Ok(())
	}
}

impl FromStr for Rect<i32, u32> {
	type Err = AppError;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		// Split at the first `+`, or just use it all, if there's no position
		let (size, pos) = s
			.split_once('+')
			.map_or((s, None), |(height, rest)| (height, Some(rest)));

		// Split at the first `x` to get the width and height
		let (width, height) = size.split_once('x').context("Unable to find `x` in size")?;

		let size = Vector2D::new(
			width.parse::<u32>().context("Unable to parse width")?,
			height.parse::<u32>().context("Unable to parse height")?,
		);

		// Optionally get the position if it exists
		let pos = match pos {
			Some(s) => {
				let (x, y) = s.split_once('+').context("Unable to find `+` in position")?;
				Point2D::new(
					x.parse::<i32>().context("Unable to parse x")?,
					y.parse::<i32>().context("Unable to parse y")?,
				)
			},
			None => Point2D::new(0, 0),
		};

		Ok(Self { pos, size })
	}
}

impl<'de> serde::Deserialize<'de> for Rect<i32, u32> {
	fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
	where
		D: serde::Deserializer<'de>,
	{
		let s = Cow::deserialize(deserializer)?;
		Self::from_str(&s).map_err(de::Error::custom)
	}
}

impl serde::Serialize for Rect<i32, u32> {
	fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
	where
		S: serde::Serializer,
	{
		serializer.serialize_str(&self.to_string())
	}
}
