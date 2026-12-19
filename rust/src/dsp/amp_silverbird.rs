//! The SILVERBIRD head: a three-channel 100 W head in the Dual Rectifier family, laid out after the Multi-Watt owner's
//! manual: channel 1 is CLEAN / PUSHED, channels 2 and 3 are RAW / VINTAGE / MODERN, and every channel has its own GAIN,
//! TREBLE, MID, BASS, PRESENCE and MASTER, with OUTPUT and SOLO behind them all.
//!
//! The valves follow the manual's tube chart, with the same circuit-level triode stages as LEAD II (`amp_hg`). The part
//! values are typical ones for this family of circuit, voiced by ear and by measurement, not a copy of one schematic:
//! - V1A is the input stage of all three channels.
//! - CHANNEL 1: the tone stack comes straight after the input stage (a high-impedance one with a large MID pot, so MID and
//!   TREBLE turned up feed extra gain into what follows), then the GAIN pot and V1B. PUSHED puts V2A in ahead of the stack.
//! - CHANNELS 2 and 3: the GAIN pot with its bright cap, V2A, the cold clipper V2B (39k unbypassed cathode), V3A, and V3B, the
//!   cathode follower that drives the tone stack and squashes the peaks going up. RAW pads the clipper down; VINTAGE
//!   gives it everything and rounds the top off; MODERN takes some bass out ahead of the clipping and leaves the top open.
//! - In MODERN the power amp loses most of its negative feedback, so PRESENCE is no longer in the loop: it becomes a
//!   treble cut at the end of the preamp. In every other mode it works in the power amp's feedback loop (in `amp.rs`).
//! - The power amp (`voicing`) is four 6L6s or, with the BIAS switch, EL34s; two or four of them per channel (50 / 100
//!   WATT), behind silicon diodes or valve rectifiers per channel, on a BOLD or SPONGY (about 95 V) mains supply.

use super::amp_hg::{Circuit, Stage};
use super::filters::{Biquad, OnePole, ToneStack};
use super::power_amp::{Voicing, EL34, LEAD_II};

/// Plate swing of a channel's last stage (volts) -> the level the power amp's MASTER expects (LEAD II's scale).
const OUT_SCALE: f64 = 1.0 / 150.0;
const GAIN_POT: f64 = 1e6;
/// The resistor in series with channel 2 and 3's GAIN pot.
const GAIN_SERIES: f64 = 220e3;
/// Channel 1's tone stack: [treble, bass, mid pots, slope, treble, bass, mid caps]; the 100k MID pot is what lets it add gain.
const CLEAN_STACK: [f64; 7] = [250e3, 250e3, 100e3, 100e3, 250e-12, 100e-9, 47e-9];
/// Channels 2 and 3's.
const LEAD_STACK: [f64; 7] = [250e3, 1e6, 25e3, 47e3, 500e-12, 22e-9, 22e-9];
/// Level out of channel 2 and 3's tone stack.
const STACK_MAKEUP: f64 = 3.2;
/// What PUSHED's extra stage is padded down to before the tone stack.
const PUSHED_PAD: f64 = 1.0;
/// SPONGY: the mains at about 95 V instead of 120, and what that leaves of the preamp's (better filtered) supply.
const SPONGY_POWER: f64 = 95.0 / 120.0;
const SPONGY_PREAMP: f64 = 0.86;

/// Modes: channel 1's, then channels 2 and 3's.
pub const CLEAN: u8 = 0;
pub const PUSHED: u8 = 1;
pub const RAW: u8 = 0;
pub const VINTAGE: u8 = 1;
pub const MODERN: u8 = 2;

