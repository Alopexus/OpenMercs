//! **The same sine on every platform** (ADR 0317).
//!
//! `f32::sin` and its relatives are the operating system's, and two systems,
//! two versions of one, or two processors under one can disagree in the last
//! bit. One such bit turned a wall hit into a miss. What the simulation works
//! out must not depend on where it runs, so it calls [`Maths`] instead.
//!
//! **The 32-bit functions are worked out in 64 bits and rounded once**, with
//! nothing but `+ - * /` and `sqrt`, which IEEE 754 fixes to the last bit. Of
//! one argument they give the correctly rounded answer for every `f32` there
//! is (`tests/every_input.rs`); so do [`Maths::arctangent2`] and
//! [`Maths::hypotenuse`] over the 2^27 pairs of that test. Nothing here fuses a
//! multiplication with an addition, and Rust does not do so by itself.
//!
//! **The 64-bit functions are the `libm` crate's**, pure Rust and the same
//! bits everywhere, not always the nearest. Its version is pinned: another may
//! answer differently.
//!
//! The names are spelled out because a type's own method hides a trait's of
//! the same name: `x.sin()` would go on being the system's. The crates that
//! must not call that one refuse it in their `clippy.toml`.
//!
//! They are quick on what a mission asks: an angle of nought is answered at
//! once, and the branches follow a heading or a ratio that moves little from
//! one call to the next.

mod single;

/// The functions the simulation may use, on `f32` and `f64`. Angles are in
/// radians. Every NaN an `f32` function makes is `f32::NAN`.
pub trait Maths: Sized {
    #[must_use]
    fn sine(self) -> Self;
    #[must_use]
    fn cosine(self) -> Self;
    /// The sine, then the cosine.
    #[must_use]
    fn sine_cosine(self) -> (Self, Self);
    #[must_use]
    fn tangent(self) -> Self;
    #[must_use]
    fn arcsine(self) -> Self;
    #[must_use]
    fn arccosine(self) -> Self;
    #[must_use]
    fn arctangent(self) -> Self;
    /// `self` is y: `atan2`'s own order.
    #[must_use]
    fn arctangent2(self, x: Self) -> Self;
    #[must_use]
    fn hypotenuse(self, other: Self) -> Self;
    #[must_use]
    fn cube_root(self) -> Self;
    /// `powi(2)`, which is only promised to be near.
    #[must_use]
    fn squared(self) -> Self;
}

impl Maths for f32 {
    #[inline]
    fn sine(self) -> Self {
        single::sin(self)
    }
    #[inline]
    fn cosine(self) -> Self {
        single::cos(self)
    }
    #[inline]
    fn sine_cosine(self) -> (Self, Self) {
        single::sin_cos(self)
    }
    #[inline]
    fn tangent(self) -> Self {
        single::tan(self)
    }
    #[inline]
    fn arcsine(self) -> Self {
        single::asin(self)
    }
    #[inline]
    fn arccosine(self) -> Self {
        single::acos(self)
    }
    #[inline]
    fn arctangent(self) -> Self {
        single::atan(self)
    }
    #[inline]
    fn arctangent2(self, x: Self) -> Self {
        single::atan2(self, x)
    }
    #[inline]
    fn hypotenuse(self, other: Self) -> Self {
        single::hypot(self, other)
    }
    #[inline]
    fn cube_root(self) -> Self {
        single::known(libm::cbrtf(self))
    }
    #[inline]
    fn squared(self) -> Self {
        self * self
    }
}

impl Maths for f64 {
    #[inline]
    fn sine(self) -> Self {
        libm::sin(self)
    }
    #[inline]
    fn cosine(self) -> Self {
        libm::cos(self)
    }
    #[inline]
    fn sine_cosine(self) -> (Self, Self) {
        libm::sincos(self)
    }
    #[inline]
    fn tangent(self) -> Self {
        libm::tan(self)
    }
    #[inline]
    fn arcsine(self) -> Self {
        libm::asin(self)
    }
    #[inline]
    fn arccosine(self) -> Self {
        libm::acos(self)
    }
    #[inline]
    fn arctangent(self) -> Self {
        libm::atan(self)
    }
    #[inline]
    fn arctangent2(self, x: Self) -> Self {
        libm::atan2(self, x)
    }
    #[inline]
    fn hypotenuse(self, other: Self) -> Self {
        libm::hypot(self, other)
    }
    #[inline]
    fn cube_root(self) -> Self {
        libm::cbrt(self)
    }
    #[inline]
    fn squared(self) -> Self {
        self * self
    }
}
