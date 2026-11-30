//! Key sounds. Off by default.
//!
//! The sounds are synthesised, not sampled: a few milliseconds of shaped noise and a damped
//! tone per key, so there are no audio files to bundle or license and the pitch can follow
//! the typist's heat. Output goes to whatever the platform has: cpal on macOS and Windows,
//! Rune's PCM output on Linux, WebAudio in a browser. If no output opens, the app is simply
//! silent.

use std::collections::HashMap;
use std::sync::Arc;

use runetype_core::{Rng, SoundPack};

/// What kind of key was pressed, which picks the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tap {
    Key,
    Space,
    Delete,
    Error,
}

/// How many pitch steps heat is quantised to, so samples can be cached.
const HEAT_STEPS: u8 = 4;

/// One damped partial of a sound.
struct Tone {
    hz: f32,
    /// Seconds for the tone to fall to about a third.
    decay: f32,
    gain: f32,
}

/// A sound's recipe: a burst of noise for the strike, and tones for the body.
struct Recipe {
    noise_gain: f32,
    noise_decay: f32,
    /// One-pole low-pass on the noise, `0.0..1.0`: lower is duller.
    noise_tone: f32,
    tones: &'static [Tone],
    seconds: f32,
}

fn recipe(pack: SoundPack, tap: Tap) -> Option<Recipe> {
    let r = |noise_gain, noise_decay, noise_tone, tones, seconds| Recipe { noise_gain, noise_decay, noise_tone, tones, seconds };
    Some(match (pack, tap) {
        // `Theme` is resolved to a real pack before synthesis (`State::sound_pack`).
        (SoundPack::Off | SoundPack::Theme, _) => return None,
        // Thock: deep and soft, the sound of a heavy keycap bottoming out.
        (SoundPack::Thock, Tap::Key) => r(0.35, 0.006, 0.18, &[Tone { hz: 115.0, decay: 0.034, gain: 0.62 }], 0.12),
        (SoundPack::Thock, Tap::Space) => r(0.32, 0.010, 0.14, &[Tone { hz: 82.0, decay: 0.060, gain: 0.72 }], 0.19),
        (SoundPack::Thock, Tap::Delete) => r(0.25, 0.005, 0.16, &[Tone { hz: 150.0, decay: 0.024, gain: 0.40 }], 0.09),
        (SoundPack::Thock, Tap::Error) => r(0.20, 0.016, 0.10, &[Tone { hz: 70.0, decay: 0.075, gain: 0.68 }], 0.2),
        // Stone: a hard, dry tap with a short high ring, like a chisel mark.
        (SoundPack::Stone, Tap::Key) => {
            r(0.70, 0.003, 0.90, &[Tone { hz: 3100.0, decay: 0.006, gain: 0.20 }, Tone { hz: 720.0, decay: 0.012, gain: 0.26 }], 0.05)
        }
        (SoundPack::Stone, Tap::Space) => {
            r(0.60, 0.005, 0.70, &[Tone { hz: 1900.0, decay: 0.009, gain: 0.18 }, Tone { hz: 430.0, decay: 0.022, gain: 0.34 }], 0.08)
        }
        (SoundPack::Stone, Tap::Delete) => r(0.40, 0.003, 0.80, &[Tone { hz: 2400.0, decay: 0.005, gain: 0.14 }], 0.04),
        (SoundPack::Stone, Tap::Error) => r(0.45, 0.012, 0.25, &[Tone { hz: 160.0, decay: 0.050, gain: 0.55 }], 0.14),
        // Synth: no strike at all, just a clean two-partial blip.
        (SoundPack::Synth, Tap::Key) => {
            r(0.0, 0.004, 0.5, &[Tone { hz: 880.0, decay: 0.022, gain: 0.34 }, Tone { hz: 1760.0, decay: 0.012, gain: 0.14 }], 0.09)
        }
        (SoundPack::Synth, Tap::Space) => {
            r(0.0, 0.004, 0.5, &[Tone { hz: 440.0, decay: 0.034, gain: 0.40 }, Tone { hz: 880.0, decay: 0.018, gain: 0.14 }], 0.12)
        }
        (SoundPack::Synth, Tap::Delete) => r(0.0, 0.004, 0.5, &[Tone { hz: 660.0, decay: 0.016, gain: 0.26 }], 0.07),
        (SoundPack::Synth, Tap::Error) => {
            r(0.0, 0.004, 0.5, &[Tone { hz: 196.0, decay: 0.060, gain: 0.46 }, Tone { hz: 207.0, decay: 0.060, gain: 0.30 }], 0.18)
        }
        // Click: a light, bright tick.
        (SoundPack::Click, Tap::Key) => r(0.50, 0.004, 0.75, &[Tone { hz: 2300.0, decay: 0.010, gain: 0.22 }], 0.05),
        (SoundPack::Click, Tap::Space) => r(0.45, 0.006, 0.55, &[Tone { hz: 1300.0, decay: 0.016, gain: 0.28 }], 0.07),
        (SoundPack::Click, Tap::Delete) => r(0.30, 0.004, 0.60, &[Tone { hz: 1700.0, decay: 0.009, gain: 0.16 }], 0.05),
        (SoundPack::Click, Tap::Error) => r(0.25, 0.010, 0.20, &[Tone { hz: 190.0, decay: 0.040, gain: 0.55 }], 0.12),
        // Typewriter: a strike with a low body, and a longer thunk for the space bar.
        (SoundPack::Typewriter, Tap::Key) => {
            r(0.75, 0.007, 0.45, &[Tone { hz: 150.0, decay: 0.030, gain: 0.50 }, Tone { hz: 900.0, decay: 0.012, gain: 0.14 }], 0.11)
        }
        (SoundPack::Typewriter, Tap::Space) => {
            r(0.60, 0.012, 0.30, &[Tone { hz: 95.0, decay: 0.055, gain: 0.65 }, Tone { hz: 420.0, decay: 0.020, gain: 0.12 }], 0.18)
        }
        (SoundPack::Typewriter, Tap::Delete) => r(0.45, 0.006, 0.35, &[Tone { hz: 210.0, decay: 0.022, gain: 0.30 }], 0.09),
        (SoundPack::Typewriter, Tap::Error) => r(0.30, 0.018, 0.12, &[Tone { hz: 80.0, decay: 0.070, gain: 0.70 }], 0.2),
    })
}

