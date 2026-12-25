//! The FALCON head: a four-channel 100 W head based on the Diezel VH4. Like the original, each channel is a complete preamp of its
//! own (GAIN, VOLUME, TREBLE, MIDDLE, BASS), and a master section follows all four: VOLUME, MIX, PRESENCE and DEEP. What each
//! channel should do follows the VH4's owner's manual; its schematic isn't published, so the part values here are typical ones for
//! this kind of circuit, voiced by measurement, not a copy of it.
//!
//! The stages are the circuit-level triodes of LEAD II (`amp_hg`):
//! - V1 is the input stage, with the VH4's larger-than-usual plate load (120k by most accounts).
//! - CHANNEL 1 (clean) is laid out like a big American or British clean amp: the tone stack straight after V1, then GAIN with its
//!   BRIGHT cap and one stage, which only crunches near the top.
//! - CHANNEL 2 (crunch) is GAIN (with a BRIGHT too) and two warm stages into a cathode follower and a stack with soft mids: raw and
//!   open, from clean to a cranked British amp, with its lows left in.
//! - CHANNEL 3 (heavy rhythm) cuts the bass ahead of four stages, one of them a cold clipper, so it stays tight and compressed.
//!   DEEP, after the clipping, gives the low end back.
//! - CHANNEL 4 (lead) is channel 3 with more drive, less of its bass cut, more mids and a rounder top.
//! - The tone controls reach further than a passive stack's: each also works a wide active band after it.
//! - DEEP is an active boost at 80 Hz ahead of the power amp, PRESENCE works in the power amp's feedback loop from about 4 kHz up
//!   (`POWER`, in `amp.rs`), and so do the VOLUMEs, MIX and MUTE.

use super::amp_hg::{Circuit, Stage};
use super::filters::{Biquad, OnePole, ToneStack};
use super::power_amp::{Voicing, EL34};

/// Plate swing of a channel's last stage (volts) -> the level the VOLUME expects (LEAD II's scale).
const OUT_SCALE: f64 = 1.0 / 150.0;
const GAIN_POT: f64 = 1e6;
/// The resistor in series with it.
const GAIN_SERIES: f64 = 220e3;
/// Level out of the tone stacks.
const STACK_MAKEUP: f64 = 3.2;

/// Each channel's tone stack: treble, bass, mid pots, slope, treble, bass, mid caps.
const STACK: [[f64; 7]; 4] = [
    [250e3, 250e3, 25e3, 82e3, 250e-12, 100e-9, 47e-9],
    [250e3, 1e6, 25e3, 33e3, 560e-12, 22e-9, 22e-9],
    [250e3, 1e6, 25e3, 47e3, 470e-12, 22e-9, 22e-9],
    [250e3, 1e6, 25e3, 39e3, 390e-12, 22e-9, 22e-9],
];
/// GAIN's taper, the cap over its pot (on channels 1 and 2 without and with BRIGHT), and the channel's level.
const TAPER: [f64; 4] = [2.0, 2.3, 2.6, 2.6];
const BRIGHT_CAP: [[f64; 2]; 4] = [[20e-12, 220e-12], [80e-12, 390e-12], [120e-12, 120e-12], [70e-12, 70e-12]];
const TRIM: [f64; 4] = [2.1, 1.05, 1.05, 0.95];
/// Level out of channel 1's tone stack, into its GAIN pot.
const CLEAN_DRIVE: f64 = 2.0;
/// After the clipping: lows put back (dB, `BODY_HZ`), and a mid peak (Hz, dB).
const BODY_HZ: f64 = 170.0;
const BODY: [f64; 4] = [3.0, 2.0, 4.0, 3.0];
const MIDS: [(f64, f64); 4] = [(500.0, 0.0), (650.0, -1.5), (600.0, -2.0), (800.0, 2.0)];
/// How far each tone control's active band goes either way (dB).
const REACH: (f64, f64, f64) = (4.0, 4.0, 4.0);

/// Channels 3 and 4: bass cut ahead of the gain stages (Hz), level into the GAIN pot, the third stage's and the cold clipper's
/// dividers (series, shunt), the low-pass after the clipper (Hz).
struct Heavy {
    tight: f64,
    drive: f64,
    pad: (f64, f64),
    clip: (f64, f64),
    smooth: f64,
}
const HEAVY: [Heavy; 2] = [
    Heavy { tight: 150.0, drive: 1.0, pad: (1e6, 47e3), clip: (680e3, 220e3), smooth: 7000.0 },
    Heavy { tight: 95.0, drive: 1.25, pad: (1e6, 56e3), clip: (680e3, 220e3), smooth: 5000.0 },
];

