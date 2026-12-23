//! The IBIS head: a four-channel 100 W EL34 head based on the Bogner Ecstasy 104BV: its size, layout and controls, not its schematic. Channels 1 (clean)
//! and 2 (crunch) share one BASS / MIDDLE / TREBLE, channels 3 (high gain) and 4 (lead) the other; every channel has its own GAIN
//! and VOLUME, and a MASTER sets all four.
//!
//! It is voiced by ear and by measurement, not after a schematic, out of the same circuit-level triode stages as LEAD II (`amp_hg`):
//! - V1A is the input stage of all four channels.
//! - CHANNEL 1: the GAIN pot, V1B, the tone section. SCOOP takes lower mids out after it; PRE EQ (three positions) trades lows for
//!   upper mids ahead of V1B, so it breaks up tighter and more vocally.
//! - CHANNEL 2: the same with V2A and a cathode follower added ahead of the tone section.
//! - CHANNELS 3 and 4: the GAIN pot, V2B, the cold clipper V3B (22k unbypassed cathode), V4A and its follower; channel 4 has V3A in
//!   before the clipper. MODERN takes more bass out ahead of the clipping, puts it back after, scoops the lower mids and leaves
//!   the top open. SHIFT swaps the tone section's parts, which moves its mid dip down. Each has a gain mode: HOT, the middle one, and
//!   a lower-gain, more open one (PLEXI on 3, 80S on 4). BOOST drives both channels 6 dB harder.
//! - BRIGHT (channels 2, 3 and 4, three positions) is the bright cap over the channel's GAIN pot.
//! - The power amp (`POWER`) is four EL34s. PRESENCE works on channels 3 and 4 (it is fixed on 1 and 2); DEPTH switches its low-end
//!   feedback out. The VOLUMEs, the MASTER and the power amp are in `amp.rs`.

use super::amp_hg::{Circuit, Stage};
use super::filters::{Biquad, OnePole, ToneStack};
use super::power_amp::{Voicing, EL34};

const OUT_SCALE: f64 = 1.0 / 150.0;
const GAIN_POT: f64 = 1e6;
const GAIN_SERIES: f64 = 220e3;
const STACK_MAKEUP: f64 = 3.2;
const BODY_HZ: f64 = 180.0;
/// Tone stacks: [treble, bass, mid pots, slope, treble, bass, mid caps]. Channels 1 and 2's; channels 3 and 4's; theirs with SHIFT.
const LOW_STACK: [f64; 7] = [250e3, 1e6, 25e3, 56e3, 330e-12, 47e-9, 22e-9];
const HIGH_STACK: [f64; 7] = [250e3, 1e6, 25e3, 39e3, 470e-12, 22e-9, 22e-9];
const SHIFT_STACK: [f64; 7] = [250e3, 1e6, 25e3, 47e3, 1000e-12, 22e-9, 47e-9];

/// Channel 3 or 4 without or with MODERN.
#[derive(Clone, Copy)]
struct Lead {
    /// Bass cut ahead of the clipping (Hz).
    tight: f64,
    /// The cold clipper's divider: series, shunt.
    pad: (f64, f64),
    /// Low-pass after it (Hz).
    smooth: f64,
    trim: f64,
    /// Lows put back, and lower mids taken out, after the clipping (dB).
    body: f64,
    mids: f64,
}
const LEAD: [[Lead; 2]; 2] = [
    [
        Lead { tight: 60.0, pad: (1e6, 200e3), smooth: 3600.0, trim: 1.0, body: 2.5, mids: 0.0 },
        Lead { tight: 130.0, pad: (680e3, 330e3), smooth: 9000.0, trim: 1.15, body: 7.0, mids: -6.0 },
    ],
    [
        Lead { tight: 75.0, pad: (820e3, 220e3), smooth: 2800.0, trim: 0.95, body: 2.5, mids: 0.0 },
        Lead { tight: 140.0, pad: (680e3, 330e3), smooth: 8000.0, trim: 1.1, body: 7.0, mids: -5.0 },
    ],
];
/// A gain mode's changes to channel 3 or 4: drive into its GAIN pot and into the cold clipper, bass cut, low-pass, level, mids (dB).
#[derive(Clone, Copy)]
struct Mode {
    drive: f64,
    pad: f64,
    tight: f64,
    smooth: f64,
    trim: f64,
    mids: f64,
}
const MIDDLE_MODE: Mode = Mode { drive: 1.0, pad: 1.0, tight: 1.0, smooth: 1.0, trim: 1.0, mids: 0.0 };
/// Each channel's HOT, middle and PLEXI / 80S.
const MODE: [[Mode; 3]; 2] = [
    [Mode { drive: 1.5, pad: 1.5, tight: 1.35, smooth: 0.95, trim: 0.93, mids: 1.5 }, MIDDLE_MODE, Mode { drive: 0.16, pad: 0.4, tight: 0.6, smooth: 2.4, trim: 1.6, mids: 1.0 }],
    [Mode { drive: 1.5, pad: 1.5, tight: 1.25, smooth: 0.95, trim: 0.97, mids: 1.5 }, MIDDLE_MODE, Mode { drive: 0.1, pad: 0.45, tight: 1.5, smooth: 2.8, trim: 1.2, mids: -2.0 }],
];
/// BOOST's extra drive into channels 3 and 4.
const BOOST: f64 = 2.0;
/// Each channel's GAIN taper, and its bright cap in BRIGHT's three positions (channel 1 has no BRIGHT); channel 1's and 2's level and body shelf (dB).
const TAPER: [f64; 4] = [2.0, 2.4, 2.6, 2.6];
const BRIGHT_CAP: [[f64; 3]; 4] = [[80e-12; 3], [20e-12, 75e-12, 150e-12], [30e-12, 100e-12, 220e-12], [30e-12, 85e-12, 180e-12]];
/// PRE EQ's low shelf and upper-mid peak (dB).
const PRE_EQ: [(f64, f64); 3] = [(0.0, 0.0), (-4.0, 2.5), (-7.0, 5.0)];
const LOW_TRIM: [f64; 2] = [1.3, 1.25];
const LOW_BODY: [f64; 2] = [3.0, 2.5];