/// One mode of channels 2 and 3.
#[derive(Clone, Copy)]
struct Lead {
    /// Added in series with the GAIN pot: holds V2A back.
    series: f64,
    /// Bass cut ahead of the clipping stages (Hz).
    tight: f64,
    /// Cold clipper's divider: series, shunt.
    pad: (f64, f64),
    /// Low-pass between the clipper and V3A (Hz).
    smooth: f64,
    trim: f64,
    /// Lows put back after the clipping (dB, `BODY_HZ`), so it stays tight and still sounds big.
    body: f64,
}
const LEAD: [Lead; 3] = [
    Lead { series: 1.5e6, tight: 45.0, pad: (2.2e6, 100e3), smooth: 6000.0, trim: 1.25, body: 4.5 },
    Lead { series: 0.0, tight: 60.0, pad: (680e3, 330e3), smooth: 2700.0, trim: 0.95, body: 5.0 },
    Lead { series: 0.0, tight: 110.0, pad: (680e3, 330e3), smooth: 6500.0, trim: 1.1, body: 6.0 },
];
/// Bright cap over channel 2's and channel 3's GAIN pots: channel 3 is the brighter of the two.
const BRIGHT_CAP: [f64; 2] = [80e-12, 150e-12];
/// Channel 1: CLEAN's and PUSHED's level, its bright cap and its body shelf (dB).
const CLEAN_TRIM: [f64; 2] = [2.4, 1.4];
const CLEAN_CAP: f64 = 47e-12;
const CLEAN_BODY: f64 = 5.0;
const BODY_HZ: f64 = 190.0;

/// One channel's preamp settings: knobs 0..1 and its mode.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Knobs {
    pub gain: f64,
    pub treble: f64,
    pub mid: f64,
    pub bass: f64,
    pub presence: f64,
    pub mode: u8,
    pub spongy: bool,
}

/// The power amp for a channel's switches. PRESENCE goes to the loop except in MODERN.
#[derive(Clone, Copy, PartialEq)]
pub struct Power {
    pub modern: bool,
    /// 50 WATT: two valves instead of four.
    pub half: bool,
    /// TUBE TRACKING rectifier instead of DIODE.
    pub tube: bool,
    pub spongy: bool,
}

/// Four 6L6s with less feedback round them than LEAD II's, so the cab's low resonance and upper rise come through more.
pub const RECTO_6L6: Voicing = Voicing { feedback: 0.38, spk_res: 1.9, spk_res_hz: 92.0, spk_rise: 1.5, sag: 0.09, knee: 3.6, drive: 0.62, ..LEAD_II };
/// The same amp with EL34s fitted.
pub const RECTO_EL34: Voicing = Voicing { feedback: 0.30, ot_hz: 14000.0, spk_res: 2.0, spk_res_hz: 92.0, spk_rise: 2.0, drive: 0.36, out_trim: 0.72, ..EL34 };

/// `base` with a channel's switches thrown. The valves themselves don't change, only what is round them, so this can be
/// applied to a running amp (`PowerAmp::rewire`).
pub fn voicing(base: &Voicing, p: &Power) -> Voicing {
    let mut v = *base;
    if p.modern {
        // without the loop the stage is far more sensitive; the original switches a network in to hold it back
        v.drive *= base.feedback.mul_add(-MODERN_HOLD, 1.0);
        v.feedback = 0.03;
    }
    if p.half {
        // half the current into the same transformer: it runs out of current before it runs out of voltage
        v.load *= 0.70;
        v.drive *= 1.25;
        v.sag *= 0.75;
        v.out_trim *= 0.92;
    }
    if p.tube {
        v.sag *= 2.3;
        v.knee = (v.knee * 0.8).max(2.0);
        v.out_trim *= 0.96;
    }
    if p.spongy {
        // every voltage scales, so the same curve is reached with less drive and comes out smaller
        v.drive /= SPONGY_POWER;
        v.out_trim *= SPONGY_POWER;
        v.sag *= 1.3;
    }
    v
}
const MODERN_HOLD: f64 = 1.15;

