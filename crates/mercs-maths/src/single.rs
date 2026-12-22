//! The 32-bit functions, worked out in `f64` and rounded once. Only
//! `+ - * /`, `sqrt` and integer steps: an expression's order is its answer,
//! so keep it.

#[allow(clippy::excessive_precision, clippy::unreadable_literal)]
mod constants;
use constants::{ACROSS, AS, AT, C, S, TWO_OVER_PI};

/// A constant as the nearest `f64` and what that leaves over.
type Pair = (f64, f64);
const PI: Pair = (std::f64::consts::PI, 1.224_646_799_147_353_2e-16);
const HALF_PI: Pair = (std::f64::consts::FRAC_PI_2, 6.123_233_995_736_766e-17);
/// The same with 28 bits in the first, so that a few times it is exact.
const HALF_PI_28: Pair = (
    f64::from_bits(0x3ff9_21fb_5400_0000),
    f64::from_bits(0x3e11_0b46_11a6_2633),
);
/// One quarter turn to four, worked out here and not at each call.
const TURNED: [Pair; 4] = [
    HALF_PI_28,
    (2.0 * HALF_PI_28.0, 2.0 * HALF_PI_28.1),
    (3.0 * HALF_PI_28.0, 3.0 * HALF_PI_28.1),
    (4.0 * HALF_PI_28.0, 4.0 * HALF_PI_28.1),
];
/// From here a quarter turn's count is no longer exact in `HALF_PI_28`.
const FAR: u32 = 0x4600_0000; // 2^13
const SIGN: u32 = 0x8000_0000;
const INFINITE: u32 = 0x7f80_0000;

/// A NaN as the one NaN; which one a function makes is the processor's.
#[inline]
pub fn known(v: f32) -> f32 {
    if v.is_nan() { f32::NAN } else { v }
}

#[inline]
#[allow(clippy::cast_possible_truncation)]
fn round(v: f64) -> f32 {
    v as f32
}

/// `v` with its sign turned when `quarter`'s second bit is set.
#[inline]
fn turned(v: f64, quarter: u32) -> f32 {
    f32::from_bits(round(v).to_bits() ^ ((quarter & 2) << 30))
}

// --------------------------------------------------- sine, cosine, tangent

/// The sine within an eighth of a turn of nought; `z` is `r * r`.
#[inline]
fn sine(r: f64, z: f64) -> f64 {
    let z2 = z * z;
    let p = (S[0] + S[1] * z) + (z2 * (S[2] + S[3] * z) + (z2 * z2) * (S[4] + S[5] * z));
    r + (r * z) * p
}

/// The cosine there.
#[inline]
fn cosine(z: f64) -> f64 {
    let z2 = z * z;
    let p = (C[0] + C[1] * z) + (z2 * (C[2] + C[3] * z) + (z2 * z2) * (C[4] + C[5] * z));
    (1.0 - 0.5 * z) + z2 * p
}

/// **`x` less its nearest quarter turn**, and which that was, handed to `f`.
/// Within a turn or so each quarter is a branch of its own: a heading that
/// moves slowly takes the one it took last, and waits for no multiplication.
/// `x` is not nought and below [`FAR`].
#[inline]
fn by_quarter<R>(x: f32, f: impl Fn(f64, u32) -> R) -> R {
    let size = x.to_bits() & !SIGN;
    let v = f64::from(x);
    let less = |(h, l): Pair, k: u32| {
        if x < 0.0 {
            f((v + h) + l, 4 - k)
        } else {
            f((v - h) - l, k)
        }
    };
    if size <= 0x3f49_0fda {
        f(v, 0)
    } else if size <= 0x4016_cbe3 {
        less(const { TURNED[0] }, 1)
    } else if size <= 0x407b_53d1 {
        less(const { TURNED[1] }, 2)
    } else if size <= 0x40af_eddf {
        less(const { TURNED[2] }, 3)
    } else if size <= 0x40e2_31d5 {
        less(const { TURNED[3] }, 4)
    } else {
        nearest(v, f)
    }
}

/// [`by_quarter`] by counting the quarter turns.
#[inline]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn nearest<R>(v: f64, f: impl Fn(f64, u32) -> R) -> R {
    // 1.5 * 2^52: adding it leaves the nearest whole number in the low bits.
    const WHOLE: f64 = 6_755_399_441_055_744.0;
    let t = v * std::f64::consts::FRAC_2_PI + WHOLE;
    let q = t - WHOLE;
    f(
        (v - q * HALF_PI_28.0) - q * HALF_PI_28.1,
        t.to_bits() as u32,
    )
}

