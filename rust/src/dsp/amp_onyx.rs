//! The ONYX head: a two-channel head in the Mark IIC+ family. RHYTHM and LEAD share VOLUME 1 and one set of tone controls,
//! LEAD adds two cascaded stages of its own, and a five-band graphic EQ sits behind everything.
//!
//! The signal path and the controls follow the owner's manual, with the same circuit-level triode stages as LEAD II
//! (`amp_hg`). The part values are typical ones for this family of circuit, voiced by ear and by measurement, not a copy of
//! one schematic:
//! - V1A, then the tone stack, then VOLUME 1 with its BRIGHT cap, then V1B. The tone controls come before the clipping, so
//!   they shape what is distorted (a lean, tight signal) more than how the result sounds; that is the EQ's job.
//! - RHYTHM goes from there to the mixer stage V2A, whose output is the preamp's.
//! - LEAD takes the same signal through LEAD DRIVE, V3B and V4A (small cathode caps keep their lows tight, low-passes keep
//!   their tops smooth) and LEAD MASTER, and into the same mixer stage.
//! - Pulls: BRIGHT (the cap over VOLUME 1), TREBLE SHIFT (a larger treble cap, on LEAD only), BASS SHIFT (lows put in ahead
//!   of VOLUME 1), DEEP (lows put in behind the clipping), LEAD (the channel), LEAD BRIGHT (upper harmonics on LEAD).
//! - Then, in `amp.rs`: the spring tank, DEEP, MASTER, the EQ and the power amp: SIMUL (6L6s with a moderate feedback loop) or
//!   CLASS A (fewer valves, biased hot, with little loop).

use super::amp_hg::{Circuit, Stage};
use super::filters::{Biquad, OnePole, ToneStack};
use super::power_amp::{Voicing, LEAD_II};

/// Plate swing of the mixer stage (volts) -> the level the MASTER expects (LEAD II's scale).
const OUT_SCALE: f64 = 1.0 / 150.0;
const POT: f64 = 1e6;
/// Tone stack: [treble, bass, mid pots, slope, treble, bass, mid caps]; and with TREBLE's SHIFT pulled.
const STACK: [f64; 7] = [250e3, 250e3, 10e3, 150e3, 250e-12, 100e-9, 47e-9];
const SHIFT_STACK: [f64; 7] = [250e3, 250e3, 10e3, 150e3, 750e-12, 100e-9, 47e-9];
/// BASS's SHIFT: (Hz, dB) put in early, ahead of VOLUME 1. MASTER's DEEP: put in behind the clipping.
const BASS_SHIFT: (f64, f64) = (85.0, 7.0);
const DEEP: (f64, f64) = (110.0, 6.0);
/// BRIGHT's cap over VOLUME 1, and the resistance feeding that pot.
const BRIGHT_CAP: f64 = 180e-12;
const VOLUME_FEED: f64 = 150e3;
/// LEAD MASTER's BRIGHT: a shelf on the lead channel's upper harmonics.
const LEAD_BRIGHT: (f64, f64) = (2600.0, 6.0);
/// Resistor ahead of LEAD DRIVE, the divider into the second lead stage, and the low-passes after the two.
const DRIVE_SERIES: f64 = 470e3;
const LEAD_PAD: (f64, f64) = (220e3, 220e3);
const LEAD_LP: (f64, f64) = (9000.0, 6800.0);
/// What reaches the mixer stage's grid from each channel, and the channels' levels behind it.
const RHYTHM_MIX: f64 = 1.0 / 28.0;
const LEAD_MIX: f64 = 1.0 / 130.0;
const RHYTHM_TRIM: f64 = 2.6;
const LEAD_TRIM: f64 = 1.6;
/// Body put back behind the clipping (dB): the tone stack is ahead of it, so both channels clip a lean signal.
const BODY_HZ: f64 = 280.0;
const RHYTHM_BODY: f64 = 3.0;
const LEAD_BODY: f64 = 5.5;

pub const BANDS: usize = 5;
const BAND_HZ: [f64; BANDS] = [80.0, 240.0, 750.0, 2200.0, 6600.0];
const BAND_Q: f64 = 0.85;