/// The cathode follower: follows its grid, but as the grid is pushed up it draws current through V3A's plate load, which
/// rounds the peaks on that side only. Volts in, volts out.
#[inline]
fn follower(v: f64) -> f64 {
    const KNEE: f64 = 25.0;
    const SPAN: f64 = 95.0;
    if v <= KNEE { v } else { let d = v - KNEE; KNEE + d / (1.0 + d / SPAN) }
}

/// A GAIN pot's divider with a bright cap from its top to its wiper, as a filter normalised to 1 at DC.
fn bright(b: &mut Biquad, fs: f64, r1: f64, r2: f64, c: f64) {
    let t = r1 * c;
    // the series resistor in front keeps the lift from running away at low settings
    let lim = (r1 + r2) / (r1 + r2 + GAIN_SERIES);
    b.analog(fs, [r1 + r2, (r1 + r2) * t, 0.0], [r1 + r2, (r2 + (1.0 - lim) * r1 + 0.12 * r1) * t, 0.0]);
}

pub struct Silverbird {
    fs: f64,
    v1a: Stage,
    v1b: Stage,
    v2a_pushed: Stage,
    v2a: Stage,
    v2b: Stage,
    v3a: Stage,
    clean_bright: Biquad,
    lead_bright: Biquad,
    clean_tone: ToneStack,
    lead_tone: ToneStack,
    tight: OnePole,
    smooth: OnePole,
    /// MODERN's PRESENCE, and the fixed top-end roll-off of the preamp's output.
    presence: Biquad,
    body: Biquad,
    dc: OnePole,
    /// Smoothed GAIN, -1 until set; the channel and settings the filters are set up for.
    gain: f64,
    ch: usize,
    last: Option<Knobs>,
    supply: f64,
}

impl Silverbird {
    /// `fs` is the rate `process` is called at (the oversampled rate).
    pub fn new(fs: f64) -> Self {
        let st = |c: Circuit| Stage::new(fs, c);
        let v1a = Circuit { vb: 360.0, rp: 220e3, rk: 1.8e3, ck: 1e-6, ro: 10e3, cc: 0.0, rs: 0.0, rg: 1e6, rgs: 68e3, cm: 130e-12, plate_lp: 0.0 };
        // V2A behind the GAIN pot (`set` replaces rs and rg)
        let v2a = Circuit { vb: 350.0, rp: 100e3, rk: 1.8e3, ck: 1e-6, ro: 49e3, cc: 22e-9, rs: GAIN_SERIES, rg: GAIN_POT, rgs: 0.0, cm: 120e-12, plate_lp: 0.0 };
        let mut dc = OnePole::default();
        dc.set_low_pass(fs, 10.0);
        Silverbird {
            fs,
            v1a: st(v1a),
            v1b: st(Circuit { rk: 1.5e3, ck: 4.7e-6, rs: 0.0, rgs: 10e3, cm: 100e-12, ..v2a }),
            v2a_pushed: st(Circuit { rs: 1e6, rg: 82e3, ..v2a }),
            v2a: st(v2a),
            v2b: st(Circuit { vb: 350.0, rp: 100e3, rk: 39e3, ck: 0.0, ro: 40e3, cc: 22e-9, rs: 470e3, rg: 1e6, rgs: 0.0, cm: 20e-12, plate_lp: 0.0 }),
            v3a: st(Circuit { vb: 360.0, rp: 220e3, rk: 1.8e3, ck: 1e-6, ro: 98e3, cc: 22e-9, rs: 0.0, rg: 330e3, rgs: 220e3, cm: 100e-12, plate_lp: 0.0 }),
            clean_bright: Biquad::default(),
            lead_bright: Biquad::default(),
            clean_tone: ToneStack::with_parts(fs, CLEAN_STACK),
            lead_tone: ToneStack::with_parts(fs, LEAD_STACK),
            tight: OnePole::default(),
            smooth: OnePole::default(),
            presence: Biquad::default(),
            body: Biquad::default(),
            dc,
            gain: -1.0,
            ch: 0,
            last: None,
            supply: 1.0,
        }
    }