/// A key sound as mono samples in `-1.0..=1.0` at `rate` hertz. `heat` (`0.0..=1.0`) raises
/// the pitch by up to a semitone and a half, so a fast clean run sounds a little brighter.
/// The same arguments always give the same samples.
pub fn synthesize(pack: SoundPack, tap: Tap, heat: f32, rate: u32) -> Vec<f32> {
    let Some(recipe) = recipe(pack, tap) else { return Vec::new() };
    // Errors keep their dull pitch: they should not sound rewarding.
    let pitch = if tap == Tap::Error { 1.0 } else { 1.0 + 0.09 * heat.clamp(0.0, 1.0) };
    let rate_f = rate as f32;
    let n = (recipe.seconds * rate_f) as usize;
    let mut rng = Rng::new(0x5eed ^ (tap as u64) << 8 ^ (pack as u64));
    let mut low = 0.0f32;
    // The filter coefficient is tuned at 48 kHz; scale it so the tone holds at other rates.
    let alpha = (recipe.noise_tone * 48_000.0 / rate_f).clamp(0.01, 1.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / rate_f;
        let white = rng.unit() as f32 * 2.0 - 1.0;
        low += alpha * (white - low);
        let mut v = low * recipe.noise_gain * (-t / recipe.noise_decay).exp();
        for tone in recipe.tones {
            v += (std::f32::consts::TAU * tone.hz * pitch * t).sin() * tone.gain * (-t / tone.decay).exp();
        }
        // A one-millisecond fade in and a fade out over the tail, so nothing clicks at the edges.
        let attack = (t / 0.001).min(1.0);
        let release = ((n - i) as f32 / (0.004 * rate_f)).min(1.0);
        out.push((v * attack * release).clamp(-1.0, 1.0));
    }
    out
}

/// Plays key sounds. Opens the audio output the first time a sound is asked for.
#[derive(Default)]
pub struct Sound {
    /// Never open an output or play: headless runs and tests.
    pub muted: bool,
    backend: Option<backend::Output>,
    /// Opening failed once; don't retry on every key.
    failed: bool,
    cache: HashMap<(SoundPack, Tap, u8), Arc<[f32]>>,
}

