//! **A flight's GPU timers never wait on the GPU** (B11), on a GPU kept
//! busy: the owner's stutters were read as the trace waiting on the timers'
//! results (`trace_gpu`, the thread off the processor); this shows the
//! timers' frame end does not wait, and that the measure could see it if
//! it did.

use super::*;
use crate::hardware::gpu_wait;
use crate::hardware::test_gate;

/// **A GPU test that hangs is aborted** after two minutes rather than left
/// holding the GPU.
struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(test: &'static str) -> Watchdog {
    const LIMIT: Duration = Duration::from_secs(120);
    let (done, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
            eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
            std::process::abort();
        }
    });
    Watchdog(done)
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// A device with timestamp queries inside encoders, or `None` where the
/// adapter has none, or is a software rasteriser. **A software rasteriser
/// is no busy GPU**: it draws on the processor, a submission's work is done
/// by the time the calls around it return, and so every frame "waits" by
/// this test's measure (Mesa's llvmpipe on Linux: five of six frames, each
/// begin 260 ms). The test's premise is a GPU working beside the processor.
fn timestamp_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    // **The instance is kept for the process's life.** Dropping the last
    // one unloads the driver, and a driver unloaded while the thread that
    // called it is ending leaves that thread's exit running the driver's
    // code where nothing is mapped: Mesa's llvmpipe (23.2) ended the whole
    // test run with a segmentation fault just after this test returned.
    static KEPT: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();
    let instance = KEPT.get_or_init(super::super::instance);
    let (adapter, _) = super::super::request_adapter(instance, None).ok()?;
    if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return None;
    }
    let needed = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if !adapter.features().contains(needed) {
        return None;
    }
    gpu_wait::bounded(
        "bringing the timers' test device up",
        gpu_wait::bring_up_deadline(),
        || {
            super::super::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("gpu timer wait test"),
                required_features: needed,
                ..wgpu::DeviceDescriptor::default()
            }))
        },
    )
    .ok()
}

/// **The GPU kept busy**: `triangles` of the hold's full-target triangles
/// submitted on their own.
fn busy(device: &wgpu::Device, queue: &wgpu::Queue, hold: &Hold, triangles: u32) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("busy"),
    });
    hold.draw(&mut encoder, triangles);
    queue.submit([encoder.finish()]);
}

/// What one flight frame's timer calls did.
struct Frame {
    /// The wall time of the frame's begin and end on the CPU.
    took: Duration,
    /// The frame's number, where it was timed.
    frame: Option<u64>,
    /// The frames whose timings came back at its end.
    arrived: Vec<u64>,
    /// Where the time went, for a failure's message: the begin, the end's
    /// encoder and submit, the end's poll, the rest of the end.
    split: [Duration; 4],
}

/// **One flight frame** on the timers: begun, a submission of `triangles`
/// hold triangles inside it (the busy GPU), its end with `poll`.
fn flight_frame(
    timer: &GpuTimer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    hold: &Hold,
    triangles: u32,
    poll: fn(&wgpu::Device),
) -> Frame {
    let begun = Instant::now();
    timer.begin_frame_on(device, queue);
    let mut took = begun.elapsed();
    let begin = took;
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("flight frame"),
    });
    timer.open(&mut encoder, Part::World);
    hold.draw(&mut encoder, triangles);
    timer.close(&mut encoder);
    queue.submit([encoder.finish()]);
    let at = Instant::now();
    let ended = timer.end_flight_on(device, queue, poll);
    let end = at.elapsed();
    took += end;
    let since = |from: Instant, to: Option<Instant>| to.map_or(Duration::ZERO, |to| to - from);
    let submit = since(at, ended.moments.submitted);
    let polled = since(at, ended.moments.polled).saturating_sub(submit);
    Frame {
        took,
        frame: ended.frame,
        arrived: ended.timed.iter().map(|t| t.frame).collect(),
        split: [begin, submit, polled, end.saturating_sub(submit + polled)],
    }
}

/// The control's poll: the device waited on until its queue is done.
fn poll_waiting(device: &wgpu::Device) {
    let _ = gpu_wait::poll_wait(device, "the timers' control waiting on the device");
}