    /// Back to the no-signal operating point (called when the head is selected).
    pub fn reset(&mut self) {
        for s in [&mut self.v1a, &mut self.v1b, &mut self.v2a_pushed, &mut self.v2a, &mut self.v2b, &mut self.v3a] {
            s.reset();
        }
        self.clean_bright.reset();
        self.lead_bright.reset();
        self.presence.reset();
        self.body.reset();
        self.tight.reset();
        self.smooth.reset();
        self.dc.reset();
        self.gain = -1.0;
        self.last = None;
    }

    /// Once per block of `n` base-rate samples: the selected channel (0..3) and its settings.
    pub fn set(&mut self, ch: usize, k: &Knobs, n: usize, base_rate: f64) {
        let switched = ch != self.ch || self.last.map(|l| l.mode) != Some(k.mode);
        if switched {
            // another channel's pot: no glide between them
            if ch != self.ch {
                self.gain = -1.0;
            }
            self.ch = ch;
        }
        let prev = self.gain;
        self.gain = if prev < 0.0 { k.gain } else { prev + (1.0 - (-(n as f64) / (base_rate * 0.02)).exp()) * (k.gain - prev) };
        if switched || (self.gain - prev).abs() > 1e-7 {
            let g = self.gain.clamp(0.0, 1.0);
            // (audio tapers; the lead channels' is the steeper)
            let w = g.powf(if ch == 0 { 2.2 } else { 2.8 }).max(0.001);
            let (r1, r2) = ((1.0 - w) * GAIN_POT, w * GAIN_POT);
            if ch == 0 {
                self.v1b.set_input(r1, r2);
                bright(&mut self.clean_bright, self.fs, r1, r2, CLEAN_CAP);
            } else {
                self.v2a.set_input(GAIN_SERIES + LEAD[(k.mode as usize).min(2)].series + r1, r2);
                bright(&mut self.lead_bright, self.fs, r1, r2, BRIGHT_CAP[ch - 1]);
            }
        }
        if !switched && self.last == Some(*k) {
            return;
        }
        self.last = Some(*k);
        self.supply = if k.spongy { SPONGY_PREAMP } else { 1.0 };
        if ch == 0 {
            // the MID pot is an ordinary mid control to noon, then opens up into a gain boost
            self.clean_tone.set(k.treble, k.mid * k.mid, k.bass);
        } else {
            let m = LEAD[(k.mode as usize).min(2)];
            self.lead_tone.set(k.treble, k.mid, k.bass);
            self.tight.set_low_pass(self.fs, m.tight);
            self.smooth.set_low_pass(self.fs, m.smooth);
            self.v2b.set_input(m.pad.0, m.pad.1);
        }
        self.presence.high_shelf(self.fs, 3200.0, if ch > 0 && k.mode == MODERN { -10.0 + 14.0 * k.presence } else { 0.0 });
        self.body.low_shelf(self.fs, BODY_HZ, if ch == 0 { CLEAN_BODY } else { LEAD[(k.mode as usize).min(2)].body });
    }

