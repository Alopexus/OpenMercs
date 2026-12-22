//! **The proof**: every answer there is, folded into one number a function,
//! against the numbers the same functions gave on Windows, Ubuntu and a Mac
//! on 22 December 2026, when each answer was compared with double-double
//! arithmetic (and `asin`, `acos`, `atan`, `tan` and `cbrt` with glibc 2.43's,
//! which are correctly rounded too).
//!
//! The short test takes a slice of the inputs and runs with the others. The
//! whole takes about a minute on sixteen threads:
//!
//! ```text
//! cargo test --release -p mercs-maths --test every_input -- --ignored
//! ```

use mercs_maths::Maths;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

fn fold(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29)
}

fn mix(z: u64) -> u64 {
    let z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}

/// Pairs like a mission's: half over the map, a quarter near a length of one,
/// a quarter of any size from 2^-20 to 2^20.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn pair(i: u64) -> (f32, f32) {
    let r = mix(i ^ 0x4F70_656E_4D65_7263);
    let (a, b) = (r as u32 as i32, (r >> 32) as u32 as i32);
    match i & 3 {
        0 | 1 => (a as f32 / 32_768.0, b as f32 / 32_768.0),
        2 => (a as f32 / 1_073_741_824.0, b as f32 / 1_073_741_824.0),
        _ => {
            let k = mix(r);
            let sized = |v: i32, e: u64| {
                f32::from_bits(v as u32 & 0x807f_ffff | ((107 + e % 40) as u32) << 23)
            };
            (sized(a, k & 0xffff), sized(b, k >> 20 & 0xffff))
        }
    }
}

/// Blocks of 2^20 inputs, every `step`th of them, each folded by itself and
/// then together in order.
fn folded<const N: usize>(blocks: u64, step: u64, f: impl Fn(u64) -> [f32; N] + Sync) -> [u64; N] {
    let count = blocks / step;
    let next = AtomicU64::new(0);
    let done = Mutex::new(vec![[0u64; N]; usize::try_from(count).unwrap()]);
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at >= count {
                        break;
                    }
                    let mut h = [0; N];
                    for i in 0..1 << 20 {
                        for (h, v) in h.iter_mut().zip(f((at * step) << 20 | i)) {
                            assert!(!v.is_nan() || v.to_bits() == f32::NAN.to_bits());
                            *h = fold(*h, u64::from(v.to_bits()));
                        }
                    }
                    done.lock().unwrap()[usize::try_from(at).unwrap()] = h;
                }
            });
        }
    });
    let done = done.into_inner().unwrap();
    std::array::from_fn(|k| done.iter().fold(0, |h, block| fold(h, block[k])))
}

fn single(i: u64) -> [f32; 9] {
    let x = f32::from_bits(u32::try_from(i).unwrap());
    let (s, c) = x.sine_cosine();
    [
        x.sine(),
        x.cosine(),
        s,
        c,
        x.tangent(),
        x.arctangent(),
        x.arcsine(),
        x.arccosine(),
        x.cube_root(),
    ]
}

fn double(i: u64) -> [f32; 2] {
    let (y, x) = pair(i);
    [y.arctangent2(x), y.hypotenuse(x)]
}

#[test]
#[ignore = "every f32 there is: a minute on sixteen threads"]
fn every_answer_is_the_one_proven() {
    const SINE: u64 = 0xafa9_d8f0_6e2c_73ff;
    const COSINE: u64 = 0x9bbb_3917_e4ab_54f8;
    assert_eq!(
        folded(4096, 1, single).map(|h| format!("{h:016x}")),
        [
            SINE,
            COSINE,
            SINE,
            COSINE,
            0xad46_f7aa_6d9b_fc22,
            0x6019_c551_d326_8f40,
            0x1a8b_4704_c813_d036,
            0x7d73_80d7_677d_51e9,
            0xa10f_9e73_d6d8_c866,
        ]
        .map(|h| format!("{h:016x}"))
    );
    assert_eq!(
        folded(128, 1, double).map(|h| format!("{h:016x}")),
        [0xe9a5_a1ac_acea_4491u64, 0x070d_ffd9_44a4_7dd6].map(|h| format!("{h:016x}"))
    );
}

