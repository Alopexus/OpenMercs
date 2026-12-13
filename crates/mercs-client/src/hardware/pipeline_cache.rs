//! **The pipelines' compiled code kept on disk** (`MERCS_PIPELINE_CACHE`,
//! the android lane's phase B2): a Vulkan pipeline cache read when the
//! device comes up and written back once the load's pipelines are made, so
//! a later launch's driver finds its compiled shaders instead of compiling
//! them again.
//!
//! **Why** (the phone, 2026-11-28): Mali's driver keeps no shader cache of
//! its own for Vulkan, so every mission load compiled every pipeline again;
//! the main thread waited about 4 s of an 8.5 s load on the driver's
//! compiler (`mali-compiler`, and `cmpbe_v2_compile_multiple_shaders` under
//! a mutex). Desktop drivers keep their own caches, so there it buys little.
//!
//! - `MERCS_PIPELINE_CACHE=on`: the per-user cache folder
//!   (`%LOCALAPPDATA%\OpenMercs\pipeline-cache` on Windows,
//!   `$XDG_CACHE_HOME/openmercs/pipeline-cache` or `~/.cache/...` elsewhere,
//!   `$HOME` being the app's internal storage on Android); any other value
//!   but `off` names the folder. `off`: no cache, every pipeline made as
//!   before (`cache: None`).
//! - **Unset: `on` on Android, `off` everywhere else** (the owner,
//!   2026-11-28: a mission's load on his phone 8.3 s to 2.0 s once the cache
//!   is written, the flight unchanged; the desktop keeps its behaviour).
//! - The file is named by `wgpu::util::pipeline_cache_key` (the adapter's
//!   vendor and device); wgpu checks the data's header (its own version, the
//!   adapter, the driver's version) and starts empty where it does not
//!   match (`fallback`), so a driver update or another phone reads nothing
//!   stale.
//! - Written whole or not at all: a temporary file renamed over the last.
//!   Deleting it loses nothing but the next load's compiling.
//! - Every pipeline the hardware renderer makes goes through
//!   [`CachedPipelines`], which fills the descriptor's `cache` with the one
//!   held for that same device (a pipeline made on another device, a test's
//!   or the headset's, gets none).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// `MERCS_PIPELINE_CACHE=on|off|<folder>`.
pub const LEVER: &str = "MERCS_PIPELINE_CACHE";

/// What the lever asks.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Choice {
    Off,
    Folder(PathBuf),
}

fn choose(
    value: Option<&str>,
    android: bool,
    per_user: impl FnOnce() -> Option<PathBuf>,
) -> Choice {
    match value.map(str::trim) {
        None | Some("") if android => per_user().map_or(Choice::Off, Choice::Folder),
        None | Some("" | "off" | "0") => Choice::Off,
        Some("on" | "1") => per_user().map_or(Choice::Off, Choice::Folder),
        Some(folder) => Choice::Folder(PathBuf::from(folder)),
    }
}

/// The per-user cache folder, beside the dressing's and the textures'.
fn per_user_folder() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        if let Some(local) = var("LOCALAPPDATA") {
            return Some(local.join("OpenMercs").join("pipeline-cache"));
        }
    } else if cfg!(target_os = "macos")
        && let Some(home) = var("HOME")
    {
        return Some(home.join("Library/Caches/OpenMercs/pipeline-cache"));
    }
    if let Some(cache) = var("XDG_CACHE_HOME") {
        return Some(cache.join("openmercs").join("pipeline-cache"));
    }
    var("HOME").map(|home| home.join(".cache").join("openmercs").join("pipeline-cache"))
}

fn choice() -> &'static Choice {
    static CHOICE: OnceLock<Choice> = OnceLock::new();
    CHOICE.get_or_init(|| {
        choose(
            std::env::var(LEVER).ok().as_deref(),
            cfg!(target_os = "android"),
            per_user_folder,
        )
    })
}

/// The feature the device is asked for: the cache's, only where the lever
/// (or Android's default) asks it and the adapter offers it (Vulkan).
#[must_use]
pub fn wanted(adapter: &wgpu::Adapter) -> wgpu::Features {
    if *choice() == Choice::Off {
        return wgpu::Features::empty();
    }
    adapter.features() & wgpu::Features::PIPELINE_CACHE
}

/// The cache of the device that has it, and where it is written.
struct Held {
    device: wgpu::Device,
    cache: wgpu::PipelineCache,
    path: PathBuf,
    /// The bytes last read or written, so an unchanged cache is not
    /// written again.
    written: usize,
}

fn held() -> &'static Mutex<Option<Held>> {
    static HELD: Mutex<Option<Held>> = Mutex::new(None);
    &HELD
}

/// Ends the cache's hold when the device's owner goes: the cache is written
/// a last time (the pipelines made after the load's) and let go.
#[derive(Default)]
pub struct Guard {
    device: Option<wgpu::Device>,
}

impl Guard {
    /// No cache.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(device) = self.device.take() {
            save(&device, "the device let go");
            let mut held = held()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if held.as_ref().is_some_and(|h| h.device == device) {
                *held = None;
            }
        }
    }
}