/// The head's settings: knobs 0..1 (EQ bands 0.5 = flat) and the pulls. `eq_on` is the EQ toggle resolved for the channel.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Knobs {
    pub volume: f64,
    pub treble: f64,
    pub bass: f64,
    pub middle: f64,
    pub lead_drive: f64,
    pub lead_master: f64,
    pub eq: [f64; BANDS],
    pub lead: bool,
    pub bright: bool,
    pub treble_shift: bool,
    pub bass_shift: bool,
    pub deep: bool,
    pub lead_bright: bool,
    pub eq_on: bool,
}

/// The power amp, SIMUL: 6L6s held by a moderate loop, big and tight.
pub const SIMUL: Voicing = Voicing { feedback: 0.55, spk_res: 1.8, spk_res_hz: 95.0, spk_rise: 1.7, sag: 0.08, knee: 3.4, drive: 0.80, presence_hz: 1500.0, ot_hz: 16000.0, ..LEAD_II };
/// CLASS A: the two outer valves alone, biased hot with next to no loop, so they give way earlier and more smoothly.
pub const CLASS_A: Voicing = Voicing {
    bias: 46.0,
    cutoff: 60.0,
    law: 1.4,
    feedback: 0.28,
    load: 0.80,
    spk_res: 2.1,
    spk_res_hz: 95.0,
    spk_rise: 1.7,
    sag: 0.15,
    knee: 2.3,
    drive: 0.72,
    out_trim: 0.66,
    presence_hz: 1500.0,
    ot_hz: 13000.0,
    ..LEAD_II
};

fn db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

pub struct Onyx {
    fs: f64,
    v1a: Stage,
    v1b: Stage,
    v3b: Stage,
    v4a: Stage,
    v2a: Stage,
    tone: ToneStack,
    tone_shift: ToneStack,
    bright: Biquad,
    bass_shift: Biquad,
    lead_bright: Biquad,
    deep: Biquad,
    body: Biquad,
    eq: [Biquad; BANDS],
    lp1: OnePole,
    lp2: OnePole,
    dc: OnePole,
    /// Smoothed VOLUME 1 and LEAD DRIVE, -1 until set; LEAD MASTER's gain, its target and its per-sample smoothing.
    vol: f64,
    drive: f64,
    lm: f64,
    lm_t: f64,
    lm_k: f64,
    /// Each band's smoothed gain (dB), and whether any is not flat.
    eq_db: [f64; BANDS],
    eq_live: bool,
    last: Option<Knobs>,
}

impl Onyx {
    /// `fs` is the rate `process` is called at (the oversampled rate).
    pub fn new(fs: f64) -> Self {
        let st = |c: Circuit| Stage::new(fs, c);
        let lp = |hz: f64| {
            let mut o = OnePole::default();
            o.set_low_pass(fs, hz);
            o
        };
        Onyx {
            fs,
            v1a: st(Circuit { vb: 380.0, rp: 150e3, rk: 1.5e3, ck: 22e-6, ro: 10e3, cc: 0.0, rs: 0.0, rg: 1e6, rgs: 10e3, cm: 130e-12, plate_lp: 0.0 }),
            // behind VOLUME 1 (`set` replaces rs and rg)
            v1b: st(Circuit { vb: 380.0, rp: 100e3, rk: 1.5e3, ck: 22e-6, ro: 60e3, cc: 22e-9, rs: 0.0, rg: POT, rgs: 0.0, cm: 110e-12, plate_lp: 0.0 }),
            // behind LEAD DRIVE (likewise)
            v3b: st(Circuit { vb: 370.0, rp: 82e3, rk: 1.5e3, ck: 2.2e-6, ro: 40e3, cc: 22e-9, rs: DRIVE_SERIES, rg: POT, rgs: 0.0, cm: 110e-12, plate_lp: 0.0 }),
            v4a: st(Circuit { vb: 370.0, rp: 274e3, rk: 3.3e3, ck: 0.22e-6, ro: 35e3, cc: 22e-9, rs: LEAD_PAD.0, rg: LEAD_PAD.1, rgs: 0.0, cm: 90e-12, plate_lp: 0.0 }),
            v2a: st(Circuit { vb: 380.0, rp: 120e3, rk: 1.5e3, ck: 2.2e-6, ro: 50e3, cc: 22e-9, rs: 0.0, rg: 220e3, rgs: 0.0, cm: 60e-12, plate_lp: 0.0 }),
            tone: ToneStack::with_parts(fs, STACK),
            tone_shift: ToneStack::with_parts(fs, SHIFT_STACK),
            bright: Biquad::default(),
            bass_shift: Biquad::default(),
            lead_bright: Biquad::default(),
            deep: Biquad::default(),
            body: Biquad::default(),
            eq: Default::default(),
            lp1: lp(LEAD_LP.0),
            lp2: lp(LEAD_LP.1),
            dc: lp(10.0),
            vol: -1.0,
            drive: -1.0,
            lm: 0.0,
            lm_t: 0.0,
            lm_k: 1.0 - (-1.0 / (fs * 0.01)).exp(),
            eq_db: [0.0; BANDS],
            eq_live: false,
            last: None,
        }
    }