/// The selected channel's settings: knobs 0..1 and its switches (SCOOP and PRE EQ on channel 1; BRIGHT on 2, 3 and 4;
/// MODERN, SHIFT, the gain mode and BOOST on 3 and 4). BRIGHT and PRE EQ go 0..3 up, `mode` 0..3 from HOT down.
#[derive(Clone, Copy, PartialEq)]
pub struct Knobs {
    pub gain: f64,
    pub bass: f64,
    pub middle: f64,
    pub treble: f64,
    pub bright: u8,
    pub scoop: bool,
    pub pre_eq: u8,
    pub modern: bool,
    pub shift: bool,
    pub mode: u8,
    pub boost: bool,
}
impl Default for Knobs {
    fn default() -> Self {
        Knobs { gain: 0.0, bass: 0.0, middle: 0.0, treble: 0.0, bright: 0, scoop: false, pre_eq: 0, modern: false, shift: false, mode: 1, boost: false }
    }
}

/// Four EL34s with more feedback round them than the K-800's, so PRESENCE and DEPTH have something to work on.
pub const POWER: Voicing = Voicing { feedback: 0.32, spk_res: 1.7, spk_res_hz: 95.0, spk_rise: 2.1, ot_hz: 12000.0, sag: 0.07, knee: 3.0, drive: 0.36, out_trim: 0.80, ..EL34 };
/// The fixed presence of channels 1 and 2; DEPTH out and in.
pub const LOW_PRESENCE: f64 = 0.45;
pub const DEPTH: [f64; 2] = [0.1, 0.9];

/// The cathode follower: as its grid is pushed up it loads the stage before it, which rounds the peaks on that side.
#[inline]
fn follower(v: f64) -> f64 {
    const KNEE: f64 = 30.0;
    const SPAN: f64 = 110.0;
    if v <= KNEE { v } else { let d = v - KNEE; KNEE + d / (1.0 + d / SPAN) }
}

/// A GAIN pot's divider with a bright cap from its top to its wiper, as a filter normalised to 1 at DC.
fn set_bright(b: &mut Biquad, fs: f64, r1: f64, r2: f64, c: f64) {
    let t = r1 * c;
    let lim = (r1 + r2) / (r1 + r2 + GAIN_SERIES);
    b.analog(fs, [r1 + r2, (r1 + r2) * t, 0.0], [r1 + r2, (r2 + (1.0 - lim) * r1 + 0.12 * r1) * t, 0.0]);
}