/// The cache opened for a device just made: read from its file where there
/// is one, empty where not. Every pipeline made on this device from now on
/// takes it ([`CachedPipelines`]). Nothing under `off`, or where the device
/// lacks the feature.
pub fn open(device: &wgpu::Device, info: &wgpu::AdapterInfo) -> Guard {
    let Choice::Folder(folder) = choice() else {
        return Guard::none();
    };
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        println!(
            "pipeline cache: the device offers none ({:?}); every pipeline compiled at load ({LEVER})",
            info.backend
        );
        return Guard::none();
    }
    let Some(key) = wgpu::util::pipeline_cache_key(info) else {
        println!(
            "pipeline cache: no key for a {:?} adapter ({LEVER})",
            info.backend
        );
        return Guard::none();
    };
    let path = folder.join(format!("{key}.bin"));
    let data = std::fs::read(&path).ok();
    // SAFETY: the bytes are what `get_data` gave an earlier run, written
    // whole by `write` (a temporary file renamed); wgpu checks their header
    // against this adapter and driver and starts empty (`fallback`) where
    // they do not match.
    let cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("mercs-client pipelines"),
            data: data.as_deref(),
            fallback: true,
        })
    };
    let written = data.as_ref().map_or(0, Vec::len);
    match &data {
        Some(bytes) => println!(
            "pipeline cache: {} KiB read from {} ({LEVER})",
            bytes.len() / 1024,
            path.display()
        ),
        None => println!(
            "pipeline cache: none yet at {}, written once the load's pipelines are made ({LEVER})",
            path.display()
        ),
    }
    *held()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Held {
        device: device.clone(),
        cache,
        path,
        written,
    });
    Guard {
        device: Some(device.clone()),
    }
}

/// The cache held for this device, if any.
#[must_use]
pub fn of(device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
    let held = held()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    held.as_ref()
        .filter(|h| h.device == *device)
        .map(|h| h.cache.clone())
}

/// The cache written to its file if it has grown or changed size since it
/// was read or last written; `why` names the moment in the console.
pub fn save(device: &wgpu::Device, why: &str) {
    let mut held = held()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(h) = held.as_mut().filter(|h| h.device == *device) else {
        return;
    };
    let started = Instant::now();
    let Some(data) = h.cache.get_data() else {
        return;
    };
    if data.len() == h.written {
        return;
    }
    match write(&h.path, &data) {
        Ok(()) => {
            h.written = data.len();
            println!(
                "pipeline cache: {} KiB written to {} in {:.1} ms ({why})",
                data.len() / 1024,
                h.path.display(),
                started.elapsed().as_secs_f64() * 1e3
            );
        }
        Err(error) => println!(
            "pipeline cache: not written to {} ({error}; {why})",
            h.path.display()
        ),
    }
}

/// Whole or not at all: a temporary file beside the cache, renamed over it.
fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, data)?;
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

/// Pipelines made with the device's cache, where it has one; exactly
/// `create_render_pipeline` and `create_compute_pipeline` where it has not
/// (the lever off) or the descriptor names its own.
pub trait CachedPipelines {
    /// [`wgpu::Device::create_render_pipeline`] with the held cache.
    fn render_pipeline_cached(
        &self,
        descriptor: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline;
    /// [`wgpu::Device::create_compute_pipeline`] with the held cache.
    fn compute_pipeline_cached(
        &self,
        descriptor: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> wgpu::ComputePipeline;
}

impl CachedPipelines for wgpu::Device {
    fn render_pipeline_cached(
        &self,
        descriptor: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline {
        match of(self) {
            Some(cache) if descriptor.cache.is_none() => {
                let mut cached: wgpu::RenderPipelineDescriptor<'_> = descriptor.clone();
                cached.cache = Some(&cache);
                self.create_render_pipeline(&cached)
            }
            _ => self.create_render_pipeline(descriptor),
        }
    }

    fn compute_pipeline_cached(
        &self,
        descriptor: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> wgpu::ComputePipeline {
        match of(self) {
            Some(cache) if descriptor.cache.is_none() => {
                let mut cached: wgpu::ComputePipelineDescriptor<'_> = descriptor.clone();
                cached.cache = Some(&cache);
                self.create_compute_pipeline(&cached)
            }
            _ => self.create_compute_pipeline(descriptor),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_reads_on_off_and_a_folder() {
        let home = || Some(PathBuf::from("/home/pilot/.cache/openmercs/pipeline-cache"));
        let folder = Choice::Folder(PathBuf::from("/home/pilot/.cache/openmercs/pipeline-cache"));
        for android in [false, true] {
            assert_eq!(choose(Some("off"), android, home), Choice::Off);
            assert_eq!(choose(Some("on"), android, home), folder);
            assert_eq!(choose(Some("on"), android, || None), Choice::Off);
            assert_eq!(
                choose(Some("D:/caches/p"), android, home),
                Choice::Folder(PathBuf::from("D:/caches/p"))
            );
        }
    }

    #[test]
    fn unset_is_on_for_android_alone() {
        let home = || {
            Some(PathBuf::from(
                "/data/user/0/app/files/.cache/openmercs/pipeline-cache",
            ))
        };
        assert_eq!(choose(None, false, home), Choice::Off);
        assert_eq!(choose(Some(""), false, home), Choice::Off);
        assert_eq!(
            choose(None, true, home),
            Choice::Folder(PathBuf::from(
                "/data/user/0/app/files/.cache/openmercs/pipeline-cache"
            ))
        );
        assert_eq!(choose(Some(""), true, home), choose(None, true, home));
    }

    #[test]
    fn a_cache_is_written_whole_and_replaced() {
        let folder =
            std::env::temp_dir().join(format!("mercs-pipeline-cache-{}", std::process::id()));
        let path = folder.join("key.bin");
        write(&path, b"first").unwrap();
        write(&path, b"second, longer").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second, longer");
        let left: Vec<_> = std::fs::read_dir(&folder).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file is left beside the cache");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
