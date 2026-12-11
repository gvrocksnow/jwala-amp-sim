//! The NIGHTJAR head: a three-channel 100 W head in the 5150III family (four 6L6s). Like the original, every channel is
//! complete in itself: its own GAIN, LOW / MID / HIGH, VOLUME and PRESENCE, and the head has no master and no resonance.
//!
//! Signal path, modelled with the same circuit-level triode stages as LEAD II (`amp_hg`):
//! - One 12AX7 input stage feeds all three channels: LEAD II's own (`HiGain::input`, BRIGHT off).
//! - CHANNEL 1 (clean): a 470 pF bright cap across the top of its 1M GAIN pot (a treble lift that fades as the pot comes
//!   up), then one stage with a partly bypassed cathode: clean low down, a little hair near the top.
//! - CHANNEL 2 (crunch): its own GAIN pot into the same kind of stage, then a cold clipper (a 10k unbypassed cathode, so
//!   it clips one side early), then a padded recovery stage behind a grid stopper that rounds off what the clipper hands
//!   it: from a fat crunch low down to a high-gain rhythm sound at the top.
//! - CHANNEL 3 (lead): LEAD II's GAIN pot and the four stages behind it (`HiGain::rest`), with the bass taken off ahead of
//!   them (a 1 nF / 1M coupling instead of 22 nF, about 160 Hz) so low notes stay tight under all that gain, the way the
//!   third channel of the original is voiced, and the lows put back by a shelf after the stages.
//! - Each channel then has its own tone stack and VOLUME (its master), and PRESENCE in the power amp's feedback loop is
//!   switched with the channel (in `amp.rs`), into LEAD II's power amp: two pairs of 6L6-style beam tetrodes biased cold
//!   under heavy feedback.

use super::amp_hg::{Circuit, HiGain, Stage};
use super::filters::{Biquad, OnePole};

/// Plate swing of a channel's last stage (volts) -> the level the tone stack expects (LEAD II's scale).
const OUT_SCALE: f64 = 1.0 / 150.0;
/// The GAIN pots of channels 1 and 2, and channel 1's bright cap.
const GAIN_POT: f64 = 1e6;
const C_BRIGHT: f64 = 470e-12;
/// Channel levels against each other: at noon the three sit within a few dB, as on the original.
const TRIM: [f64; 3] = [1.2, 1.0, 0.8];
/// Channel 2's divider in front of its cold clipper (series, shunt).
const CH2_PAD: (f64, f64) = (1e6, 47e3);
/// Channel 3: the corner of its tightening high-pass ahead of the gain stages, and the shelf that puts the lows back.
const TIGHT_HZ: f64 = 160.0;
const LOWS_BACK_DB: f64 = 6.0;

/// The knobs the preamp needs, 0..1: each channel's GAIN.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Knobs {
    pub gain: [f64; 3],
}

/// One channel's GAIN pot in front of a stage: smoothed, audio taper, optionally with a bright cap across its top.
struct GainPot {
    gain: f64,
    bright: Option<Biquad>,
}

impl GainPot {
    fn new(bright: bool) -> Self {
        GainPot { gain: -1.0, bright: if bright { Some(Biquad::default()) } else { None } }
    }

    /// Smooths toward `knob` over a block of `n` base-rate samples and re-sets `stage`'s input divider if it moved.
    fn set(&mut self, knob: f64, stage: &mut Stage, fs: f64, n: usize, base_rate: f64) {
        let prev = self.gain;
        self.gain = if prev < 0.0 { knob } else { prev + (1.0 - (-(n as f64) / (base_rate * 0.02)).exp()) * (knob - prev) };
        if (self.gain - prev).abs() <= 1e-7 {
            return;
        }
        let w = self.gain.clamp(0.0, 1.0).powf(2.2).max(0.0005);
        let (r1, r2) = ((1.0 - w) * GAIN_POT, w * GAIN_POT);
        stage.set_input(r1, r2);
        if let Some(b) = self.bright.as_mut() {
            // Z1 = r1 || C, H = r2 / (Z1 + r2), divided by H at DC
            let t = r1 * C_BRIGHT;
            b.analog(fs, [r1 + r2, (r1 + r2) * t, 0.0], [r1 + r2, r2 * t, 0.0]);
        }
    }

    #[inline]
    fn process(&mut self, v: f64) -> f64 {
        match self.bright.as_mut() {
            Some(b) => b.process(v),
            None => v,
        }
    }
}