    /// One oversampled sample, in volts at the input jack; the result is at the level MASTER expects (after the channel's
    /// tone stack).
    #[inline]
    pub fn process(&mut self, v: f64) -> f64 {
        let mode = self.last.map_or(0, |k| k.mode);
        // a lower supply shrinks every curve by the same factor in both directions
        let v = self.v1a.process(v / self.supply);
        let y = if self.ch == 0 {
            let v = if mode == PUSHED { -self.v2a_pushed.process(v) * PUSHED_PAD } else { v };
            let v = self.clean_tone.process(v);
            let v = self.v1b.process(self.clean_bright.process(v));
            self.body.process(self.dc.high_pass(v)) * OUT_SCALE * CLEAN_TRIM[(mode as usize).min(1)]
        } else {
            let v = self.tight.high_pass(v);
            let v = self.v2a.process(self.lead_bright.process(v));
            let v = self.smooth.low_pass(self.v2b.process(v));
            let v = follower(self.v3a.process(v));
            let v = self.lead_tone.process(self.dc.high_pass(v) * OUT_SCALE) * STACK_MAKEUP;
            self.body.process(self.presence.process(v)) * LEAD[(mode as usize).min(2)].trim
        };
        y * self.supply
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::amp_hg::INPUT_VOLTS;
    use crate::dsp::power_amp::PowerAmp;
    use std::f64::consts::PI;

    const FS: f64 = 192000.0;
    const MODES: [(usize, u8, &str); 8] = [(0, 0, "1 CLEAN"), (0, 1, "1 PUSHED"), (1, 0, "2 RAW"), (1, 1, "2 VINTAGE"), (1, 2, "2 MODERN"), (2, 0, "3 RAW"), (2, 1, "3 VINTAGE"), (2, 2, "3 MODERN")];

    fn knobs(gain: f64, mode: u8) -> Knobs {
        Knobs { gain, treble: 0.5, mid: 0.5, bass: 0.5, presence: 0.5, mode, spongy: false }
    }

    fn at(ch: usize, k: Knobs) -> Silverbird {
        let mut m = Silverbird::new(FS);
        m.set(ch, &k, 256, 48000.0);
        m
    }

    /// RMS, and the share of the output that is not the fundamental.
    fn tone(mut f: impl FnMut(f64) -> f64, amp: f64, hz: f64) -> (f64, f64) {
        let n = FS as usize / 4;
        let w = 2.0 * PI * hz / FS;
        // whole periods over the measured half
        let from = n / 2;
        let len = ((n - from) as f64 * hz / FS).floor() * FS / hz;
        let (mut s, mut c, mut e, mut mean, mut k) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..from + len as usize {
            let x = w * i as f64;
            let y = f(amp * x.sin());
            assert!(y.is_finite());
            if i >= from {
                s += y * x.sin();
                c += y * x.cos();
                e += y * y;
                mean += y;
                k += 1.0;
            }
        }
        let tot = e / k - (mean / k) * (mean / k);
        let fund = 2.0 * (s * s + c * c) / (k * k);
        (tot.sqrt(), ((tot - fund).max(0.0) / tot).sqrt())
    }

    /// dB the output falls when the input falls 20 dB: 20 for clean, near 0 for saturated.
    fn drop_db(ch: usize, k: Knobs) -> f64 {
        let v = 0.2 * INPUT_VOLTS;
        let (mut a, mut b) = (at(ch, k), at(ch, k));
        20.0 * (tone(|x| a.process(x), v, 220.0).0 / tone(|x| b.process(x), v * 0.1, 220.0).0).log10()
    }

    #[test]
    fn modes_are_ordered_by_gain() {
        let mut d = vec![];
        for (ch, mode, name) in MODES {
            let mut m = at(ch, knobs(0.5, mode));
            let (rms, thd) = tone(|x| m.process(x), 0.2 * INPUT_VOLTS, 220.0);
            let x = drop_db(ch, knobs(0.5, mode));
            println!("{name:10} {:+.1} dB, thd {:.1}%, -20 dB in -> {x:.1} dB out", 20.0 * rms.log10(), thd * 100.0);
            assert!(rms > 1e-2 && rms < 4.0, "{name}");
            d.push(x);
        }
        assert!(d[0] > d[1] + 3.0, "PUSHED has far more gain than CLEAN");
        for c in [2, 5] {
            assert!(d[c] > d[c + 1] + 2.0, "RAW has less gain than VINTAGE");
        }
    }

    #[test]
    #[ignore]
    fn gain_table() {
        for (ch, mode, name) in MODES {
            for g in [0.2, 0.35, 0.5, 0.7, 1.0] {
                let mut m = at(ch, knobs(g, mode));
                let (rms, thd) = tone(|x| m.process(x), 0.2 * INPUT_VOLTS, 220.0);
                println!("{name:10} gain {g:.2}: {:+.1} dB, thd {:.1}%, drop {:.1}", 20.0 * rms.log10(), thd * 100.0, drop_db(ch, knobs(g, mode)));
            }
        }
    }

    #[test]
    fn clean_is_clean_and_mid_adds_gain() {
        let mut m = at(0, knobs(0.4, CLEAN));
        let (lo, thd) = tone(|x| m.process(x), 0.15 * INPUT_VOLTS, 220.0);
        println!("CLEAN at 4: thd {:.1}%", thd * 100.0);
        assert!(thd < 0.08);
        let mut m = at(0, Knobs { mid: 1.0, ..knobs(0.4, CLEAN) });
        let (hi, _) = tone(|x| m.process(x), 0.15 * INPUT_VOLTS, 220.0);
        println!("MID 5 -> 10: {:+.1} dB", 20.0 * (hi / lo).log10());
        assert!(hi > 1.4 * lo);
    }

    #[test]
    fn presence_is_in_the_preamp_only_in_modern() {
        let level = |mode: u8, p: f64| {
            let mut m = at(2, Knobs { presence: p, ..knobs(0.3, mode) });
            tone(|x| m.process(x), 0.002, 6000.0).0
        };
        assert!((level(VINTAGE, 1.0) / level(VINTAGE, 0.0) - 1.0).abs() < 1e-6);
        assert!(level(MODERN, 1.0) > 2.0 * level(MODERN, 0.0));
    }

    #[test]
    fn power_switches() {
        let run = |base: Voicing, p: Power, amp: f64, hz: f64| {
            let mut a = PowerAmp::with_voicing(FS, base);
            a.rewire(voicing(&base, &p));
            a.set(if p.modern { 0.0 } else { 0.5 }, 0.0);
            tone(|x| a.process(x), amp, hz).0 / (amp / 2f64.sqrt())
        };
        let bold = Power { modern: false, half: false, tube: false, spongy: false };
        for (name, base) in [("6L6", RECTO_6L6), ("EL34", RECTO_EL34)] {
            for (sw, p) in [
                ("100W diode bold", bold),
                ("modern", Power { modern: true, ..bold }),
                ("50W", Power { half: true, ..bold }),
                ("tube", Power { tube: true, ..bold }),
                ("spongy", Power { spongy: true, ..bold }),
                ("50W tube spongy", Power { half: true, tube: true, spongy: true, ..bold }),
            ] {
                let g = |a: f64, f: f64| 20.0 * run(base, p, a, f).log10();
                println!("{name:5} {sw:16} small 500 Hz {:+.1} dB | 92 Hz {:+.1}, 4k {:+.1} re 500 | full-drive out {:.2}", g(0.01, 500.0), g(0.01, 92.0) - g(0.01, 500.0), g(0.01, 4000.0) - g(0.01, 500.0), run(base, p, 3.0, 220.0) * 3.0 / 2f64.sqrt());
            }
            let full = |p: Power| run(base, p, 3.0, 220.0);
            // fewer valves, a softer rectifier and a lower supply all leave less clean power
            assert!(full(Power { half: true, ..bold }) < full(bold));
            assert!(full(Power { tube: true, ..bold }) < full(bold));
            assert!(full(Power { spongy: true, ..bold }) < 0.9 * full(bold));
            // MODERN lets the cab's resonance through
            let bump = |p: Power| run(base, p, 0.01, 92.0) / run(base, p, 0.01, 500.0);
            assert!(bump(Power { modern: true, ..bold }) > 1.1 * bump(bold));
        }
    }

    #[test]
    fn silence_stays_silent_and_overdrive_recovers() {
        for (ch, mode, name) in MODES {
            let mut m = at(ch, knobs(1.0, mode));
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
            println!("{name:10} peak {peak:.2}, tail {tail:e}");
            assert!(peak < 8.0 && tail < 1e-3, "{name}");
        }
    }
}