impl Sound {
    /// Plays the sound for `tap` in `pack`. Returns at once; mixing happens off this thread.
    pub fn key(&mut self, tap: Tap, pack: SoundPack, heat: f32) {
        if matches!(pack, SoundPack::Off | SoundPack::Theme) || self.muted || self.failed {
            return;
        }
        if self.backend.is_none() {
            match backend::Output::open() {
                Some(output) => self.backend = Some(output),
                None => {
                    self.failed = true;
                    return;
                }
            }
        }
        let Some(output) = self.backend.as_mut() else { return };
        let rate = output.rate();
        let step = (heat.clamp(0.0, 1.0) * f32::from(HEAT_STEPS)).round() as u8;
        let samples = self
            .cache
            .entry((pack, tap, step))
            .or_insert_with(|| synthesize(pack, tap, f32::from(step) / f32::from(HEAT_STEPS), rate).into())
            .clone();
        output.play(samples);
    }

    /// Whether sound can't be played here (no output device, or an unsupported platform).
    pub fn unavailable(&self) -> bool {
        self.failed
    }
}

/// macOS and Windows: a cpal output stream mixing whatever voices are live.
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod backend {
    use std::sync::{Arc, Mutex};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

    /// A sound being played: its samples and how far in it is.
    type Voices = Arc<Mutex<Vec<(Arc<[f32]>, usize)>>>;
    /// More simultaneous voices than fingers; beyond it the oldest is dropped.
    const MAX_VOICES: usize = 12;

    pub struct Output {
        voices: Voices,
        rate: u32,
        // Dropping the stream stops it, so it lives as long as the output.
        _stream: cpal::Stream,
    }

    fn build<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, voices: Voices) -> Option<cpal::Stream> {
        let channels = usize::from(config.channels).max(1);
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                    // The audio thread must not wait: if the UI thread holds the lock this
                    // instant, play silence for one buffer rather than block.
                    let mut live = voices.try_lock().ok();
                    for frame in data.chunks_mut(channels) {
                        let mut mix = 0.0f32;
                        if let Some(live) = live.as_mut() {
                            for (samples, at) in live.iter_mut() {
                                if let Some(v) = samples.get(*at) {
                                    mix += v;
                                    *at += 1;
                                }
                            }
                        }
                        let value = T::from_sample(mix.clamp(-1.0, 1.0) * 0.6);
                        frame.fill(value);
                    }
                    if let Some(live) = live.as_mut() {
                        live.retain(|(samples, at)| *at < samples.len());
                    }
                },
                |_| {},
                None,
            )
            .ok()
    }

    impl Output {
        pub fn open() -> Option<Output> {
            let device = cpal::default_host().default_output_device()?;
            let supported = device.default_output_config().ok()?;
            let format = supported.sample_format();
            let config: StreamConfig = supported.into();
            let rate = config.sample_rate;
            let voices: Voices = Arc::new(Mutex::new(Vec::with_capacity(MAX_VOICES)));
            let stream = match format {
                SampleFormat::F32 => build::<f32>(&device, config, voices.clone()),
                SampleFormat::I16 => build::<i16>(&device, config, voices.clone()),
                SampleFormat::U16 => build::<u16>(&device, config, voices.clone()),
                SampleFormat::I32 => build::<i32>(&device, config, voices.clone()),
                _ => None,
            }?;
            stream.play().ok()?;
            Some(Output { voices, rate, _stream: stream })
        }

        pub fn rate(&self) -> u32 {
            self.rate
        }

        pub fn play(&mut self, samples: Arc<[f32]>) {
            if let Ok(mut live) = self.voices.lock() {
                if live.len() >= MAX_VOICES {
                    live.remove(0);
                }
                live.push((samples, 0));
            }
        }
    }
}

/// Linux: Rune's PCM output (PulseAudio/PipeWire, then ALSA, loaded at run time). It is a
/// FIFO, not a mixer, so each key replaces what is still queued: monophonic, like a real
/// typewriter, and never lagging behind the fingers.
#[cfg(all(not(target_os = "macos"), not(target_os = "windows"), not(target_arch = "wasm32")))]
mod backend {
    use std::sync::Arc;

    const RATE: u32 = 48_000;

    pub struct Output {
        audio: rune::AudioOutput,
    }

    impl Output {
        pub fn open() -> Option<Output> {
            let spec = rune::AudioOutputSpec::new(rune::SampleFormat::F32, RATE, 1)
                .buffer_duration(std::time::Duration::from_millis(250))
                .app_name("runetype")
                .stream_name("Key sounds")
                .volume(0.6);
            let audio = rune::AudioOutput::open(spec).ok()?;
            Some(Output { audio })
        }

        pub fn rate(&self) -> u32 {
            RATE
        }

        pub fn play(&mut self, samples: Arc<[f32]>) {
            let bytes: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
            self.audio.flush();
            if self.audio.push_bytes(&bytes).is_ok() {
                self.audio.play();
            }
        }
    }
}