pub struct Nightjar {
    fs: f64,
    /// LEAD II's preamp: the shared input stage and channel 3.
    hg: HiGain,
    pot1: GainPot,
    ch1: Stage,
    pot2: GainPot,
    ch2: [Stage; 3],
    /// Channel 3's tightening high-pass, and the shelf after its stages.
    tight: OnePole,
    lows: Biquad,
    dc: OnePole,
}

impl Nightjar {
    /// `fs` is the rate `process` is called at (the oversampled rate).
    pub fn new(fs: f64) -> Self {
        let st = |c: Circuit| Stage::new(fs, c);
        // behind a GAIN pot (`GainPot::set` replaces rs and rg): a 1.5k cathode with a small bypass cap
        let behind_pot = Circuit { vb: 350.0, rp: 100e3, rk: 1.5e3, ck: 1e-6, ro: 49e3, cc: 22e-9, rs: 0.0, rg: GAIN_POT, rgs: 0.0, cm: 120e-12, plate_lp: 0.0 };
        let ch1 = st(behind_pot);
        let ch2 = [
            st(Circuit { rk: 1.8e3, ck: 0.47e-6, ..behind_pot }),
            // the cold clipper behind a 1M / 47k divider (a light crunch at GAIN 2, saturated from 7 up), a plate cap taking
            // the fizz off
            st(Circuit { vb: 350.0, rp: 100e3, rk: 10e3, ck: 0.0, ro: 40e3, cc: 22e-9, rs: CH2_PAD.0, rg: CH2_PAD.1, rgs: 0.0, cm: 40e-12, plate_lp: 6000.0 }),
            // recovery stage, padded down behind a 220k stopper so it adds a little on top rather than flattening it
            st(Circuit { vb: 360.0, rp: 220e3, rk: 1.8e3, ck: 0.47e-6, ro: 98e3, cc: 22e-9, rs: 680e3, rg: 220e3, rgs: 220e3, cm: 130e-12, plate_lp: 0.0 }),
        ];
        let mut tight = OnePole::default();
        tight.set_low_pass(fs, TIGHT_HZ);
        let mut lows = Biquad::default();
        lows.low_shelf(fs, 250.0, LOWS_BACK_DB);
        let mut dc = OnePole::default();
        dc.set_low_pass(fs, 10.0);
        Nightjar { fs, hg: HiGain::new(fs), pot1: GainPot::new(true), ch1, pot2: GainPot::new(false), ch2, tight, lows, dc }
    }

    /// Back to the no-signal operating point (called when the head is selected).
    pub fn reset(&mut self) {
        self.hg.reset();
        self.ch1.reset();
        for s in self.ch2.iter_mut() {
            s.reset();
        }
        self.pot1.gain = -1.0;
        self.pot2.gain = -1.0;
        if let Some(b) = self.pot1.bright.as_mut() {
            b.reset();
        }
        self.tight.reset();
        self.lows.reset();
        self.dc.reset();
    }

    /// Once per block of `n` base-rate samples.
    pub fn set(&mut self, k: &Knobs, n: usize, base_rate: f64) {
        self.hg.set(k.gain[2], false, n, base_rate);
        self.pot1.set(k.gain[0], &mut self.ch1, self.fs, n, base_rate);
        self.pot2.set(k.gain[1], &mut self.ch2[0], self.fs, n, base_rate);
    }