/// **A flight's timers never wait on a busy GPU** (B11). Each frame's
/// submission holds the GPU some 150 ms or more (the hold's triangles,
/// sized here); six frames run back to back. Their frame begins and ends
/// return in a small part of that (no wait: 0 a frame); no frame's timings
/// come back at its own end, those of the first four (the ring's sets) come
/// back at a later end once the GPU is done, and the two frames that found
/// every set in flight go untimed and are counted lost. **The control**:
/// the same frames with the frame end's poll waiting on the device (what a
/// blocking harvest would do) take the GPU's time at every end (1 wait a
/// frame), so the measure sees a wait where there is one. Printed: the busy
/// GPU's time and each frame's timer calls, both ways.
#[test]
fn a_flights_timers_never_wait_on_a_busy_gpu() {
    // **The GPU to itself** (`hardware::test_gate`): the sizing of the busy
    // GPU and the frames' wall times are read against the GPU's own time, so
    // no other test's device may be at work beside them. Held to the end,
    // also through a panic. `MERCS_TEST_TIMER_GATE=shared` takes it shared
    // as any device test does, the way the test ran before the gate.
    let _gate = test_gate::for_the_wait_test();
    let _watchdog = watchdog("a_flights_timers_never_wait_on_a_busy_gpu");
    let Some((device, queue)) = timestamp_device() else {
        eprintln!("no hardware adapter with timestamp queries inside encoders; skipped");
        return;
    };
    let hold = Hold::new(&device);
    // **The busy GPU, sized**: the hold's triangles doubled until one
    // submission takes 150 ms.
    let mut triangles = 32_u32;
    let busy_for = loop {
        busy(&device, &queue, &hold, triangles);
        let at = Instant::now();
        gpu_wait::poll_wait(&device, "sizing the busy GPU").expect("the GPU finishes");
        let took = at.elapsed();
        if took >= Duration::from_millis(150) || triangles >= 1 << 20 {
            break took;
        }
        triangles *= 2;
    };
    assert!(
        busy_for >= Duration::from_millis(150),
        "the GPU is kept busy: {busy_for:?} at {triangles} triangles"
    );
    let waited = |frames: &[Frame]| frames.iter().filter(|f| f.took >= busy_for / 2).count();
    let mut lines = Vec::new();
    // **Never waiting** (the flight's own poll).
    let timer = GpuTimer::build_at(&device, &queue, true, Level::Parts);
    assert!(timer.on() && timer.flight, "a flight's timers");
    let frames: Vec<Frame> = (0..6)
        .map(|_| flight_frame(&timer, &device, &queue, &hold, triangles, poll_now))
        .collect();
    gpu_wait::poll_wait(&device, "the test waiting for its frames").expect("the GPU finishes");
    let later = timer.end_flight_on(&device, &queue, poll_now);
    let later: Vec<u64> = later.timed.iter().map(|t| t.frame).collect();
    for (k, f) in frames.iter().enumerate() {
        lines.push(format!(
            "b11 gpu timers: never waiting: frame {} (timed as {:?}): its begin and end {:.2} ms; came back at its end {:?}",
            k + 1,
            f.frame,
            f.took.as_secs_f64() * 1e3,
            f.arrived
        ));
    }
    lines.push(format!(
        "b11 gpu timers: never waiting: once the GPU is done, a later end takes {later:?}; {} frames lost (every set in flight)",
        timer.lost.get()
    ));
    let ms = |d: Duration| format!("{:.1}", d.as_secs_f64() * 1e3);
    assert_eq!(
        waited(&frames),
        0,
        "no frame's timer calls wait on the GPU (the busy GPU {} ms at {triangles} triangles; each frame's begin, end's submit, end's poll, end's rest, in ms: {:?})",
        ms(busy_for),
        frames.iter().map(|f| f.split.map(ms)).collect::<Vec<_>>()
    );
    for f in &frames {
        if let Some(n) = f.frame {
            assert!(
                !f.arrived.contains(&n),
                "a frame's timings come back at a later frame's end"
            );
        }
    }
    assert_eq!(
        frames.iter().filter(|f| f.frame.is_some()).count(),
        RING,
        "the ring's sets time the first frames (the busy GPU {} ms at {triangles} triangles; each frame's timed number and its begin, end's submit, end's poll, end's rest, in ms: {:?})",
        ms(busy_for),
        frames
            .iter()
            .map(|f| (f.frame, f.split.map(ms)))
            .collect::<Vec<_>>()
    );
    let timed: Vec<u64> = frames.iter().filter_map(|f| f.frame).collect();
    let mut back: Vec<u64> = frames.iter().flat_map(|f| f.arrived.clone()).collect();
    back.extend(&later);
    back.sort_unstable();
    assert_eq!(back, timed, "every timed frame's timings come back");
    assert_eq!(
        timer.lost.get(),
        2,
        "the frames that found every set in flight are counted"
    );
    // **The control**: the frame end's poll waits on the device.
    let control = GpuTimer::build_at(&device, &queue, true, Level::Parts);
    let frames: Vec<Frame> = (0..3)
        .map(|_| flight_frame(&control, &device, &queue, &hold, triangles, poll_waiting))
        .collect();
    for (k, f) in frames.iter().enumerate() {
        lines.push(format!(
            "b11 gpu timers: the control, waiting: frame {} (timed as {:?}): its begin and end {:.2} ms; came back at its end {:?}",
            k + 1,
            f.frame,
            f.took.as_secs_f64() * 1e3,
            f.arrived
        ));
    }
    lines.push(format!(
        "b11 gpu timers: the busy GPU {:.1} ms a frame ({triangles} hold triangles); a wait is a frame's timer calls over half of it",
        busy_for.as_secs_f64() * 1e3
    ));
    for line in &lines {
        println!("{line}");
    }
    assert_eq!(
        waited(&frames),
        frames.len(),
        "the control: a waiting poll waits on the GPU every frame"
    );
}
