// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! Square-wave speaker effects, rebuilt from the original EFFECTS / NOTES tables.
//! Each effect byte is a short burst of speaker clicks; a higher byte = lower pitch.

use crate::data::SND_TBL;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::{Arc, Mutex};

const EFFECTS: [u8; 96] = [
    0x54, 0x0C, 0x54, 0x00, // 0
    0x0C, 0x18, 0x24, 0x30, 0x3C, 0x48, 0x54, 0x00, // 4
    0x54, 0x48, 0x3C, 0x30, 0x24, 0x18, 0x0C, 0x00, // 12
    0x54, 0x0C, 0x54, 0x0C, 0x54, 0x0C, 0x54, 0x0C, 0x0C, 0x24, 0x3C, 0x54, 0x54, 0x3C, 0x24, 0x00, // 20
    0x0C, 0x18, 0x24, 0x30, 0x3C, 0x48, 0x54, 0x48, 0x3C, 0x30, 0x3C, 0x48, 0x3C, 0x30, 0x3C, 0x48, 0x3C, 0x30, 0x3C, 0x00, // 36
    0x0C, 0x18, 0x24, 0x30, 0x3C, 0x48, 0x54, 0x54, 0x48, 0x3C, 0x30, 0x24, 0x18, 0x0C, 0x18, 0x24, 0x30, 0x3C, 0x48, 0x00, // 56
    0x0C, 0x18, 0x24, 0x30, 0x0C, 0x18, 0x24, 0x30, 0x0C, 0x18, 0x24, 0x30, 0x0C, 0x18, 0x24, 0x30, 0x0C, 0x18, 0x24, 0x00, // 76
];

struct State {
    series: i32,
    start: usize,
    idx: usize,
    pos: u64,
    phase: f64,
    muted: bool,
}

pub struct Audio {
    st: Arc<Mutex<State>>,
    _stream: Option<cpal::Stream>,
    pub ok: bool,
}

fn byte_freq(b: u8) -> f64 {
    let k = ((b as i32 - 12) / 12).clamp(0, 7) as f64;
    let period = (64.0 + 16.0 * k) * 12.0 / 1_023_000.0;
    1.0 / period
}

impl Audio {
    pub fn new() -> Audio {
        let st = Arc::new(Mutex::new(State { series: -1, start: 0, idx: 0, pos: 0, phase: 0.0, muted: false }));
        let stream = Self::open(st.clone());
        let ok = stream.is_some();
        Audio { st, _stream: stream, ok }
    }

    fn open(st: Arc<Mutex<State>>) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let dev = host.default_output_device()?;
        let cfg = dev.default_output_config().ok()?;
        let fmt = cfg.sample_format();
        let sc: cpal::StreamConfig = cfg.into();
        let stream = match fmt {
            SampleFormat::F32 => Self::build::<f32>(&dev, &sc, st),
            SampleFormat::I16 => Self::build::<i16>(&dev, &sc, st),
            SampleFormat::U16 => Self::build::<u16>(&dev, &sc, st),
            _ => None,
        }?;
        stream.play().ok()?;
        Some(stream)
    }

    fn build<T: SizedSample + FromSample<f32>>(dev: &cpal::Device, sc: &cpal::StreamConfig, st: Arc<Mutex<State>>) -> Option<cpal::Stream> {
        let rate = sc.sample_rate.0 as f64;
        let ch = sc.channels as usize;
        let slot = (rate * 0.030) as u64;
        dev.build_output_stream(
            sc,
            move |data: &mut [T], _| {
                let mut s = st.lock().unwrap();
                for frame in data.chunks_mut(ch) {
                    let mut v = 0.0f32;
                    if s.series >= 0 && !s.muted {
                        let b = EFFECTS[s.start + s.idx];
                        let f = byte_freq(b);
                        let burst = ((5.5 / f) * rate) as u64;
                        if s.pos < burst {
                            s.phase += f / rate;
                            if s.phase >= 1.0 {
                                s.phase -= 1.0;
                            }
                            v = if s.phase < 0.5 { 0.12 } else { -0.12 };
                        }
                        s.pos += 1;
                        if s.pos >= slot {
                            s.pos = 0;
                            s.idx += 1;
                            if EFFECTS[s.start + s.idx] == 0 {
                                s.series = -1;
                            }
                        }
                    }
                    for x in frame.iter_mut() {
                        *x = T::from_sample(v);
                    }
                }
            },
            |_| {},
            None,
        )
        .ok()
    }

    /// Start sound effect 1..=7 (a lower series never interrupts a higher one).
    pub fn play(&self, snd: u8) {
        if snd == 0 || snd > 7 {
            return;
        }
        let mut s = self.st.lock().unwrap();
        let n = snd as i32 - 1;
        if n >= s.series {
            s.series = n;
            s.start = SND_TBL[n as usize];
            s.idx = 0;
            s.pos = 0;
        }
    }

    pub fn toggle_mute(&self) -> bool {
        let mut s = self.st.lock().unwrap();
        s.muted = !s.muted;
        s.muted
    }
}