    /// Back to the no-signal operating point (called when the head is selected).
    pub fn reset(&mut self) {
        for s in [&mut self.v1a, &mut self.v1b, &mut self.v3b, &mut self.v4a, &mut self.v2a] {
            s.reset();
        }
        for b in [&mut self.bright, &mut self.bass_shift, &mut self.lead_bright, &mut self.deep, &mut self.body].into_iter().chain(&mut self.eq) {
            b.reset();
        }
        for o in [&mut self.lp1, &mut self.lp2, &mut self.dc] {
            o.reset();
        }
        self.vol = -1.0;
        self.drive = -1.0;
        self.last = None;
    }

    /// Once per block of `n` base-rate samples.
    pub fn set(&mut self, k: &Knobs, n: usize, base_rate: f64) {
        let last = self.last;
        let fresh = last.is_none();
        let a = 1.0 - (-(n as f64) / (base_rate * 0.02)).exp();
        let glide = |prev: f64, to: f64| if prev < 0.0 { to } else { prev + a * (to - prev) };
        let (pv, pd) = (self.vol, self.drive);
        self.vol = glide(pv, k.volume);
        self.drive = glide(pd, k.lead_drive);
        if fresh || (self.vol - pv).abs() > 1e-7 || last.map(|l| l.bright) != Some(k.bright) {
            let w = self.vol.clamp(0.0, 1.0).powf(2.4).max(0.0005);
            let (r1, r2) = ((1.0 - w) * POT, w * POT);
            self.v1b.set_input(r1, r2);
            if k.bright {
                // the cap bridges the pot from top to wiper: a big lift low down, none at 10
                let t = r1 * BRIGHT_CAP;
                let lim = (r1 + r2) / (r1 + r2 + VOLUME_FEED);
                self.bright.analog(self.fs, [r1 + r2, (r1 + r2) * t, 0.0], [r1 + r2, (r2 + (1.0 - lim) * r1 + 0.10 * r1) * t, 0.0]);
            } else {
                self.bright.analog(self.fs, [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
            }
        }
        if fresh || (self.drive - pd).abs() > 1e-7 {
            let w = self.drive.clamp(0.0, 1.0).powf(3.0).max(0.0005);
            self.v3b.set_input(DRIVE_SERIES + (1.0 - w) * POT, w * POT);
        }
        self.lm_t = db(26.0 * (k.lead_master - 0.5)) * (k.lead_master * 8.0).min(1.0);
        if last.map(|l| l.lead) != Some(k.lead) {
            self.lm = self.lm_t;
        }

        // the EQ's faders glide; with the toggle OUT every band goes to flat
        self.eq_live = false;
        for i in 0..BANDS {
            let to = if k.eq_on { crate::spec::eq_db(1.0) * 2.0 * (k.eq[i] - 0.5) } else { 0.0 };
            let was = self.eq_db[i];
            let mut now = if fresh { to } else { was + a * (to - was) };
            if (now - to).abs() < 1e-4 {
                now = to;
            }
            if fresh || now != was {
                self.eq[i].peak_matched(self.fs, BAND_HZ[i], BAND_Q, now);
            }
            self.eq_db[i] = now;
            self.eq_live |= now != 0.0;
        }
        if last == Some(*k) {
            return;
        }
        self.last = Some(*k);
        let tone = if k.lead && k.treble_shift { &mut self.tone_shift } else { &mut self.tone };
        tone.set(k.treble, k.middle, k.bass);
        let pulled = |on: bool, db: f64| if on { db } else { 0.0 };
        self.bass_shift.low_shelf(self.fs, BASS_SHIFT.0, pulled(k.bass_shift, BASS_SHIFT.1));
        self.deep.low_shelf(self.fs, DEEP.0, pulled(k.deep, DEEP.1));
        self.body.low_shelf(self.fs, BODY_HZ, if k.lead { LEAD_BODY } else { RHYTHM_BODY });
        self.lead_bright.high_shelf(self.fs, LEAD_BRIGHT.0, pulled(k.lead_bright, LEAD_BRIGHT.1));
    }

    /// One oversampled sample, in volts at the input jack, to the preamp's output: what the reverb is fed from.
    #[inline]
    pub fn process(&mut self, v: f64) -> f64 {
        let (lead, shift) = self.last.map_or((false, false), |k| (k.lead, k.lead && k.treble_shift));
        let v = self.v1a.process(v);
        let v = if shift { self.tone_shift.process(v) } else { self.tone.process(v) };
        let v = self.v1b.process(self.bright.process(self.bass_shift.process(v)));
        let v = if lead {
            let v = self.lp1.low_pass(self.v3b.process(v));
            let v = self.lp2.low_pass(self.v4a.process(v));
            self.lm += self.lm_k * (self.lm_t - self.lm);
            -self.lead_bright.process(v) * self.lm * LEAD_MIX
        } else {
            v * RHYTHM_MIX
        };
        let v = self.v2a.process(v);
        self.body.process(self.dc.high_pass(v)) * OUT_SCALE * if lead { LEAD_TRIM } else { RHYTHM_TRIM }
    }

    /// DEEP, just ahead of the MASTER.
    #[inline]
    pub fn deepen(&mut self, v: f64) -> f64 {
        self.deep.process(v)
    }

    /// The graphic EQ, after the MASTER.
    #[inline]
    pub fn equalise(&mut self, mut v: f64) -> f64 {
        if self.eq_live {
            for b in &mut self.eq {
                v = b.process(v);
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::amp_hg::INPUT_VOLTS;
    use crate::dsp::power_amp::PowerAmp;
    use std::f64::consts::PI;

    const FS: f64 = 192000.0;

    fn rhythm(volume: f64) -> Knobs {
        Knobs { volume, treble: 0.6, bass: 0.3, middle: 0.4, lead_drive: 0.5, lead_master: 0.5, eq: [0.5; BANDS], ..Default::default() }
    }
    fn lead(drive: f64) -> Knobs {
        Knobs { lead: true, lead_drive: drive, ..rhythm(0.7) }
    }
    fn at(k: Knobs) -> Onyx {
        let mut m = Onyx::new(FS);
        m.set(&k, 256, 48000.0);
        m
    }

    /// RMS, and the share of the output that is not the fundamental.
    fn tone(mut f: impl FnMut(f64) -> f64, amp: f64, hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * hz / FS;
        let from = FS as usize / 8;
        let len = (from as f64 * hz / FS).floor() * FS / hz;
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
    /// The whole preamp (with DEEP and the EQ) at a small signal, dB.
    fn small(k: Knobs, hz: f64) -> f64 {
        let mut m = at(k);
        20.0 * tone(|x| { let v = m.process(x); let v = m.deepen(v); m.equalise(v) }, 0.0005, hz).0.log10()
    }
    /// dB the output falls when the input falls 20 dB: 20 for clean, near 0 for saturated.
    fn drop_db(k: Knobs) -> f64 {
        let v = 0.2 * INPUT_VOLTS;
        let (mut a, mut b) = (at(k), at(k));
        20.0 * (tone(|x| a.process(x), v, 220.0).0 / tone(|x| b.process(x), v * 0.1, 220.0).0).log10()
    }

    #[test]
    fn rhythm_is_clean_low_and_breaks_up_high() {
        let thd = |vol: f64| { let mut m = at(rhythm(vol)); tone(|x| m.process(x), 0.15 * INPUT_VOLTS, 220.0).1 };
        let (lo, hi) = (thd(0.35), thd(1.0));
        println!("RHYTHM thd: VOLUME 1 at 3.5 {:.1}%, at 10 {:.1}%", lo * 100.0, hi * 100.0);
        assert!(lo < 0.05 && hi > 2.0 * lo);
    }

    #[test]
    fn lead_has_more_gain_and_drive_sets_it() {
        let d: Vec<f64> = [0.2, 0.4, 0.6, 1.0].iter().map(|&g| drop_db(lead(g))).collect();
        let r = drop_db(rhythm(0.7));
        println!("-20 dB in: RHYTHM {r:.1} dB, LEAD by DRIVE {d:.1?}");
        assert!(r > d[1] + 3.0);
        assert!(d.windows(2).all(|w| w[0] > w[1]), "more DRIVE, more saturation");
        assert!(d[2] < 8.0, "LEAD at 6 sustains");
    }

    #[test]
    fn pulls_do_what_they_say() {
        let l = lead(0.5);
        let gain = |k: Knobs, base: Knobs, hz: f64| small(k, hz) - small(base, hz);
        let r = rhythm(0.4);
        assert!(gain(Knobs { bright: true, ..r }, r, 4000.0) > 4.0 && gain(Knobs { bright: true, ..r }, r, 100.0).abs() < 1.0, "BRIGHT");
        assert!(gain(Knobs { treble_shift: true, ..l }, l, 900.0) > 1.0, "TREBLE SHIFT lifts the upper mids on LEAD");
        assert!(gain(Knobs { treble_shift: true, ..r }, r, 900.0).abs() < 1e-6, "and does nothing on RHYTHM");
        for (n, k) in [("BASS SHIFT", Knobs { bass_shift: true, ..r }), ("DEEP", Knobs { deep: true, ..r })] {
            assert!(gain(k, r, 60.0) > 3.0 && gain(k, r, 2000.0).abs() < 0.3, "{n}");
        }
        assert!(gain(Knobs { lead_bright: true, ..l }, l, 6000.0) > 3.0, "LEAD BRIGHT");
        assert!(gain(Knobs { lead_bright: true, ..r }, r, 6000.0).abs() < 1e-6);
    }

    #[test]
    fn eq_bands_reach_12_db_and_out_is_flat() {
        let r = rhythm(0.4);
        for (i, hz) in BAND_HZ.into_iter().enumerate() {
            for (v, want) in [(1.0, 12.0), (0.0, -12.0)] {
                let mut k = Knobs { eq_on: true, ..r };
                k.eq[i] = v;
                let g = small(k, hz) - small(r, hz);
                assert!((g - want).abs() < 0.3, "{hz} Hz: {g:.2}");
                k.eq_on = false;
                assert!((small(k, hz) - small(r, hz)).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn class_a_gives_way_first() {
        let run = |v: Voicing, amp: f64| {
            let mut a = PowerAmp::with_voicing(FS, v);
            a.set(0.5, 0.2);
            tone(|x| a.process(x), amp, 220.0)
        };
        for (n, v) in [("SIMUL", SIMUL), ("CLASS A", CLASS_A)] {
            println!("{n:8} small {:+.1} dB, full-drive {:.2}", 20.0 * (run(v, 0.01).0 * 2f64.sqrt() / 0.01).log10(), run(v, 3.0).0);
        }
        assert!(run(CLASS_A, 3.0).0 < run(SIMUL, 3.0).0);
        assert!(run(CLASS_A, 0.4).1 > run(SIMUL, 0.4).1);
    }

    #[test]
    fn silence_stays_silent_and_overdrive_recovers() {
        for (name, k) in [("RHYTHM", rhythm(1.0)), ("LEAD", Knobs { volume: 1.0, lead_master: 1.0, ..lead(1.0) })] {
            let mut m = at(k);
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
            println!("{name:7} peak {peak:.2}, tail {tail:e}");
            assert!(peak < 12.0 && tail < 1e-3, "{name}");
        }
    }
}
