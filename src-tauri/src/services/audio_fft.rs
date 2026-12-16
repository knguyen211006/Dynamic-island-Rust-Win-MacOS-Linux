//! Live 16-Band Audio Visualizer FFT via native WASAPI Loopback (Windows) with safe stubs on macOS/Linux.
//!
//! - Uses a lightweight pure-Rust radix-2 Cooley-Tukey FFT (`FFT_SIZE = 512`) with Hann windowing.
//! - Logarithmic 16-band frequency grouping spanning 55 Hz .. 14 kHz, normalized to `0.0..1.0`.
//! - Emits `"audio-spectrum"` (`Vec<f32>`, len 16) at ~22 fps ONLY while audio peak > 0.002.
//! - Emits one final all-zero frame when silence begins, then idles with ~0% CPU.
//! - Automatically recovers from audio endpoint disconnects or default playback device switches.

use std::f32::consts::PI;
use tauri::AppHandle;

pub const FFT_SIZE: usize = 512;
pub const BAND_COUNT: usize = 16;
pub const SILENCE_PEAK_THRESHOLD: f32 = 0.002;

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f32,
    im: f32,
}

/// In-place iterative radix-2 Cooley-Tukey FFT. `buf.len()` must be a power of two.
fn fft_radix2(buf: &mut [Complex]) {
    let n = buf.len();
    if n <= 1 || !n.is_power_of_two() {
        return;
    }

    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    // Butterfly stages
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -2.0 * PI / (len as f32);
        let wlen = Complex {
            re: angle.cos(),
            im: angle.sin(),
        };
        let mut i = 0;
        while i < n {
            let mut w = Complex { re: 1.0, im: 0.0 };
            for k in 0..half {
                let u = buf[i + k];
                let t = buf[i + k + half];
                let v = Complex {
                    re: t.re * w.re - t.im * w.im,
                    im: t.re * w.im + t.im * w.re,
                };
                buf[i + k] = Complex {
                    re: u.re + v.re,
                    im: u.im + v.im,
                };
                buf[i + k + half] = Complex {
                    re: u.re - v.re,
                    im: u.im - v.im,
                };
                w = Complex {
                    re: w.re * wlen.re - w.im * wlen.im,
                    im: w.re * wlen.im + w.im * wlen.re,
                };
            }
            i += len;
        }
        len <<= 1;
    }
}

/// Computes a 16-band logarithmic magnitude spectrum normalized to `0.0..=1.0`, plus the raw peak amplitude.
pub fn compute_spectrum_16(samples: &[f32], sample_rate: u32) -> ([f32; BAND_COUNT], f32) {
    if samples.is_empty() || sample_rate == 0 {
        return ([0.0; BAND_COUNT], 0.0);
    }

    let mut peak: f32 = 0.0;
    let mut buf = [Complex::default(); FFT_SIZE];
    let take = samples.len().min(FFT_SIZE);
    let offset = samples.len().saturating_sub(take);
    let denom = (FFT_SIZE - 1) as f32;

    for (idx, slot) in buf.iter_mut().enumerate().take(take) {
        let s = samples[offset + idx];
        let a = s.abs();
        if a > peak {
            peak = a;
        }
        // Hann window reduces spectral leakage across bands.
        let win = 0.5 * (1.0 - (2.0 * PI * (idx as f32) / denom).cos());
        slot.re = s * win;
        slot.im = 0.0;
    }

    if peak <= SILENCE_PEAK_THRESHOLD {
        return ([0.0; BAND_COUNT], peak);
    }

    fft_radix2(&mut buf);

    let nyquist = (sample_rate as f32) * 0.5;
    let bin_hz = (sample_rate as f32) / (FFT_SIZE as f32);
    let min_hz = 55.0_f32.max(bin_hz);
    let max_hz = 14_000.0_f32.min(nyquist * 0.95).max(min_hz * 2.0);
    let ratio = (max_hz / min_hz).powf(1.0 / (BAND_COUNT as f32));
    let half_bins = FFT_SIZE / 2;

    let mut bands = [0.0f32; BAND_COUNT];
    for (b, out) in bands.iter_mut().enumerate() {
        let f0 = min_hz * ratio.powi(b as i32);
        let f1 = min_hz * ratio.powi((b + 1) as i32);
        let k0 = ((f0 / bin_hz).floor() as usize).clamp(1, half_bins - 1);
        let k1 = ((f1 / bin_hz).ceil() as usize).clamp(k0 + 1, half_bins);

        let mut energy = 0.0f32;
        for c in &buf[k0..k1] {
            let mag = (c.re * c.re + c.im * c.im).sqrt() / (FFT_SIZE as f32 * 0.25);
            if mag > energy {
                energy = mag;
            }
        }
        // Slight high-frequency tilt + perceptual dB-like log compression into 0..1.
        let tilt = 1.0 + (b as f32) * 0.09;
        let scaled = (energy * tilt * 3.8).max(0.0);
        let norm = (1.0 + scaled * 9.0).ln() / 10.0_f32.ln();
        *out = norm.clamp(0.0, 1.0);
    }

    (bands, peak)
}