/// Four EL34-family valves under more feedback than a vintage British amp's: tight, with a stiff supply and plenty of clean power.
pub const POWER: Voicing = Voicing { feedback: 0.60, tone_range: 0.95, spk_res: 2.0, spk_res_hz: 88.0, spk_rise: 2.4, presence_hz: 2400.0, ot_hz: 14000.0, sag: 0.05, knee: 3.4, drive: 0.58, out_trim: 0.80, ..EL34 };
/// The power amp's own fixed depth: DEEP is ahead of it.
pub const DEPTH: f64 = 0.25;
/// DEEP at 10 (dB), its centre and width.
const DEEP_DB: f64 = 10.0;
const DEEP_HZ: f64 = 80.0;
/// SEND 2 with MIX at 10: how much louder (dB).
pub const SEND_DB: f64 = 10.0;

/// A channel's stages thump as they find their operating points when it is selected: its output stays shut for SETTLE seconds, then
/// opens over OPEN, as the original's relays mute between channels.
const SETTLE: f64 = 0.02;
const OPEN: f64 = 0.04;

/// The selected channel's settings, 0..1, and DEEP. `bright` is for channels 1 and 2.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Knobs {
    pub gain: f64,
    pub treble: f64,
    pub middle: f64,
    pub bass: f64,
    pub deep: f64,
    pub bright: bool,
}

/// The cathode follower: follows its grid, but as the grid is pushed up it loads the stage before it, which rounds the peaks on
/// that side only. Volts in, volts out.
#[inline]
fn follower(v: f64) -> f64 {
    const KNEE: f64 = 35.0;
    const SPAN: f64 = 120.0;
    if v <= KNEE { v } else { let d = v - KNEE; KNEE + d / (1.0 + d / SPAN) }
}

/// A GAIN pot's divider with a cap from its top to its wiper, as a filter normalised to 1 at DC.
fn set_bright(b: &mut Biquad, fs: f64, r1: f64, r2: f64, c: f64) {
    let t = r1 * c;
    // the series resistor in front keeps the lift from running away at low settings
    let lim = (r1 + r2) / (r1 + r2 + GAIN_SERIES);
    b.analog(fs, [r1 + r2, (r1 + r2) * t, 0.0], [r1 + r2, (r2 + (1.0 - lim) * r1 + 0.12 * r1) * t, 0.0]);
}

pub struct Falcon {
    fs: f64,
    v1: Stage,
    clean: Stage,
    crunch: [Stage; 2],
    heavy: [Stage; 4],
    tone: [ToneStack; 4],
    bright: Biquad,
    body: Biquad,
    mids: Biquad,
    /// The tone controls' active bands: low shelf, mid peak, high shelf.
    wide: [Biquad; 3],
    deep: Biquad,
    tight: OnePole,
    smooth: OnePole,
    dc: OnePole,
    /// Samples since the head or the channel was selected (up to when it is fully open again).
    awake: f64,
    /// Smoothed GAIN, -1 until set.
    gain: f64,
    ch: usize,
    last: Option<Knobs>,
}

impl Falcon {
    /// `fs` is the rate `process` is called at (the oversampled rate).
    pub fn new(fs: f64) -> Self {
        let st = |c: Circuit| Stage::new(fs, c);
        // behind a GAIN pot (`set` replaces rs and rg)
        let pot = Circuit { vb: 365.0, rp: 120e3, rk: 1.8e3, ck: 0.68e-6, ro: 45e3, cc: 22e-9, rs: GAIN_SERIES, rg: GAIN_POT, rgs: 0.0, cm: 110e-12, plate_lp: 0.0 };
        // drives the follower, from behind a grid stopper that rounds what it is handed
        let last = Circuit { rp: 220e3, ck: 1e-6, ro: 90e3, rs: 0.0, rg: 330e3, rgs: 150e3, cm: 100e-12, ..pot };
        let mut dc = OnePole::default();
        dc.set_low_pass(fs, 10.0);
        Falcon {
            fs,
            v1: st(Circuit { rk: 1.5e3, ck: 1e-6, ro: 10e3, cc: 0.0, rs: 0.0, rg: 1e6, rgs: 33e3, cm: 130e-12, ..pot }),
            clean: st(Circuit { rk: 1.5e3, ck: 4.7e-6, rgs: 10e3, ..pot }),
            crunch: [st(Circuit { ck: 1e-6, ..pot }), st(Circuit { rk: 2.2e3, ck: 0.68e-6, rs: 680e3, rg: 82e3, ..pot })],
            heavy: [
                st(pot),
                st(Circuit { rk: 2.2e3, ck: 0.47e-6, ..pot }),
                st(Circuit { rk: 15e3, ck: 0.0, cm: 20e-12, ..pot }),
                st(last),
            ],
            tone: STACK.map(|s| ToneStack::with_parts(fs, s)),
            bright: Biquad::default(),
            body: Biquad::default(),
            mids: Biquad::default(),
            wide: Default::default(),
            deep: Biquad::default(),
            tight: OnePole::default(),
            smooth: OnePole::default(),
            dc,
            awake: 0.0,
            gain: -1.0,
            ch: 0,
            last: None,
        }
    }