pub struct Ibis {
    fs: f64,
    v1a: Stage,
    v1b: Stage,
    v2a: Stage,
    v2b: Stage,
    v3a: Stage,
    v3b: Stage,
    v4a: Stage,
    low_tone: ToneStack,
    high_tone: ToneStack,
    shift_tone: ToneStack,
    bright: Biquad,
    pre_low: Biquad,
    pre_mid: Biquad,
    /// SCOOP, or MODERN's mid cut.
    scoop: Biquad,
    body: Biquad,
    tight: OnePole,
    smooth: OnePole,
    dc: OnePole,
    /// Smoothed GAIN, -1 until set; the channel and settings the filters are set up for.
    gain: f64,
    /// The gain mode's and BOOST's drive, and the lead channels' level.
    drive: f64,
    trim: f64,
    ch: usize,
    last: Option<Knobs>,
}

impl Ibis {
    /// `fs` is the rate `process` is called at (the oversampled rate).
    pub fn new(fs: f64) -> Self {
        let st = |c: Circuit| Stage::new(fs, c);
        // behind a GAIN pot (`set` replaces rs and rg)
        let pot = Circuit { vb: 340.0, rp: 100e3, rk: 1.8e3, ck: 1e-6, ro: 40e3, cc: 22e-9, rs: GAIN_SERIES, rg: GAIN_POT, rgs: 0.0, cm: 120e-12, plate_lp: 0.0 };
        let mut dc = OnePole::default();
        dc.set_low_pass(fs, 10.0);
        Ibis {
            fs,
            v1a: st(Circuit { vb: 340.0, rp: 100e3, rk: 1.5e3, ck: 1e-6, ro: 10e3, cc: 0.0, rs: 0.0, rg: 1e6, rgs: 33e3, cm: 130e-12, plate_lp: 0.0 }),
            v1b: st(pot),
            v2a: st(Circuit { rk: 2.7e3, ck: 0.68e-6, rs: 820e3, rg: 82e3, cm: 100e-12, ..pot }),
            v2b: st(Circuit { ck: 0.68e-6, ..pot }),
            v3a: st(Circuit { rk: 2.2e3, ck: 0.47e-6, rs: 1e6, rg: 150e3, cm: 100e-12, ..pot }),
            v3b: st(Circuit { vb: 340.0, rp: 100e3, rk: 22e3, ck: 0.0, ro: 40e3, cc: 22e-9, rs: 680e3, rg: 330e3, rgs: 0.0, cm: 20e-12, plate_lp: 0.0 }),
            v4a: st(Circuit { vb: 350.0, rp: 220e3, rk: 1.8e3, ck: 1e-6, ro: 90e3, cc: 22e-9, rs: 0.0, rg: 330e3, rgs: 220e3, cm: 100e-12, plate_lp: 0.0 }),
            low_tone: ToneStack::with_parts(fs, LOW_STACK),
            high_tone: ToneStack::with_parts(fs, HIGH_STACK),
            shift_tone: ToneStack::with_parts(fs, SHIFT_STACK),
            bright: Biquad::default(),
            pre_low: Biquad::default(),
            pre_mid: Biquad::default(),
            scoop: Biquad::default(),
            body: Biquad::default(),
            tight: OnePole::default(),
            smooth: OnePole::default(),
            dc,
            gain: -1.0,
            drive: 1.0,
            trim: 1.0,
            ch: 0,
            last: None,
        }
    }

    /// Back to the no-signal operating point (called when the head is selected).
    pub fn reset(&mut self) {
        for s in [&mut self.v1a, &mut self.v1b, &mut self.v2a, &mut self.v2b, &mut self.v3a, &mut self.v3b, &mut self.v4a] {
            s.reset();
        }
        for b in [&mut self.bright, &mut self.pre_low, &mut self.pre_mid, &mut self.scoop, &mut self.body] {
            b.reset();
        }
        for p in [&mut self.tight, &mut self.smooth, &mut self.dc] {
            p.reset();
        }
        self.gain = -1.0;
        self.last = None;
    }

