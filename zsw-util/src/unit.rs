//! Units for vectors, points and transforms

// TODO: Use a decl macro once hygiene issues around produced tokens are solved.
macro_rules! decl_unit {
	(
		$name:ident,
		$(DefaultPointTy = $DefaultPointTy:ty,)?
		$(DefaultVectorTy = $DefaultVectorTy:ty,)?
		$(DefaultTransformTy = $DefaultTransformTy:ty,)?
	) => {
		#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Hash, Debug)]
		pub struct $name;

		pub type ${ concat($name, Point2D) }<T $( = $DefaultPointTy )?> = euclid::Point2D<T, $name>;
		pub type ${ concat($name, Vector2D) }<T $( = $DefaultVectorTy )?> = euclid::Vector2D<T, $name>;
		pub type ${ concat($name, Transform2D) }<T $( = $DefaultTransformTy )?, Src = $name, Dst = $name> = euclid::Transform2D<T, Src, Dst>;
	}
}

// Unit, floating point [0..1] x [0..1]
decl_unit! { Unit, DefaultPointTy = f32, DefaultVectorTy = f32, DefaultTransformTy = f32, }
pub type UnitTransform<T = f32, Src = Unit, Dst = Unit> = UnitTransform2D<T, Src, Dst>;

// NDC, normalized device coordinates, floating point [-1..1] x [-1..1]
decl_unit! { Ndc, DefaultPointTy = f32, DefaultVectorTy = f32, DefaultTransformTy = f32, }
pub type NdcTransform<T = f32, Src = Ndc, Dst = Ndc> = NdcTransform2D<T, Src, Dst>;
pub type SurfaceToNdcTransform<T = f32> = NdcTransform2D<T>;

// Surface, integer [0..] x [0..]
decl_unit! { Surface, DefaultPointTy = i32, DefaultVectorTy = u32, }
pub type SurfacePoint<T = i32> = SurfacePoint2D<T>;
pub type SurfaceSize<T = u32> = SurfaceVector2D<T>;
