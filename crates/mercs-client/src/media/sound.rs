use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mercs_audio::media::MediaPcm;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
pub struct Sound {
    pub pcm: Arc<Mutex<MediaPcm>>,
    _stream: Option<cpal::Stream>,
    failed: Arc<AtomicBool>,
}
impl Sound {
    pub fn available(&self) -> bool {
        self._stream.is_some() && !self.failed.load(Ordering::Relaxed)
    }
    pub fn new(gain: f32) -> Self {
        let pcm = Arc::new(Mutex::new(MediaPcm::default()));
        let failed = Arc::new(AtomicBool::new(false));
        let stream = (|| {
            let device = cpal::default_host().default_output_device()?;
            let supported = device.default_output_config().ok()?;
            let config = supported.config();
            let stream = match supported.sample_format() {
                cpal::SampleFormat::F32 => {
                    build::<f32>(&device, &config, pcm.clone(), failed.clone(), gain)
                }
                cpal::SampleFormat::I16 => {
                    build::<i16>(&device, &config, pcm.clone(), failed.clone(), gain)
                }
                cpal::SampleFormat::U16 => {
                    build::<u16>(&device, &config, pcm.clone(), failed.clone(), gain)
                }
                cpal::SampleFormat::I32 => {
                    build::<i32>(&device, &config, pcm.clone(), failed.clone(), gain)
                }
                _ => return None,
            }
            .ok()?;
            stream.play().ok()?;
            Some(stream)
        })();
        Self {
            pcm,
            failed,
            _stream: stream,
        }
    }
}
fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    pcm: Arc<Mutex<MediaPcm>>,
    failed: Arc<AtomicBool>,
    gain: f32,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    let mut scratch = Vec::new();
    device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            if crate::lifecycle::silence_if_off_screen(out) {
                return;
            }
            scratch.resize(out.len(), 0.0);
            pcm.lock()
                .unwrap_or_else(|e| e.into_inner())
                .render(&mut scratch, channels, rate);
            for (out, &sample) in out.iter_mut().zip(&scratch) {
                *out = T::from_sample((sample * gain).clamp(-1., 1.));
            }
        },
        move |e| {
            failed.store(true, Ordering::Relaxed);
            eprintln!("movie audio: {e}");
        },
        None,
    )
}
