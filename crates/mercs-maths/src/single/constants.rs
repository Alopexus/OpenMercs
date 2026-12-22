//! Made by `tools/maths/coefficients.py`; do not edit.

/// sin x = x + x^3 p(x^2), to an eighth of a turn. Largest relative error 2^-55.5.
pub const S: [f64; 6] = [
    f64::from_bits(0xbfc5_5555_5555_5555),
    f64::from_bits(0x3f81_1111_1111_0bb2),
    f64::from_bits(0xbf2a_01a0_19e8_3aa2),
    f64::from_bits(0x3ec7_1de3_7968_9090),
    f64::from_bits(0xbe5a_e600_b01a_40cc),
    f64::from_bits(0x3de5_e0b1_995f_429a),
];
/// cos x = 1 - x^2 / 2 + x^4 p(x^2), to an eighth of a turn. Largest relative error 2^-59.5.
pub const C: [f64; 6] = [
    f64::from_bits(0x3fa5_5555_5555_5555),
    f64::from_bits(0xbf56_c16c_16c1_6967),
    f64::from_bits(0x3efa_01a0_19f4_eafa),
    f64::from_bits(0xbe92_7e4f_a17d_9864),
    f64::from_bits(0x3e21_eeb6_8e8b_2372),
    f64::from_bits(0xbda9_07da_304c_e77b),
];
/// atan x = x + x^3 p(x^2), to an eighth. Largest relative error 2^-56.9.
pub const AT: [f64; 6] = [
    f64::from_bits(0xbfd5_5555_5555_554d),
    f64::from_bits(0x3fc9_9999_9998_63cf),
    f64::from_bits(0xbfc2_4924_8ec9_a266),
    f64::from_bits(0x3fbc_71bf_b506_9a47),
    f64::from_bits(0xbfb7_4245_0e4e_232f),
    f64::from_bits(0x3fb2_e7ab_9401_d1d6),
];
/// asin x = x + x^3 p(x^2), to a half. Largest relative error 2^-57.4.
pub const AS: [f64; 13] = [
    f64::from_bits(0x3fc5_5555_5555_5556),
    f64::from_bits(0x3fb3_3333_3333_2eca),
    f64::from_bits(0x3fa6_db6d_b6e3_1f13),
    f64::from_bits(0x3f9f_1c71_c1db_0623),
    f64::from_bits(0x3f96_e8bb_1c82_09a2),
    f64::from_bits(0x3f91_c4d3_5cf9_5421),
    f64::from_bits(0x3f8c_9cf0_7674_736a),
    f64::from_bits(0x3f87_8265_1caa_6547),
    f64::from_bits(0x3f85_2420_b04b_37be),
    f64::from_bits(0x3f76_5a9c_4dfc_f8b2),
    f64::from_bits(0x3f91_d189_4083_14ee),
    f64::from_bits(0xbf8e_6aaa_8a0a_04cc),
    f64::from_bits(0x3f9d_72b2_bc81_55f8),
];
/// The angles whose tangents are 1/4, 1/2 and 13/16, each with what `f64` leaves over.
pub const ACROSS: [(f64, f64); 3] = [
    (
        f64::from_bits(0x3fcf_5b75_f92c_80dd),
        f64::from_bits(0x3c68_ab6e_3cf7_afbd),
    ),
    (
        f64::from_bits(0x3fdd_ac67_0561_bb4f),
        f64::from_bits(0x3c7a_2b7f_222f_65e2),
    ),
    (
        f64::from_bits(0x3fe5_d589_8716_9b18),
        f64::from_bits(0x3c60_028e_4bc5_e7ca),
    ),
];
/// Sixty-four noughts, then the bits of 2/pi.
pub const TWO_OVER_PI: [u64; 21] = [
    0x0000_0000_0000_0000,
    0xa2f9_836e_4e44_1529,
    0xfc27_57d1_f534_ddc0,
    0xdb62_9599_3c43_9041,
    0xfe51_63ab_debb_c561,
    0xb724_6e3a_424d_d2e0,
    0x0649_2eea_09d1_921c,
    0xfe1d_eb1c_b129_a73e,
    0xe882_35f5_2ebb_4484,
    0xe99c_7026_b45f_7e41,
    0x3991_d639_8353_39f4,
    0x9c84_5f8b_bdf9_283b,
    0x1ff8_97ff_de05_980f,
    0xef2f_118b_5a0a_6d1f,
    0x6d36_7ecf_27cb_09b7,
    0x4f46_3f66_9e5f_ea2d,
    0x7527_bac7_ebe5_f17b,
    0x3d07_39f7_8a52_92ea,
    0x6bfb_5fb1_1f8d_5d08,
    0x5603_3046_fc7b_6bab,
    0xf0cf_bc20_9af4_361d,
];