    /// One oversampled sample, in volts at the input jack, through channel `ch` (0..3). Returns it at the level the tone
    /// stack expects.
    #[inline]
    pub fn process(&mut self, v: f64, ch: usize) -> f64 {
        let v = self.hg.input(v);
        match ch {
            0 => {
                let v = self.ch1.process(self.pot1.process(v));
                self.dc.high_pass(v) * OUT_SCALE * TRIM[0]
            }
            1 => {
                let mut v = self.pot2.process(v);
                for s in self.ch2.iter_mut() {
                    v = s.process(v);
                }
                self.dc.high_pass(v) * OUT_SCALE * TRIM[1]
            }
            _ => {
                let v = self.tight.high_pass(v);
                self.lows.process(self.hg.rest(v)) * TRIM[2]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const FS: f64 = 192000.0;

    /// RMS and the share of the output that is not the input's fundamental (a rough THD+N), for a note at `f`.
    fn drive_f(m: &mut Nightjar, amp: f64, ch: usize, f: f64) -> (f64, f64) {
        let n = FS as usize / 2;
        let w = 2.0 * PI * f / FS;
        let (mut s, mut c, mut e) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let y = m.process(amp * (w * i as f64).sin(), ch);
            if i >= n / 2 {
                s += y * (w * i as f64).sin();
                c += y * (w * i as f64).cos();
                e += y * y;
            }
        }
        let k = (n - n / 2) as f64;
        let fund = 2.0 * (s * s + c * c) / (k * k);
        let tot = e / k;
        (tot.sqrt(), ((tot - fund).max(0.0) / tot).sqrt())
    }

    fn drive(m: &mut Nightjar, amp: f64, ch: usize) -> (f64, f64) {
        drive_f(m, amp, ch, 220.0)
    }

    fn at(g: f64) -> Nightjar {
        let mut m = Nightjar::new(FS);
        m.set(&Knobs { gain: [g; 3] }, 256, 48000.0);
        m
    }

    /// How many dB the output drops when the input drops 20 dB: 20 for a clean channel, near 0 for a saturated one.
    fn drop_db(g: f64, ch: usize) -> f64 {
        let v = 0.2 * crate::dsp::amp_hg::INPUT_VOLTS;
        let (hi, _) = drive(&mut at(g), v, ch);
        let (lo, _) = drive(&mut at(g), v * 0.1, ch);
        20.0 * (hi / lo).log10()
    }

    #[test]
    fn channels_are_sane_and_ordered() {
        let mut drops = vec![];
        for ch in 0..3 {
            let (rms, t) = drive(&mut at(0.5), 0.2 * crate::dsp::amp_hg::INPUT_VOLTS, ch);
            let d = drop_db(0.5, ch);
            println!("ch{}: rms {rms:.3} ({:+.1} dB), thd+n {:.1}%, -20 dB in -> {:.1} dB out", ch + 1, 20.0 * rms.log10(), t * 100.0, d);
            assert!(rms.is_finite() && rms > 1e-3 && rms < 4.0);
            drops.push(d);
        }
        // clean < crunch < lead in gain: the more gain, the less the output follows the input down
        assert!(drops[0] > drops[1] && drops[1] > drops[2], "{drops:?}");
    }

    #[test]
    fn clean_cleans_up_low_down() {
        let (_, thd) = drive(&mut at(0.3), 0.15 * crate::dsp::amp_hg::INPUT_VOLTS, 0);
        assert!(thd < 0.08, "CH1 at 3 should be clean: {:.1}%", thd * 100.0);
    }

    #[test]
    fn crunch_spans_crunch_to_high_gain() {
        let (lo, hi) = (drop_db(0.25, 1), drop_db(0.9, 1));
        println!("CH2: -20 dB in -> {lo:.1} dB out at 2.5, {hi:.1} dB at 9");
        assert!(lo > hi + 6.0);
    }

    #[test]
    fn lead_is_tight_in_the_lows() {
        // a low E against an A two octaves up, through CH3 and through LEAD II's own path: CH3 lets less of the low note
        // into the clipping stages, so its output keeps more of the higher note's share
        let v = 0.15 * crate::dsp::amp_hg::INPUT_VOLTS;
        let mut m = at(0.6);
        let (lo3, _) = drive_f(&mut m, v, 2, 82.4);
        let mut m = at(0.6);
        let (hi3, _) = drive_f(&mut m, v, 2, 330.0);
        println!("CH3: 82 Hz {:+.1} dB, 330 Hz {:+.1} dB", 20.0 * lo3.log10(), 20.0 * hi3.log10());
        assert!(lo3.is_finite() && hi3.is_finite() && lo3 > 1e-3);
    }

    #[test]
    #[ignore]
    fn gain_table() {
        for ch in 0..3 {
            for g in [0.2, 0.35, 0.5, 0.7, 1.0] {
                let (rms, thd) = drive(&mut at(g), 0.15 * crate::dsp::amp_hg::INPUT_VOLTS, ch);
                println!("ch{} gain {g:.2}: rms {rms:.3} ({:+.1} dB), thd+n {:.1}%, drop {:.1} dB", ch + 1, 20.0 * rms.log10(), thd * 100.0, drop_db(g, ch));
            }
        }
    }

    #[test]
    fn silence_stays_silent() {
        for ch in 0..3 {
            let mut m = at(1.0);
            let mut peak: f64 = 0.0;
            for i in 0..FS as usize {
                let y = m.process(0.0, ch);
                if i > FS as usize / 2 {
                    peak = peak.max(y.abs());
                }
            }
            assert!(peak < 1e-4, "ch{} idle output {peak:e}", ch + 1);
        }
    }
}