    /// Once per block of `n` base-rate samples: the selected channel (0..4) and its settings.
    pub fn set(&mut self, ch: usize, k: &Knobs, n: usize, base_rate: f64) {
        let switched = ch != self.ch || self.last.is_none();
        if ch != self.ch {
            // another channel's pot: no glide between them
            self.gain = -1.0;
            self.ch = ch;
        }
        let prev = self.gain;
        self.gain = if prev < 0.0 { k.gain } else { prev + (1.0 - (-(n as f64) / (base_rate * 0.02)).exp()) * (k.gain - prev) };
        if switched || self.last.map(|l| l.bright) != Some(k.bright) || (self.gain - prev).abs() > 1e-7 {
            let w = self.gain.clamp(0.0, 1.0).powf(TAPER[ch]).max(0.001);
            let (r1, r2) = ((1.0 - w) * GAIN_POT, w * GAIN_POT);
            let v = if ch < 2 { &mut self.v1b } else { &mut self.v2b };
            v.set_input(GAIN_SERIES + r1, r2);
            set_bright(&mut self.bright, self.fs, r1, r2, BRIGHT_CAP[ch][k.bright.min(2) as usize]);
        }
        if !switched && self.last == Some(*k) {
            return;
        }
        self.last = Some(*k);
        if ch < 2 {
            self.low_tone.set(k.treble, k.middle, k.bass);
            let (low, mid) = PRE_EQ[if ch == 0 { k.pre_eq.min(2) as usize } else { 0 }];
            self.pre_low.low_shelf(self.fs, 220.0, low);
            self.pre_mid.peak(self.fs, 1300.0, 0.7, mid);
            self.scoop.peak(self.fs, 480.0, 0.8, if ch == 0 && k.scoop { -7.0 } else { 0.0 });
            self.body.low_shelf(self.fs, BODY_HZ, LOW_BODY[ch]);
            return;
        }
        let m = LEAD[ch - 2][k.modern as usize];
        let g = MODE[ch - 2][k.mode.min(2) as usize];
        self.drive = g.drive * if k.boost { BOOST } else { 1.0 };
        self.trim = m.trim * g.trim;
        let tone = if k.shift { &mut self.shift_tone } else { &mut self.high_tone };
        tone.set(k.treble, k.middle, k.bass);
        self.tight.set_low_pass(self.fs, m.tight * g.tight);
        self.smooth.set_low_pass(self.fs, m.smooth * g.smooth);
        // (the shunt that makes the divider pass `g.pad` as much)
        let q = m.pad.1 / (m.pad.0 + m.pad.1) * g.pad;
        self.v3b.set_input(m.pad.0, m.pad.0 * q / (1.0 - q));
        self.body.low_shelf(self.fs, BODY_HZ, m.body);
        self.scoop.peak(self.fs, 620.0, 0.7, m.mids + g.mids);
    }

    /// One oversampled sample, in volts at the input jack; the result is at the level the VOLUME expects (after the tone section).
    #[inline]
    pub fn process(&mut self, v: f64) -> f64 {
        let k = self.last.unwrap_or_default();
        let v = self.v1a.process(v);
        if self.ch < 2 {
            let v = self.pre_mid.process(self.pre_low.process(v));
            let mut v = self.v1b.process(self.bright.process(v));
            if self.ch == 1 {
                v = follower(self.v2a.process(v));
            }
            let v = self.low_tone.process(self.dc.high_pass(v) * OUT_SCALE) * STACK_MAKEUP;
            return self.body.process(self.scoop.process(v)) * LOW_TRIM[self.ch];
        }
        let v = self.tight.high_pass(v) * self.drive;
        let mut v = self.v2b.process(self.bright.process(v));
        if self.ch == 3 {
            v = self.v3a.process(v);
        }
        let v = self.smooth.low_pass(self.v3b.process(v));
        let v = follower(self.v4a.process(v));
        let tone = if k.shift { &mut self.shift_tone } else { &mut self.high_tone };
        let v = tone.process(self.dc.high_pass(v) * OUT_SCALE) * STACK_MAKEUP;
        self.body.process(self.scoop.process(v)) * self.trim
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
        Knobs { gain, bass: 0.5, middle: 0.5, treble: 0.5, ..Default::default() }
    }

