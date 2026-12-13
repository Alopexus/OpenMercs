//! **The shadow map's digest, layer by layer** (L12g): an engineering
//! instrument for "every shadow map unchanged". With
//! `MERCS_SHADOW_DIGEST=<file>` every layer a pass draws is copied out after
//! its casters ([`Digest::copy`]), read back before the next pass's casters
//! are encoded or as the device goes ([`Digest::read`]), and written to the
//! file as one UTF-8 JSON line a pass: the pass's number among those that
//! drew the map, and for each layer drawn its hash (64-bit, over the depth
//! texels' bits) and how many texels a caster wrote (depth under 1). Two
//! builds replaying one recording draw the same passes in the same order, so
//! their lines compare line for line: a hash that differs is a map that
//! differs, to the texel.
//!
//! `MERCS_SHADOW_DIGEST_DUMP=<folder>` with `MERCS_SHADOW_DIGEST_PASSES=<n,n,...>`
//! also writes those passes' layers whole, as raw little-endian `f32` rows
//! (`<folder>/<n>-<layer>.f32`, `size` by `size`), to find where two differ.
//!
//! **Off by default; never time a run with it.** Each read waits for the
//! device. Off, the map's texture is made as before (no copy usage) and
//! nothing here runs.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::Write as _;

/// `MERCS_SHADOW_DIGEST=<file>`: the lines go there.
pub const LEVER: &str = "MERCS_SHADOW_DIGEST";
/// `MERCS_SHADOW_DIGEST_DUMP=<folder>`: the chosen passes' layers, whole.
pub const DUMP_LEVER: &str = "MERCS_SHADOW_DIGEST_DUMP";
/// `MERCS_SHADOW_DIGEST_PASSES=<n,n,...>`: which passes the dump writes.
pub const PASSES_LEVER: &str = "MERCS_SHADOW_DIGEST_PASSES";

/// The file the lever names, if any.
#[must_use]
pub fn requested() -> Option<String> {
    std::env::var(LEVER)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// **The digest's state**: the device to read with, a buffer a layer, the
/// layers copied and not yet read, and where the lines go.
pub(super) struct Digest {
    device: wgpu::Device,
    size: u32,
    buffers: Vec<wgpu::Buffer>,
    pending: RefCell<Vec<u32>>,
    passes: RefCell<u64>,
    file: RefCell<std::fs::File>,
    dump: Option<(std::path::PathBuf, HashSet<u64>)>,
}

/// **A layer's hash**: FNV-1a's 64-bit step over its texels' bits, eight
/// bytes at a time, and the texels a caster wrote (depth under 1).
#[must_use]
pub fn hash(bytes: &[u8]) -> (u64, u64) {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut written = 0u64;
    for chunk in bytes.chunks_exact(8) {
        let word = u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]));
        h = (h ^ word).wrapping_mul(0x0000_0100_0000_01b3);
        for half in [word as u32, (word >> 32) as u32] {
            written += u64::from(f32::from_bits(half) < 1.0);
        }
    }
    (h, written)
}

impl Digest {
    /// The digest for a map of `layers` layers `size` texels a side, where
    /// the lever names a file it can write.
    pub(super) fn new(device: &wgpu::Device, size: u32, layers: u32) -> Option<Self> {
        let path = requested()?;
        let file = match std::fs::File::create(&path) {
            Ok(file) => file,
            Err(error) => {
                println!("shadow digest: could not write {path}: {error}");
                return None;
            }
        };
        let bytes = u64::from(size) * u64::from(size) * 4;
        let buffers = (0..layers)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow digest readback"),
                    size: bytes,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let dump = std::env::var(DUMP_LEVER)
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .map(|folder| {
                let passes = std::env::var(PASSES_LEVER)
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|n| n.trim().parse::<u64>().ok())
                    .collect();
                (std::path::PathBuf::from(folder), passes)
            });
        println!(
            "shadow digest (L12g): every drawn layer of the {size}-texel map hashed after its pass, to {path}{}",
            if dump.is_some() {
                format!(" ({DUMP_LEVER} writes the chosen passes' layers whole)")
            } else {
                String::new()
            }
        );
        Some(Self {
            device: device.clone(),
            size,
            buffers,
            pending: RefCell::new(Vec::new()),
            passes: RefCell::new(0),
            file: RefCell::new(file),
            dump,
        })
    }

    /// **Copy layer `layer` out** after its casters, in the pass's encoder.
    pub(super) fn copy(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        layer: u32,
    ) {
        let Some(buffer) = self.buffers.get(layer as usize) else {
            return;
        };
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::DepthOnly,
            },
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.size * 4),
                    rows_per_image: Some(self.size),
                },
            },
            wgpu::Extent3d {
                width: self.size,
                height: self.size,
                depth_or_array_layers: 1,
            },
        );
        self.pending.borrow_mut().push(layer);
    }

    /// **Read the layers copied since the last read**, waiting for the
    /// device, and write their line.
    pub(super) fn read(&self) {
        let layers = std::mem::take(&mut *self.pending.borrow_mut());
        if layers.is_empty() {
            return;
        }
        let pass = {
            let mut n = self.passes.borrow_mut();
            *n += 1;
            *n
        };
        let mut entries = Vec::with_capacity(layers.len());
        for layer in layers {
            let Some(buffer) = self.buffers.get(layer as usize) else {
                continue;
            };
            let slice = buffer.slice(..);
            if let Err(reason) =
                super::super::gpu_wait::map_read(&self.device, slice, "reading the shadow digest")
            {
                println!("shadow digest: {reason}");
                continue;
            }
            {
                let data = slice.get_mapped_range();
                let (h, written) = hash(&data);
                entries.push(format!(
                    "{{\"layer\":{layer},\"hash\":\"{h:016x}\",\"written\":{written}}}"
                ));
                if let Some((folder, passes)) = &self.dump
                    && passes.contains(&pass)
                {
                    let path = folder.join(format!("{pass}-{layer}.f32"));
                    if let Err(error) = std::fs::write(&path, &data[..]) {
                        println!("shadow digest: could not write {}: {error}", path.display());
                    }
                }
            }
            buffer.unmap();
        }
        let _ = writeln!(
            self.file.borrow_mut(),
            "{{\"pass\":{pass},\"layers\":[{}]}}",
            entries.join(",")
        );
    }
}

impl Drop for Digest {
    fn drop(&mut self) {
        self.read();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_tells_one_texel_apart_and_counts_the_written() {
        let texels =
            |values: &[f32]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
        let clear = texels(&[1.0, 1.0, 1.0, 1.0]);
        let one = texels(&[1.0, 0.5, 1.0, 1.0]);
        let other = texels(&[1.0, 0.5000001, 1.0, 1.0]);
        let (h0, w0) = hash(&clear);
        let (h1, w1) = hash(&one);
        let (h2, w2) = hash(&other);
        assert_eq!((w0, w1, w2), (0, 1, 1));
        assert_ne!(h0, h1);
        assert_ne!(h1, h2, "the control: one texel's last bit moves the hash");
        assert_eq!(hash(&one), (h1, w1), "the same texels hash the same");
    }
}
