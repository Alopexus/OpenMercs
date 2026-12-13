//! Bounded texture data and mip generation; all GPU objects stay client-owned.
use super::super::Hardware;
use wgpu::util::DeviceExt;
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub format: wgpu::TextureFormat,
    pub bytes: Vec<u8>,
}
fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn srgb(v: f32) -> u8 {
    let v = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (v * 255.).round().clamp(0., 255.) as u8
}
fn half(v: u16) -> f32 {
    let e = (v >> 10) & 31;
    let m = v & 1023;
    if e == 0 {
        f32::from(m) * 2f32.powi(-24)
    } else {
        (1. + f32::from(m) / 1024.) * 2f32.powi(i32::from(e) - 15)
    }
}
pub fn encode_half(v: f32) -> u16 {
    let bits = v.clamp(0., 65504.).to_bits() + 0x1000;
    let e = ((bits >> 23) & 255) as i32 - 127 + 15;
    if e <= 0 {
        if e < -10 {
            0
        } else {
            (((bits & 0x7fffff) | 0x800000) >> (14 - e)) as u16
        }
    } else if e >= 31 {
        0x7bff
    } else {
        ((e as u16) << 10) | ((bits >> 13) & 1023) as u16
    }
}
impl Pixels {
    pub fn rgba(image: &image::RgbaImage, colour: bool) -> Self {
        let (w, h) = image.dimensions();
        let mut previous = image.as_raw().clone();
        let mut bytes = previous.clone();
        let (mut pw, mut ph) = (w, h);
        let mut levels = 1;
        let lut: Vec<_> = (0..256).map(|i| linear(i as u8)).collect();
        while pw > 1 || ph > 1 {
            let (nw, nh) = ((pw / 2).max(1), (ph / 2).max(1));
            let mut next = vec![0; (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let mut sum = 0.;
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let i = (((y * 2 + dy).min(ph - 1) * pw + (x * 2 + dx).min(pw - 1))
                                    * 4
                                    + c) as usize;
                                let v = previous[i];
                                sum += if colour && c < 3 {
                                    lut[v as usize]
                                } else {
                                    f32::from(v) / 255.
                                };
                            }
                        }
                        next[((y * nw + x) * 4 + c) as usize] = if colour && c < 3 {
                            srgb(sum * 0.25)
                        } else {
                            (sum * 63.75).round().clamp(0., 255.) as u8
                        };
                    }
                }
            }
            bytes.extend_from_slice(&next);
            previous = next;
            pw = nw;
            ph = nh;
            levels += 1;
        }
        Self {
            width: w,
            height: h,
            levels,
            format: if colour {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            bytes,
        }
    }
    pub fn hdr(data: &[u8]) -> Result<Self, String> {
        if data.len() < 8 {
            return Err("truncated HDR map".into());
        }
        let w = u32::from_le_bytes(data[..4].try_into().unwrap());
        let h = u32::from_le_bytes(data[4..8].try_into().unwrap());
        if w == 0 || h == 0 || w > 4096 || h > 4096 || data.len() != 8 + w as usize * h as usize * 8
        {
            return Err("invalid HDR map dimensions".into());
        }
        let mut previous = Vec::with_capacity(w as usize * h as usize * 4);
        for b in data[8..].chunks_exact(2) {
            let v = u16::from_le_bytes(b.try_into().unwrap());
            if v & 0x8000 != 0 || v & 0x7c00 == 0x7c00 {
                return Err("invalid HDR values".into());
            }
            previous.push(half(v));
        }
        let mut bytes = data[8..].to_vec();
        let (mut pw, mut ph) = (w, h);
        let mut levels = 1;
        while pw > 1 || ph > 1 {
            let (nw, nh) = ((pw / 2).max(1), (ph / 2).max(1));
            let mut next = vec![0.; (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let mut sum = 0.;
                        for dy in 0..2 {
                            for dx in 0..2 {
                                sum += previous[(((y * 2 + dy).min(ph - 1) * pw
                                    + (x * 2 + dx).min(pw - 1))
                                    * 4
                                    + c) as usize];
                            }
                        }
                        next[((y * nw + x) * 4 + c) as usize] = sum * 0.25;
                    }
                }
            }
            bytes.extend(next.iter().flat_map(|&v| encode_half(v).to_le_bytes()));
            previous = next;
            pw = nw;
            ph = nh;
            levels += 1;
        }
        Ok(Self {
            width: w,
            height: h,
            levels,
            format: wgpu::TextureFormat::Rgba16Float,
            bytes,
        })
    }
    pub fn constant(colour: [u8; 4], srgb: bool) -> Self {
        Self::rgba(
            &image::RgbaImage::from_pixel(1, 1, image::Rgba(colour)),
            srgb,
        )
    }
    pub fn upload(&self, h: &Hardware, label: &str) -> wgpu::Texture {
        h.gpu.device.create_texture_with_data(
            &h.gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: self.width,
                    height: self.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: self.levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &self.bytes,
        )
    }
}
pub struct Material {
    pub base: Pixels,
    pub normal: Pixels,
    pub orm: Pixels,
    pub light: Pixels,
    pub emission: Pixels,
    pub baked: bool,
    pub glass: bool,
    pub video: bool,
}
impl Material {
    pub fn simple(base: Option<&image::RgbaImage>) -> Self {
        Self {
            base: base.map_or_else(
                || Pixels::constant([255; 4], true),
                |i| Pixels::rgba(i, true),
            ),
            normal: Pixels::constant([128, 128, 255, 255], false),
            orm: Pixels::constant([255, 170, 0, 255], false),
            light: Pixels::constant([0, 0, 0, 255], false),
            emission: Pixels::constant([0, 0, 0, 255], false),
            baked: false,
            glass: false,
            video: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hdr_is_bounded_and_rejects_nan() {
        assert!(Pixels::hdr(&[0; 8]).is_err());
        let mut b = vec![];
        b.extend(1u32.to_le_bytes());
        b.extend(1u32.to_le_bytes());
        b.extend([0, 0x7c, 0, 0, 0, 0, 0, 0]);
        assert!(Pixels::hdr(&b).is_err());
    }
    #[test]
    fn mip_colours_are_averaged_in_linear_space() {
        let mut i = image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]));
        i.put_pixel(0, 0, image::Rgba([255; 4]));
        i.put_pixel(1, 0, image::Rgba([255; 4]));
        let p = Pixels::rgba(&i, true);
        assert_eq!(p.levels, 2);
        assert!((i16::from(p.bytes[16]) - 188).abs() <= 1);
    }
    #[test]
    fn positive_half_round_trip() {
        for v in [0., 0.0001, 0.5, 1., 17., 256., 65504.] {
            assert!((half(encode_half(v)) - v).abs() <= v * 0.001 + 0.00001);
        }
    }
}