    fn at(ch: usize, k: Knobs) -> Ibis {
        let mut m = Ibis::new(FS);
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

    #[test]
    fn channels_are_ordered_by_gain() {
        let g: Vec<f64> = (0..4).map(|c| small(c, knobs(0.5), 220.0)).collect();
        // hard picking on channels 1 and 2, light on 3 and 4 (all saturated when hit hard)
        let (hard, soft) = (0.2 * INPUT_VOLTS, 0.02 * INPUT_VOLTS);
        println!("small-signal gain at noon {g:.1?}");
        assert!((1..4).all(|c| g[c] > g[c - 1] + 5.0));
        assert!(drop_db(0, knobs(0.3), hard) > 18.0 && drop_db(0, knobs(0.5), soft) > 19.5, "channel 1 is clean");
        assert!(drop_db(1, knobs(0.2), hard) > 18.0 && drop_db(1, knobs(0.7), hard) < 4.0, "channel 2 goes from clean to crunch");
        assert!(drop_db(2, knobs(0.2), soft) > 15.0 && drop_db(2, knobs(0.7), soft) < 6.0, "channel 3 cleans up");
        assert!(drop_db(3, knobs(0.5), soft) < 4.0, "channel 4 sustains");
    }

    #[test]
    #[ignore]
    fn gain_table() {
        for ch in 0..4 {
            for g in [0.2, 0.3, 0.4, 0.5, 0.7, 1.0] {
                let d = |v: f64| drop_db(ch, knobs(g), v);
                println!("channel {} gain {g}: small {:+.1} dB, drop hard {:.1} soft {:.1}", ch + 1, small(ch, knobs(g), 220.0) + 80.0, d(0.2 * INPUT_VOLTS), d(0.02 * INPUT_VOLTS));
            }
        }
    }

    #[test]
    fn switches_do_what_they_say() {
        // the change a switch makes at one frequency against another
        let tilt = |ch, k: Knobs, hz: f64, re: f64| (small(ch, k, hz) - small(ch, k, re)) - (small(ch, knobs(0.4), hz) - small(ch, knobs(0.4), re));
        for c in 1..4 {
            let b = [1, 2].map(|b| tilt(c, Knobs { bright: b, ..knobs(0.4) }, 4000.0, 300.0));
            assert!(b[0] > 1.0 && b[1] > b[0] + 1.0, "BRIGHT {}", c + 1);
        }
        assert!(tilt(0, Knobs { scoop: true, ..knobs(0.4) }, 480.0, 4000.0) < -4.0, "SCOOP");
        assert!(tilt(1, Knobs { scoop: true, ..knobs(0.4) }, 480.0, 4000.0).abs() < 0.01, "SCOOP is channel 1's only");
        let e = [1, 2].map(|e| tilt(0, Knobs { pre_eq: e, ..knobs(0.4) }, 1300.0, 100.0));
        assert!(e[0] > 4.0 && e[1] > e[0] + 3.0, "PRE EQ");
        for c in 2..4 {
            assert!(tilt(c, Knobs { modern: true, ..knobs(0.4) }, 620.0, 4000.0) < -3.0, "MODERN {}", c + 1);
            assert!(tilt(c, Knobs { shift: true, ..knobs(0.4) }, 1200.0, 150.0) > 2.0, "SHIFT {}", c + 1);
            let g = |k: Knobs| small(c, k, 700.0);
            let m = [0, 1, 2].map(|mode| g(Knobs { mode, ..knobs(0.4) }));
            assert!(m[0] > m[1] + 3.0 && m[1] > m[2] + 6.0, "gain modes {}", c + 1);
            assert!((g(Knobs { boost: true, ..knobs(0.4) }) - m[1] - 6.0).abs() < 0.2, "BOOST {}", c + 1);
        }
    }

    #[test]
    fn presence_and_depth_work_in_the_power_amp() {
        let run = |presence: f64, depth: f64, hz: f64| {
            let mut a = PowerAmp::with_voicing(FS, POWER);
            a.set(presence, depth);
            20.0 * level(|x| a.process(x), 0.01, hz).log10()
        };
        let hi = run(1.0, DEPTH[0], 5000.0) - run(0.0, DEPTH[0], 5000.0);
        let lo = run(0.5, DEPTH[1], 95.0) - run(0.5, DEPTH[0], 95.0);
        println!("PRESENCE {hi:+.1} dB at 5 kHz, DEPTH {lo:+.1} dB at 95 Hz");
        assert!(hi > 2.0 && lo > 2.0);
    }

    #[test]
    fn silence_stays_silent_and_overdrive_recovers() {
        for ch in 0..4 {
            for on in [false, true] {
                let mut m = at(ch, Knobs { bright: 2 * on as u8, scoop: on, pre_eq: 2 * on as u8, modern: on, shift: on, mode: !on as u8, boost: on, ..knobs(1.0) });
                // (the stages settle on their operating points in the first moments)
                let settle = FS as usize / 10;
                for _ in 0..settle {
                    m.process(0.0);
                }
                assert!((0..settle).all(|_| m.process(0.0).abs() < 1e-3), "silent at rest");
                let mut peak: f64 = 0.0;
                for i in 0..FS as usize / 2 {
                    peak = peak.max(m.process(3.0 * (2.0 * PI * 82.0 * i as f64 / FS).sin()).abs());
                }
                let mut tail: f64 = 0.0;
                for i in 0..FS as usize * 2 {
                    let y = m.process(0.0);
                    if i > FS as usize * 3 / 2 {
                        tail = tail.max(y.abs());
                    }
                }
                println!("channel {} switches {on}: peak {peak:.2}, tail {tail:e}", ch + 1);
                assert!(peak < 8.0 && tail < 1e-3);
            }
        }
    }
}