/// The browser: WebAudio. Each key is its own buffer source, so sounds overlap naturally.
/// The context is created on the first key, which is the user gesture browsers require.
#[cfg(target_arch = "wasm32")]
mod backend {
    use std::sync::Arc;

    pub struct Output {
        context: web_sys::AudioContext,
    }

    impl Output {
        pub fn open() -> Option<Output> {
            Some(Output { context: web_sys::AudioContext::new().ok()? })
        }

        pub fn rate(&self) -> u32 {
            self.context.sample_rate() as u32
        }

        pub fn play(&mut self, samples: Arc<[f32]>) {
            let _ = self.try_play(&samples);
        }

        fn try_play(&self, samples: &[f32]) -> Result<(), wasm_bindgen::JsValue> {
            let buffer = self.context.create_buffer(1, samples.len() as u32, self.context.sample_rate())?;
            let scaled: Vec<f32> = samples.iter().map(|v| v * 0.6).collect();
            buffer.copy_to_channel(&scaled, 0)?;
            let source = self.context.create_buffer_source()?;
            source.set_buffer(Some(&buffer));
            source.connect_with_audio_node(&self.context.destination())?;
            source.start()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKS: [SoundPack; 5] = [SoundPack::Click, SoundPack::Typewriter, SoundPack::Thock, SoundPack::Stone, SoundPack::Synth];
    const TAPS: [Tap; 4] = [Tap::Key, Tap::Space, Tap::Delete, Tap::Error];

    #[test]
    fn every_sound_is_short_audible_and_within_range() {
        for pack in PACKS {
            for tap in TAPS {
                let samples = synthesize(pack, tap, 0.0, 48_000);
                let seconds = samples.len() as f32 / 48_000.0;
                assert!((0.03..=0.25).contains(&seconds), "{pack:?} {tap:?}: {seconds} s");
                let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!((0.05..=1.0).contains(&peak), "{pack:?} {tap:?}: peak {peak}");
                assert!(samples.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn sounds_start_and_end_at_silence_so_nothing_clicks() {
        for pack in PACKS {
            for tap in TAPS {
                let samples = synthesize(pack, tap, 1.0, 44_100);
                assert!(samples[0].abs() < 0.02, "{pack:?} {tap:?} starts at {}", samples[0]);
                assert!(samples.last().unwrap().abs() < 0.02, "{pack:?} {tap:?} ends at {}", samples.last().unwrap());
            }
        }
    }

    #[test]
    fn off_is_silent_and_synthesis_is_deterministic() {
        assert!(synthesize(SoundPack::Off, Tap::Key, 0.5, 48_000).is_empty());
        assert!(synthesize(SoundPack::Theme, Tap::Key, 0.5, 48_000).is_empty(), "`theme` is resolved before synthesis");
        assert_eq!(synthesize(SoundPack::Click, Tap::Key, 0.5, 48_000), synthesize(SoundPack::Click, Tap::Key, 0.5, 48_000));
        assert_ne!(synthesize(SoundPack::Click, Tap::Key, 0.0, 48_000), synthesize(SoundPack::Click, Tap::Key, 1.0, 48_000));
        assert_ne!(synthesize(SoundPack::Click, Tap::Key, 0.0, 48_000), synthesize(SoundPack::Typewriter, Tap::Key, 0.0, 48_000));
    }

    #[test]
    fn heat_leaves_the_error_sound_alone() {
        assert_eq!(synthesize(SoundPack::Click, Tap::Error, 0.0, 48_000), synthesize(SoundPack::Click, Tap::Error, 1.0, 48_000));
    }

    /// Opens the real output device and plays one key, so it is not part of the normal run:
    /// `cargo test -p runetype sound -- --ignored`.
    #[test]
    #[ignore = "plays a sound on the default output device"]
    fn the_output_device_opens_and_plays() {
        let mut sound = Sound::default();
        sound.key(Tap::Key, SoundPack::Typewriter, 0.0);
        assert!(!sound.unavailable(), "no audio output could be opened");
        std::thread::sleep(std::time::Duration::from_millis(250));
    }

    #[test]
    fn a_muted_player_never_opens_an_output() {
        let mut sound = Sound { muted: true, ..Sound::default() };
        sound.key(Tap::Key, SoundPack::Click, 0.3);
        assert!(sound.backend.is_none() && !sound.unavailable());
        // Off never opens one either, muted or not.
        let mut sound = Sound::default();
        sound.key(Tap::Key, SoundPack::Off, 0.3);
        assert!(sound.backend.is_none());
    }
}