/// Beyond [`FAR`], where `x` holds more turns than bits after the point: the
/// product with 2/pi to 128 bits, of which only the last turn matters.
#[cold]
#[inline(never)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn far(x: f32) -> (f64, u32) {
    let bits = x.to_bits();
    let at = ((bits >> 23) & 255) as usize - 88;
    let whole = u128::from(bits & 0x7f_ffff | 0x80_0000);
    let (word, shift) = (at / 64, at % 64);
    let top = u128::from(TWO_OVER_PI[word]) << 64 | u128::from(TWO_OVER_PI[word + 1]);
    let v = if shift == 0 {
        top
    } else {
        top << shift | u128::from(TWO_OVER_PI[word + 2] >> (64 - shift))
    };
    let turns = whole.wrapping_mul(v);
    let turns = if x < 0.0 { turns.wrapping_neg() } else { turns };
    let p = turns.wrapping_add(1 << 125);
    let left = (p << 2 >> 2) as i128 - (1 << 125);
    let unit = HALF_PI.0 * f64::from_bits((1023 - 126) << 52);
    (left as f64 * unit, (p >> 126) as u32)
}

/// The four sizes, of every `f32` there is, whose `f64` answer falls on the
/// wrong side of the middle between two `f32`s, and the right answer.
const HARD_SINE: (u32, u32) = (0x4619_9998, 0xbeb1_fa5d);
const HARD_COSINE: [(u32, u32); 3] = [
    (0x5922_aa80, 0x3f08_aebf),
    (0x5f18_b878, 0x3f7f_14bb),
    (0x6115_cb11, 0x3f78_142f),
];

#[cold]
#[inline(never)]
fn far_sin_cos(x: f32) -> (f32, f32) {
    let size = x.to_bits() & !SIGN;
    if size >= INFINITE {
        return (f32::NAN, f32::NAN);
    }
    let (r, quarter) = far(x);
    let (mut s, mut c) = both(r, quarter);
    if size == HARD_SINE.0 {
        s = f32::from_bits(HARD_SINE.1 ^ (x.to_bits() & SIGN));
    }
    for (hard, answer) in HARD_COSINE {
        if size == hard {
            c = f32::from_bits(answer);
        }
    }
    (s, c)
}

#[inline]
fn both(r: f64, quarter: u32) -> (f32, f32) {
    let z = r * r;
    let (s, c) = (sine(r, z), cosine(z));
    let (a, b) = if quarter & 1 == 0 { (s, c) } else { (c, s) };
    (turned(a, quarter), turned(b, quarter.wrapping_add(1)))
}

/// The sine of `r` past that quarter turn.
#[inline]
fn one(r: f64, quarter: u32) -> f32 {
    let z = r * r;
    if quarter & 1 == 0 {
        turned(sine(r, z), quarter)
    } else {
        turned(cosine(z), quarter)
    }
}

#[inline]
pub fn sin_cos(x: f32) -> (f32, f32) {
    if x == 0.0 {
        (x, 1.0)
    } else if x.to_bits() & !SIGN < FAR {
        by_quarter(x, both)
    } else {
        far_sin_cos(x)
    }
}

#[inline]
pub fn sin(x: f32) -> f32 {
    if x == 0.0 {
        x
    } else if x.to_bits() & !SIGN < FAR {
        by_quarter(x, one)
    } else {
        far_sin_cos(x).0
    }
}

#[inline]
pub fn cos(x: f32) -> f32 {
    if x == 0.0 {
        1.0
    } else if x.to_bits() & !SIGN < FAR {
        // The sine a quarter turn on.
        by_quarter(x, |r, q| one(r, q.wrapping_add(1)))
    } else {
        far_sin_cos(x).1
    }
}

#[inline]
fn ratio(r: f64, quarter: u32) -> f32 {
    let z = r * r;
    let (s, c) = (sine(r, z), cosine(z));
    round(if quarter & 1 == 0 { s / c } else { -c / s })
}

pub fn tan(x: f32) -> f32 {
    let size = x.to_bits() & !SIGN;
    if x == 0.0 {
        x
    } else if size < FAR {
        nearest(f64::from(x), ratio)
    } else if size < INFINITE {
        let (r, quarter) = far(x);
        ratio(r, quarter)
    } else {
        f32::NAN
    }
}

// ------------------------------------------------------- the inverse ones

/// **The angle whose tangent is `n / d`**, both of them positive and `n` the
/// smaller, turned by `sign` and added to `from`. Four ranges of the ratio,
/// each about an angle of its own (none, then [`ACROSS`]'s three), leave a
/// tangent of an eighth at most to the polynomial.
#[inline]
fn angle(n: f64, d: f64, from: Pair, sign: f64) -> f32 {
    let about = |t: f64, across: Pair| {
        let z = t * t;
        let z2 = z * z;
        let p = (AT[0] + AT[1] * z) + (z2 * (AT[2] + AT[3] * z) + (z2 * z2) * (AT[4] + AT[5] * z));
        let s = sign * t;
        round((from.0 + sign * across.0) + (s + ((s * z) * p + (from.1 + sign * across.1))))
    };
    let less = |tangent: f64| (n - tangent * d) / (d + tangent * n);
    if n <= 0.125 * d {
        about(n / d, (0.0, 0.0))
    } else if n <= 0.375 * d {
        about(less(0.25), ACROSS[0])
    } else if n <= 0.64 * d {
        about(less(0.5), ACROSS[1])
    } else {
        about(less(0.8125), ACROSS[2])
    }
}