    /// Back to the no-signal operating point (called when the head is selected).
    pub fn reset(&mut self) {
        for s in [&mut self.v1, &mut self.clean].into_iter().chain(&mut self.crunch).chain(&mut self.heavy) {
            s.reset();
        }
        for b in [&mut self.bright, &mut self.body, &mut self.mids, &mut self.deep].into_iter().chain(&mut self.wide) {
            b.reset();
        }
        for p in [&mut self.tight, &mut self.smooth, &mut self.dc] {
            p.reset();
        }
        self.awake = 0.0;
        self.gain = -1.0;
        self.last = None;
    }

    /// Once per block of `n` base-rate samples: the selected channel (0..4) and its settings.
    pub fn set(&mut self, ch: usize, k: &Knobs, n: usize, base_rate: f64) {
        let switched = ch != self.ch || self.last.is_none();
        if ch != self.ch {
            // another channel's pot: no glide between them; and its stages settle before it is let through
            self.awake = 0.0;
            self.gain = -1.0;
            self.ch = ch;
        }
        let prev = self.gain;
        self.gain = if prev < 0.0 { k.gain } else { prev + (1.0 - (-(n as f64) / (base_rate * 0.02)).exp()) * (k.gain - prev) };
        if switched || self.last.map(|l| l.bright) != Some(k.bright) || (self.gain - prev).abs() > 1e-7 {
            let w = self.gain.clamp(0.0, 1.0).powf(TAPER[ch]).max(0.001);
            let (r1, r2) = ((1.0 - w) * GAIN_POT, w * GAIN_POT);
            let v = match ch {
                0 => &mut self.clean,
                1 => &mut self.crunch[0],
                _ => &mut self.heavy[0],
            };
            v.set_input(GAIN_SERIES + r1, r2);
            set_bright(&mut self.bright, self.fs, r1, r2, BRIGHT_CAP[ch][k.bright as usize]);
        }
        if !switched && self.last == Some(*k) {
            return;
        }
        self.last = Some(*k);
        let fs = self.fs;
        self.tone[ch].set(k.treble, k.middle, k.bass);
        self.wide[0].low_shelf(fs, 130.0, REACH.0 * (2.0 * k.bass - 1.0));
        self.wide[1].peak(fs, 700.0, 0.6, REACH.1 * (2.0 * k.middle - 1.0));
        self.wide[2].high_shelf(fs, 3000.0, REACH.2 * (2.0 * k.treble - 1.0));
        self.deep.peak(fs, DEEP_HZ, 0.8, DEEP_DB * k.deep);
        self.body.low_shelf(fs, BODY_HZ, BODY[ch]);
        self.mids.peak(fs, MIDS[ch].0, 0.7, MIDS[ch].1);
        if ch >= 2 && switched {
            let h = &HEAVY[ch - 2];
            self.tight.set_low_pass(fs, h.tight);
            self.smooth.set_low_pass(fs, h.smooth);
            self.heavy[1].set_input(h.pad.0, h.pad.1);
            self.heavy[2].set_input(h.clip.0, h.clip.1);
        }
    }