pub fn start_audio_fft_loop(app: AppHandle) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::thread::Builder::new()
            .name("axiom-wasapi-fft".into())
            .spawn(move || windows_impl::run_loop(app));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{compute_spectrum_16, BAND_COUNT, FFT_SIZE, SILENCE_PEAK_THRESHOLD};
    use crate::platform::windows_cc::{device_enumerator, device_id, ComGuard};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Emitter};
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT,
        AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
        WAVEFORMATEXTENSIBLE, WAVE_FORMAT_PCM,
    };
    use windows::Win32::System::Com::{CoTaskMemFree, CLSCTX_ALL};

    const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
    const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: windows::core::GUID =
        windows::core::GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    const KSDATAFORMAT_SUBTYPE_PCM: windows::core::GUID =
        windows::core::GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

    enum SampleFmt {
        Float32,
        Pcm16,
    }

    pub fn run_loop(app: AppHandle) {
        let _com = ComGuard::new();
        loop {
            // If WASAPI fails (no audio device, unplugged, driver reset), wait quietly and retry.
            let _ = capture_session(&app);
            std::thread::sleep(Duration::from_millis(1500));
        }
    }

    fn capture_session(app: &AppHandle) -> Result<(), ()> {
        let en = device_enumerator().ok_or(())?;
        let dev = unsafe { en.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|_| ())? };
        let active_id = device_id(&dev).unwrap_or_default();

        let client: IAudioClient =
            unsafe { dev.Activate(CLSCTX_ALL, None).map_err(|_| ())? };
        let fmt_ptr = unsafe { client.GetMixFormat().map_err(|_| ())? };
        if fmt_ptr.is_null() {
            return Err(());
        }

        let (channels, sample_rate, sample_fmt) = unsafe {
            let wf = &*fmt_ptr;
            let ch = wf.nChannels.max(1) as usize;
            let sr = wf.nSamplesPerSec.max(8_000);
            let tag = wf.wFormatTag;
            let bits = wf.wBitsPerSample;
            let sfmt = if tag == WAVE_FORMAT_IEEE_FLOAT && bits == 32 {
                Some(SampleFmt::Float32)
            } else if tag == WAVE_FORMAT_PCM as u16 && bits == 16 {
                Some(SampleFmt::Pcm16)
            } else if tag == WAVE_FORMAT_EXTENSIBLE {
                let ext = &*(fmt_ptr as *const WAVEFORMATEXTENSIBLE);
                let sub = std::ptr::read_unaligned(std::ptr::addr_of!(ext.SubFormat));
                if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && bits == 32 {
                    Some(SampleFmt::Float32)
                } else if sub == KSDATAFORMAT_SUBTYPE_PCM && bits == 16 {
                    Some(SampleFmt::Pcm16)
                } else {
                    None
                }
            } else {
                None
            };
            (ch, sr, sfmt)
        };

        let init_res = unsafe {
            // 100ms buffer in 100-nanosecond units
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                1_000_000,
                0,
                fmt_ptr as *const WAVEFORMATEX,
                None,
            )
        };
        unsafe { CoTaskMemFree(Some(fmt_ptr as *const _)) };
        init_res.map_err(|_| ())?;
        let Some(sample_fmt) = sample_fmt else {
            return Err(());
        };

        let capture: IAudioCaptureClient = unsafe { client.GetService().map_err(|_| ())? };
        unsafe { client.Start().map_err(|_| ())? };

        let mut ring = vec![0.0f32; FFT_SIZE];
        let mut smoothed = [0.0f32; BAND_COUNT];
        let mut was_active = false;
        let mut silent_ticks: u32 = 0;
        let mut last_device_check = Instant::now();

        loop {
            std::thread::sleep(Duration::from_millis(45)); // ~22 fps

            // Periodically detect if the user switched the default audio device.
            if last_device_check.elapsed() >= Duration::from_secs(2) {
                last_device_check = Instant::now();
                if let Ok(cur_dev) = unsafe { en.GetDefaultAudioEndpoint(eRender, eConsole) } {
                    let cur_id = device_id(&cur_dev).unwrap_or_default();
                    if !cur_id.is_empty() && cur_id != active_id {
                        let _ = unsafe { client.Stop() };
                        if was_active {
                            let _ = app.emit("audio-spectrum", vec![0.0f32; BAND_COUNT]);
                        }
                        return Ok(());
                    }
                }
            }

            let mut got_audio_frames = false;
            let mut batch_peak = 0.0f32;

            loop {
                let next_len = match unsafe { capture.GetNextPacketSize() } {
                    Ok(n) => n,
                    Err(_) => {
                        let _ = unsafe { client.Stop() };
                        if was_active {
                            let _ = app.emit("audio-spectrum", vec![0.0f32; BAND_COUNT]);
                        }
                        return Err(());
                    }
                };
                if next_len == 0 {
                    break;
                }

                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut frames: u32 = 0;
                let mut flags: u32 = 0;
                if unsafe {
                    capture.GetBuffer(&mut data_ptr, &mut frames, &mut flags, None, None)
                }
                .is_err()
                {
                    let _ = unsafe { client.Stop() };
                    return Err(());
                }

                let is_silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0
                    || data_ptr.is_null()
                    || frames == 0;

                if !is_silent {
                    got_audio_frames = true;
                    let nframes = frames as usize;
                    let mut mono = Vec::with_capacity(nframes);
                    match sample_fmt {
                        SampleFmt::Float32 => {
                            let total = nframes * channels;
                            let slice = unsafe {
                                std::slice::from_raw_parts(data_ptr as *const f32, total)
                            };
                            for frame in slice.chunks_exact(channels) {
                                let sum: f32 = frame.iter().copied().sum();
                                let m = sum / (channels as f32);
                                if m.abs() > batch_peak {
                                    batch_peak = m.abs();
                                }
                                mono.push(m);
                            }
                        }
                        SampleFmt::Pcm16 => {
                            let total = nframes * channels;
                            let slice = unsafe {
                                std::slice::from_raw_parts(data_ptr as *const i16, total)
                            };
                            for frame in slice.chunks_exact(channels) {
                                let sum: f32 = frame.iter().map(|&s| (s as f32) / 32768.0).sum();
                                let m = sum / (channels as f32);
                                if m.abs() > batch_peak {
                                    batch_peak = m.abs();
                                }
                                mono.push(m);
                            }
                        }
                    }

                    if mono.len() >= FFT_SIZE {
                        let tail = &mono[mono.len() - FFT_SIZE..];
                        ring.copy_from_slice(tail);
                    } else if !mono.is_empty() {
                        let shift = mono.len();
                        ring.copy_within(shift..FFT_SIZE, 0);
                        ring[FFT_SIZE - shift..].copy_from_slice(&mono);
                    }
                }

                let _ = unsafe { capture.ReleaseBuffer(frames) };
            }

            if got_audio_frames && batch_peak > SILENCE_PEAK_THRESHOLD {
                silent_ticks = 0;
                let (raw_bands, peak) = compute_spectrum_16(&ring, sample_rate);
                if peak > SILENCE_PEAK_THRESHOLD {
                    for i in 0..BAND_COUNT {
                        let target = raw_bands[i];
                        // Fast attack, smooth release
                        smoothed[i] = if target > smoothed[i] {
                            smoothed[i] * 0.25 + target * 0.75
                        } else {
                            smoothed[i] * 0.65 + target * 0.35
                        };
                    }
                    let _ = app.emit("audio-spectrum", smoothed.to_vec());
                    was_active = true;
                    continue;
                }
            }

            if was_active {
                silent_ticks += 1;
                if silent_ticks >= 4 {
                    smoothed = [0.0; BAND_COUNT];
                    ring.fill(0.0);
                    let _ = app.emit("audio-spectrum", vec![0.0f32; BAND_COUNT]);
                    was_active = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_returns_all_zeros() {
        let quiet = vec![0.0005f32; FFT_SIZE];
        let (bands, peak) = compute_spectrum_16(&quiet, 48_000);
        assert!(peak < SILENCE_PEAK_THRESHOLD);
        assert!(bands.iter().all(|&b| b == 0.0));
    }

    #[test]
    fn sine_wave_concentrates_in_expected_band() {
        let sr = 48_000u32;
        let low_samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.6 * (2.0 * PI * 150.0 * (i as f32) / (sr as f32)).sin())
            .collect();
        let (low_bands, low_peak) = compute_spectrum_16(&low_samples, sr);
        assert!(low_peak > 0.5);
        let low_max_idx = low_bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!(low_max_idx <= 4, "150Hz should peak in low bands, got {low_max_idx}");

        let high_samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.6 * (2.0 * PI * 6_000.0 * (i as f32) / (sr as f32)).sin())
            .collect();
        let (high_bands, _) = compute_spectrum_16(&high_samples, sr);
        let high_max_idx = high_bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!(high_max_idx >= 11, "6kHz should peak in high bands, got {high_max_idx}");
        assert!(high_bands.iter().all(|&b| (0.0..=1.0).contains(&b)));
    }
}