#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    let (up, along) = (y.to_bits() & !SIGN, x.to_bits() & !SIGN);
    if up >= INFINITE || along >= INFINITE {
        return atan2_far(y, x);
    }
    let left = x.to_bits() & SIGN != 0;
    let size = if up == 0 {
        // Along the axis, or nowhere: the sign of a nought still counts.
        if left { round(PI.0) } else { 0.0 }
    } else {
        let (from, sign) = match (up > along, left) {
            (false, false) => ((0.0, 0.0), 1.0),
            (true, false) => (HALF_PI, -1.0),
            (false, true) => (PI, -1.0),
            (true, true) => (HALF_PI, 1.0),
        };
        let (y, x) = (y.abs(), x.abs());
        let (n, d) = (if y < x { y } else { x }, if y > x { y } else { x });
        angle(f64::from(n), f64::from(d), from, sign)
    };
    f32::from_bits(size.to_bits() | y.to_bits() & SIGN)
}

#[cold]
#[inline(never)]
fn atan2_far(y: f32, x: f32) -> f32 {
    if y.is_nan() || x.is_nan() {
        return f32::NAN;
    }
    let left = x < 0.0;
    let size = match (y.is_infinite(), x.is_infinite()) {
        (true, true) if left => 0.75 * PI.0,
        (true, true) => 0.25 * PI.0,
        (true, false) => HALF_PI.0,
        _ if left => PI.0,
        _ => 0.0,
    };
    f32::from_bits(round(size).to_bits() | y.to_bits() & SIGN)
}

pub fn atan(x: f32) -> f32 {
    // One of every `f32` there is falls on the wrong side of a middle.
    const HARD: (u32, u32) = (0x3d8d_6b23, 0x3d8d_31c3);
    let size = x.to_bits() & !SIGN;
    let answer = if size == HARD.0 {
        f32::from_bits(HARD.1)
    } else if size >= INFINITE {
        if x.is_nan() {
            return f32::NAN;
        }
        round(HALF_PI.0)
    } else {
        let v = f64::from(x.abs());
        if v <= 1.0 {
            angle(v, 1.0, (0.0, 0.0), 1.0)
        } else {
            angle(1.0, v, HALF_PI, -1.0)
        }
    };
    f32::from_bits(answer.to_bits() | x.to_bits() & SIGN)
}

/// The arcsine of `v` less `v` itself, up to a half; `z` is `v * v`.
#[inline]
fn arcsine_less(v: f64, z: f64) -> f64 {
    let z2 = z * z;
    let z4 = z2 * z2;
    let p = ((AS[0] + AS[1] * z) + z2 * (AS[2] + AS[3] * z))
        + (z4 * ((AS[4] + AS[5] * z) + z2 * (AS[6] + AS[7] * z))
            + (z4 * z4) * (((AS[8] + AS[9] * z) + z2 * (AS[10] + AS[11] * z)) + z4 * AS[12]));
    (v * z) * p
}

pub fn asin(x: f32) -> f32 {
    let v = f64::from(x.abs());
    let answer = if v <= 0.5 {
        v + arcsine_less(v, v * v)
    } else if v <= 1.0 {
        let z = (1.0 - v) * 0.5;
        let s = z.sqrt();
        HALF_PI.0 - (2.0 * s + (2.0 * arcsine_less(s, z) - HALF_PI.1))
    } else {
        return f32::NAN;
    };
    f32::from_bits(round(answer).to_bits() | x.to_bits() & SIGN)
}

pub fn acos(x: f32) -> f32 {
    // Two of every `f32` there is fall on the wrong side of a middle.
    const HARD: [(u32, u32); 2] = [(0x3288_85a3, 0x3fc9_0fdb), (0x3982_6222, 0x3fc9_07b5)];
    let w = f64::from(x);
    let v = w.abs();
    if v <= 0.5 {
        for (hard, answer) in HARD {
            if x.to_bits() == hard {
                return f32::from_bits(answer);
            }
        }
        round(HALF_PI.0 - (w + (arcsine_less(w, w * w) - HALF_PI.1)))
    } else if v <= 1.0 {
        let z = (1.0 - v) * 0.5;
        let s = z.sqrt();
        let a = 2.0 * s + 2.0 * arcsine_less(s, z);
        round(if x < 0.0 { PI.0 - (a - PI.1) } else { a })
    } else {
        f32::NAN
    }
}

/// No square of an `f32` overflows or loses a bit in `f64`.
#[inline]
pub fn hypot(x: f32, y: f32) -> f32 {
    let (a, b) = (f64::from(x), f64::from(y));
    let s = a * a + b * b;
    if s < f64::INFINITY {
        round(s.sqrt())
    } else if x.is_infinite() || y.is_infinite() {
        f32::INFINITY
    } else {
        f32::NAN
    }
}