/// The 64-bit functions over angles, ratios and pairs of the same kind. The
/// `libm` crate's, so these say that its answers have not moved.
#[allow(clippy::cast_precision_loss)]
fn wide(i: u64) -> [u64; 6] {
    let unit = (mix(i) >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
    let (s, c) = (unit * 8.0).sine_cosine();
    let (y, x) = pair(i);
    let (y, x) = (f64::from(y) * 1.000_000_1, f64::from(x));
    [
        s,
        c,
        unit.arcsine(),
        (unit * 40.0).arctangent(),
        y.arctangent2(x),
        y.hypotenuse(x),
    ]
    .map(f64::to_bits)
}

/// A slice of the same, in a second or two: another platform, or another
/// `libm`, that answered otherwise is found by the ordinary tests.
#[test]
fn a_slice_of_the_answers_is_the_one_proven() {
    assert_eq!(
        folded(4096, 64, single).map(|h| format!("{h:016x}")),
        [
            "c4af1655aa9188c7",
            "e82399b14101a0b4",
            "c4af1655aa9188c7",
            "e82399b14101a0b4",
            "7fde394b8a023ddd",
            "1afce45c130e3173",
            "ed3b6f3edc4bc773",
            "369057367bdba359",
            "eb78933bf8e76a97",
        ]
    );
    assert_eq!(
        folded(128, 16, double).map(|h| format!("{h:016x}")),
        ["99fb120470673778", "5891c07b65f122d0"]
    );
    let mut h = [0; 6];
    for i in 0..1 << 20 {
        for (h, v) in h.iter_mut().zip(wide(i)) {
            *h = fold(*h, v);
        }
    }
    assert_eq!(
        h.map(|h| format!("{h:016x}")),
        [
            "ee30b49987125ac6",
            "cb54a0b674ee60e7",
            "c56b0d30ac83b226",
            "13d81a9253375d20",
            "d05d3ed05b9eaa76",
            "ddfc82a2c252700e",
        ]
    );
}

/// What `std` answers at the ends and at the two noughts.
#[test]
fn the_ends_are_as_the_standard_has_them() {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    let bits = |v: f32| v.to_bits();
    let (inf, nan) = (f32::INFINITY, f32::NAN);
    for (y, x, angle) in [
        (0.0, 1.0, 0.0),
        (-0.0, 1.0, -0.0),
        (0.0, -1.0, PI),
        (-0.0, -1.0, -PI),
        (0.0, 0.0, 0.0),
        (0.0, -0.0, PI),
        (-0.0, -0.0, -PI),
        (1.0, 0.0, FRAC_PI_2),
        (-1.0, -0.0, -FRAC_PI_2),
        (inf, inf, FRAC_PI_4),
        (-inf, -inf, -3.0 * FRAC_PI_4),
        (inf, -5.0, FRAC_PI_2),
        (5.0, -inf, PI),
        (-5.0, inf, -0.0),
        (nan, 1.0, nan),
        (1.0, nan, nan),
    ] {
        assert_eq!(bits(y.arctangent2(x)), bits(angle), "{y} {x}");
    }
    for v in [inf, -inf, nan] {
        let (s, c) = v.sine_cosine();
        assert!(s.is_nan() && c.is_nan() && v.tangent().is_nan());
        assert!(v.sine().is_nan() && v.cosine().is_nan());
        assert!(v.arcsine().is_nan() && v.arccosine().is_nan());
    }
    assert_eq!(bits((-0.0f32).sine()), bits(-0.0));
    assert_eq!(bits((-0.0f32).tangent()), bits(-0.0));
    assert_eq!(bits((-0.0f32).arcsine()), bits(-0.0));
    assert_eq!(bits((-inf).arctangent()), bits(-FRAC_PI_2));
    assert_eq!(bits((-inf).hypotenuse(nan)), bits(inf));
    assert!(nan.hypotenuse(1.0).is_nan() && nan.arctangent().is_nan());
    assert_eq!(bits(3e38f32.hypotenuse(4e37)), bits(3.026_549_2e38));
}