    /// One oversampled sample, in volts at the input jack; the result is at the level the VOLUME expects (after the tone section
    /// and DEEP).
    #[inline]
    pub fn process(&mut self, v: f64) -> f64 {
        let v = self.v1.process(v);
        let v = match self.ch {
            0 => {
                let v = self.tone[0].process(v) * CLEAN_DRIVE;
                let v = self.clean.process(self.bright.process(v));
                self.dc.high_pass(v) * OUT_SCALE
            }
            c => {
                let v = if c == 1 {
                    let v = self.crunch[0].process(self.bright.process(v));
                    self.crunch[1].process(v)
                } else {
                    let v = self.tight.high_pass(v) * HEAVY[c - 2].drive;
                    let v = self.heavy[0].process(self.bright.process(v));
                    let v = self.heavy[1].process(v);
                    let v = self.smooth.low_pass(self.heavy[2].process(v));
                    self.heavy[3].process(v)
                };
                self.tone[c].process(self.dc.high_pass(follower(v)) * OUT_SCALE) * STACK_MAKEUP
            }
        };
        let [lo, mid, hi] = &mut self.wide;
        let v = hi.process(mid.process(lo.process(self.mids.process(self.body.process(v)))));
        let v = self.deep.process(v) * TRIM[self.ch];
        let open = self.awake - SETTLE * self.fs;
        if open >= OPEN * self.fs {
            return v;
        }
        self.awake += 1.0;
        let f = (open / (OPEN * self.fs)).max(0.0);
        v * f * f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::amp_hg::INPUT_VOLTS;
    use crate::dsp::power_amp::PowerAmp;
    use std::f64::consts::PI;

    const FS: f64 = 192000.0;

    fn knobs(gain: f64) -> Knobs {
        Knobs { gain, treble: 0.5, middle: 0.5, bass: 0.5, deep: 0.0, bright: false }
    }

    fn at(ch: usize, k: Knobs) -> Falcon {
        let mut m = Falcon::new(FS);
        m.set(ch, &k, 256, 48000.0);
        m
    }

    /// RMS (without DC) of `f` on a sine, over whole periods once it has settled.
    fn level(mut f: impl FnMut(f64) -> f64, amp: f64, hz: f64) -> f64 {
        let from = FS as usize / 8;
        let len = (hz / 8.0).ceil() * FS / hz;
        let (mut e, mut m, mut n) = (0.0, 0.0, 0.0);
        for i in 0..from + len as usize {
            let y = f(amp * (2.0 * PI * hz * i as f64 / FS).sin());
            assert!(y.is_finite());
            if i >= from {
                e += y * y;
                m += y;
                n += 1.0;
            }
        }
        (e / n - (m / n) * (m / n)).sqrt()
    }

    /// dB the output falls when the input, peaking at `volts`, falls 20 dB: 20 for clean, near 0 for saturated.
    fn drop_db(ch: usize, k: Knobs, volts: f64) -> f64 {
        let (mut a, mut b) = (at(ch, k), at(ch, k));
        20.0 * (level(|x| a.process(x), volts, 220.0) / level(|x| b.process(x), volts * 0.1, 220.0)).log10()
    }

    fn small(ch: usize, k: Knobs, hz: f64) -> f64 {
        let mut m = at(ch, k);
        20.0 * level(|x| m.process(x), 1e-4, hz).log10()
    }

    const HARD: f64 = 0.2 * INPUT_VOLTS;
    const SOFT: f64 = 0.02 * INPUT_VOLTS;

    #[test]
    fn channels_are_ordered_by_gain() {
        let g: Vec<f64> = (0..4).map(|c| small(c, knobs(0.5), 220.0)).collect();
        println!("small-signal gain at noon {g:.1?}");
        assert!((1..4).all(|c| g[c] > g[c - 1] + 3.0));
        assert!(drop_db(0, knobs(0.4), HARD) > 17.0 && drop_db(0, knobs(1.0), HARD) < 9.0, "channel 1 is clean, and crunches flat out");
        assert!(drop_db(1, knobs(0.2), HARD) > 14.0 && drop_db(1, knobs(0.7), HARD) < 4.0, "channel 2 goes from clean to crunch");
        assert!(drop_db(2, knobs(0.15), SOFT) > 8.0 && drop_db(2, knobs(0.6), SOFT) < 4.0, "channel 3 cleans up, and compresses");
        assert!(drop_db(3, knobs(0.5), SOFT) < 3.0, "channel 4 sustains");
        // channel 3 is the tight one, channel 4 has the mids
        let tilt = |c: usize, a: f64, b: f64| small(c, knobs(0.5), a) - small(c, knobs(0.5), b);
        assert!(tilt(2, 100.0, 700.0) < tilt(1, 100.0, 700.0) - 3.0);
        assert!(tilt(3, 800.0, 4000.0) > tilt(2, 800.0, 4000.0) + 2.0);
    }

    #[test]
    fn controls_do_what_they_say() {
        // what going from `a` to `b` does at `hz`, dB
        let d = |c: usize, a: Knobs, b: Knobs, hz: f64| small(c, b, hz) - small(c, a, hz);
        let k = knobs(0.4);
        for c in 0..4 {
            let reach = [
                d(c, Knobs { bass: 0.0, ..k }, Knobs { bass: 1.0, ..k }, 80.0),
                d(c, Knobs { middle: 0.0, ..k }, Knobs { middle: 1.0, ..k }, 700.0),
                d(c, Knobs { treble: 0.0, ..k }, Knobs { treble: 1.0, ..k }, 4000.0),
            ];
            let deep = d(c, k, Knobs { deep: 1.0, ..k }, DEEP_HZ);
            let bright = d(c, k, Knobs { bright: true, ..k }, 5000.0);
            println!("CH{}: BASS {:.1} MIDDLE {:.1} TREBLE {:.1} DEEP {deep:.1} BRIGHT {bright:.1} dB", c + 1, reach[0], reach[1], reach[2]);
            assert!(reach.iter().all(|r| *r > 10.0), "tone controls {}", c + 1);
            assert!((deep - DEEP_DB).abs() < 0.2, "DEEP {}", c + 1);
            assert!(if c < 2 { bright > 2.0 } else { bright.abs() < 1e-6 }, "BRIGHT {}", c + 1);
        }
        let amp = |presence: f64, hz: f64| {
            let mut p = PowerAmp::with_voicing(FS, POWER);
            p.set(presence, DEPTH);
            20.0 * level(|x| p.process(x), 1e-3, hz).log10()
        };
        let lift = (amp(1.0, 4500.0) - amp(0.0, 4500.0)) - (amp(1.0, 500.0) - amp(0.0, 500.0));
        println!("PRESENCE {lift:.1} dB at 4.5 kHz over 500 Hz");
        assert!(lift > 2.5);
    }

    #[test]
    fn silence_stays_silent_and_overdrive_recovers() {
        for c in [3, 2, 1, 0] {
            let mut m = at(c, knobs(1.0));
            let settle = FS as usize / 2;
            let rest: Vec<f64> = (0..settle).map(|_| m.process(0.0).abs()).collect();
            let max = |r: &[f64]| r.iter().cloned().fold(0.0, f64::max);
            println!("CH{} at rest: {:e} at first, {:e} settled", c + 1, max(&rest), max(&rest[settle / 2..]));
            assert!(max(&rest) < 1e-3, "silent at rest");
            let mut peak: f64 = 0.0;
            for i in 0..settle {
                peak = peak.max(m.process(3.0 * (2.0 * PI * 82.0 * i as f64 / FS).sin()).abs());
            }
            let mut tail: f64 = 0.0;
            for i in 0..4 * settle {
                let y = m.process(0.0);
                if i > 3 * settle {
                    tail = tail.max(y.abs());
                }
            }
            println!("CH{} peak {peak:.2}, tail {tail:e}", c + 1);
            assert!(peak < 10.0 && tail < 1e-3);
        }
    }

    #[test]
    #[ignore]
    fn gain_table() {
        for c in 0..4 {
            for g in [0.2, 0.35, 0.5, 0.7, 1.0] {
                let mut m = at(c, knobs(g));
                let l = 20.0 * level(|x| m.process(x), HARD, 220.0).log10();
                println!("CH{} gain {g:.2}: small {:+.1} dB, hard out {l:+.1} dB, drop hard {:.1} soft {:.1}", c + 1, small(c, knobs(g), 220.0) + 80.0, drop_db(c, knobs(g), HARD), drop_db(c, knobs(g), SOFT));
            }
            let r: Vec<String> = [60.0, 100.0, 200.0, 400.0, 700.0, 1200.0, 2500.0, 4000.0, 7000.0].iter().map(|f| format!("{:+.1}", small(c, knobs(0.5), *f) - small(c, knobs(0.5), 700.0))).collect();
            println!("     response 60/100/200/400/700/1.2k/2.5k/4k/7k: {}", r.join(" "));
        }
    }
}
