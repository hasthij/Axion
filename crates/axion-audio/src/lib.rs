//! Measures Discord's output loudness locally: WASAPI process-loopback capture of the
//! Discord process tree, reduced to K-weighted RMS (perceived loudness, ITU-R BS.1770) + raw
//! peak (dBFS) per ~50 ms block. Windows 10 2004+.

use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
};
use sysinfo::{ProcessRefreshKind, RefreshKind, System};
use wasapi::{initialize_mta, AudioClient, Direction, SampleType, StreamMode, WaveFormat};

const RATE: usize = 48_000;
const BLOCK_FRAMES: usize = RATE / 20; // 50 ms
const FLOOR_DB: f32 = -100.0;

#[derive(Debug, Clone, Copy)]
pub struct Level {
    pub rms_db: f32,
    pub peak_db: f32,
}

pub struct Capture {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Root process of `exe` (e.g. `DiscordCanary.exe`): the one whose parent is not the same exe,
/// so the capture includes its whole tree.
pub fn discord_pid(exe: &str) -> Option<u32> {
    let sys = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing())).ok()?;
    let is_it = |p: &sysinfo::Process| p.name().eq_ignore_ascii_case(exe);
    // Several parentless processes can exist (crashpad, stale renderer): take the one with most children.
    sys.processes()
        .values()
        .filter(|p| is_it(p) && !p.parent().and_then(|pp| sys.process(pp)).is_some_and(is_it))
        .max_by_key(|p| sys.processes().values().filter(|c| c.parent() == Some(p.pid())).count())
        .map(|p| p.pid().as_u32())
}

fn db(x: f32) -> f32 {
    if x <= 1e-5 { FLOOR_DB } else { 20.0 * x.log10() }
}

/// Second-order section, transposed direct form II.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    const fn new(b: [f64; 3], a: [f64; 2]) -> Self {
        Self { b, a, z: [0.0; 2] }
    }

    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// BS.1770 K-weighting at 48 kHz: a high shelf (head acoustics) then a ~38 Hz high-pass, so
/// rumble and plosives stop counting and speech presence counts like the ear hears it.
#[derive(Clone, Copy)]
struct KWeight([[Biquad; 2]; 2]);

impl KWeight {
    fn new() -> Self {
        let shelf = Biquad::new([1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]);
        let high_pass = Biquad::new([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]);
        Self([[shelf, high_pass]; 2])
    }

    fn tick(&mut self, channel: usize, x: f32) -> f32 {
        let [shelf, hp] = &mut self.0[channel & 1];
        hp.tick(shelf.tick(f64::from(x))) as f32
    }
}

/// Reduces interleaved stereo f32 frames to a [`Level`]; keeps filter state between blocks.
struct Meter(KWeight);

impl Meter {
    fn block(&mut self, bytes: &[u8]) -> Level {
        let (mut sum, mut peak, mut n) = (0f32, 0f32, 0usize);
        for (i, c) in bytes.chunks_exact(4).enumerate() {
            let s = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            let k = self.0.tick(i, s);
            sum += k * k;
            peak = peak.max(s.abs());
            n += 1;
        }
        Level { rms_db: db((sum / n.max(1) as f32).sqrt()), peak_db: db(peak) }
    }
}

/// Start capturing the Discord build running as `exe`. `on_level` runs on the capture thread once per 50 ms block.
pub fn start(exe: &str, on_level: impl Fn(Level) + Send + 'static) -> Result<Capture, String> {
    let pid = discord_pid(exe).ok_or_else(|| format!("{exe} not found"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let flag = stop.clone();
    let thread = std::thread::Builder::new()
        .name("axion-capture".into())
        .spawn(move || {
            if let Err(e) = run(pid, &flag, &on_level, &ready_tx) {
                let _ = ready_tx.send(Err(e));
            }
        })
        .map_err(|e| e.to_string())?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Capture { stop, thread: Some(thread) }),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("capture thread died".into()),
    }
}

fn run(
    pid: u32,
    stop: &AtomicBool,
    on_level: &impl Fn(Level),
    ready: &std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    initialize_mta().ok().map_err(|x| x.to_string())?;
    let fmt = WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None);
    let mut client = AudioClient::new_application_loopback_client(pid, true).map_err(|x| x.to_string())?;
    client
        .initialize_client(&fmt, Direction::Capture, StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 }, None)
        .map_err(|x| x.to_string())?;
    let event = client.set_get_eventhandle().map_err(|x| x.to_string())?;
    let cap = client.get_audiocaptureclient().map_err(|x| x.to_string())?;
    client.start_stream().map_err(|x| x.to_string())?;
    let _ = ready.send(Ok(()));

    let mut q: VecDeque<u8> = VecDeque::new();
    let block_bytes = BLOCK_FRAMES * 8; // 2 ch * f32
    let mut meter = Meter(KWeight::new());
    while !stop.load(Ordering::Relaxed) {
        if cap.get_next_packet_size().map_err(|x| x.to_string())?.unwrap_or(0) > 0 {
            cap.read_from_device_to_deque(&mut q).map_err(|x| x.to_string())?;
        }
        while q.len() >= block_bytes {
            let lv = meter.block(&q.make_contiguous()[..block_bytes]);
            q.drain(..block_bytes);
            on_level(lv);
        }
        // Silence yields no events on some setups; a timeout is normal, not an error.
        let _ = event.wait_for_event(200);
    }
    let _ = client.stop_stream();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level (dBFS RMS) of a stereo sine as the meter sees it, after the filters settle.
    fn sine_db(freq: f32, amp: f32) -> f32 {
        let mut meter = Meter(KWeight::new());
        let mut last = Level { rms_db: FLOOR_DB, peak_db: FLOOR_DB };
        for blk in 0..20 {
            let mut bytes = Vec::with_capacity(BLOCK_FRAMES * 8);
            for i in 0..BLOCK_FRAMES {
                let t = (blk * BLOCK_FRAMES + i) as f32 / RATE as f32;
                let s = amp * (2.0 * std::f32::consts::PI * freq * t).sin();
                bytes.extend_from_slice(&s.to_le_bytes());
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            last = meter.block(&bytes);
        }
        last.rms_db
    }

    fn gain_db(freq: f32) -> f32 {
        let amp = 0.5;
        sine_db(freq, amp) - db(amp / 2f32.sqrt())
    }

    #[test]
    fn mid_band_is_near_unity() {
        assert!(gain_db(1000.0).abs() < 1.2, "{}", gain_db(1000.0));
    }

    #[test]
    fn rumble_is_discounted() {
        assert!(gain_db(20.0) < -8.0, "{}", gain_db(20.0));
    }

    #[test]
    fn presence_band_is_boosted() {
        assert!(gain_db(4000.0) > 2.5, "{}", gain_db(4000.0));
    }

    #[test]
    fn silence_hits_the_floor_and_peak_stays_raw() {
        let mut m = Meter(KWeight::new());
        let l = m.block(&vec![0u8; BLOCK_FRAMES * 8]);
        assert_eq!((l.rms_db, l.peak_db), (FLOOR_DB, FLOOR_DB));
        let mut bytes = vec![0u8; BLOCK_FRAMES * 8];
        bytes[..4].copy_from_slice(&0.5f32.to_le_bytes());
        assert!((m.block(&bytes).peak_db - db(0.5)).abs() < 1e-3);
    }
}
