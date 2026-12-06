//! The ORIOLE head: a two-channel British 100 W valve head with spring reverb, after the
//! Rockerverb 100 MKIII. Its preamp is modelled at circuit level in real volts with the triode
//! stages of `amp_hg`; the spring tank is a dispersive delay network.
//!
//! Signal path, as in the original circuit family:
//! - One 12AX7 input stage feeds both channels: 100k plate, 1.5k cathode fully bypassed (22 uF),
//!   so the lows come through at full gain. That is a big part of the head's weight.
//! - CLEAN: a Fender-style passive TREBLE / BASS stack straight off that plate (its mid fixed, as
//!   if by a resistor), then the VOLUME pot, then a recovery stage. VOLUME sets both level and how
//!   hard the recovery stage is hit, so the clean channel sparkles low down and grows a little hair
//!   near the top, as the real one does with hot pickups.
//! - DIRTY: a 22 nF coupling cap and a 220k resistor (a 330 pF treble peaker across it) into the
//!   1M GAIN pot; then three more 12AX7 stages in cascade: a fat one (1.8k cathode with 2.2 uF, the
//!   lows kept), a warm-biased clipper (an unbypassed 6.8k cathode) and a last gain stage with a
//!   plate cap rounding off the fizz; DC-coupled into a cathode follower that drives the tone
//!   stack. The cascade clips softly in several places rather than hard in one, which gives the
//!   thick, fuzz-edged, low-mid heavy saturation the amp is known for, smooth on top.
//! - The DIRTY tone stack (`ORIOLE_DIRTY`): a TMB network whose small mid cap puts a shallow notch
//!   up around 1.2 kHz, so the low mids stay full where a Marshall-style stack dips.
//! - Each channel's VOLUME is its own master. Then the spring reverb (one REVERB knob for both
//!   channels), the ATTENUATOR (a second master for both channels, pre phase inverter) and four
//!   EL34s with light feedback and a fixed presence (in `amp.rs`).
//! - FULL / HALF power: HALF drops the power valves' plate supply by about 100 V, so less
//!   headroom, more sag and earlier, softer power-amp breakup (`power_amp::EL34_HALF`).

use super::amp_hg::{Circuit, Stage};
use super::filters::{Biquad, OnePole, ToneStack};

/// Plate swing of a channel's last stage (volts) -> the level the power amp expects.
const OUT_SCALE: f64 = 1.0 / 150.0;

/// GAIN pot, the resistor in series with it, and the treble peaker across that resistor.
const GAIN_POT: f64 = 1e6;
const GAIN_RS: f64 = 470e3;
const C_PEAKER: f64 = 330e-12;
/// The clean VOLUME pot, and the tone stack's output impedance in front of it.
const VOL_POT: f64 = 1e6;
const STACK_OUT: f64 = 40e3;

/// Cathode follower limits, as in the K-800 (volts of plate swing before it cuts off / saturates).
const CF_DOWN: f64 = 80.0;
const CF_UP: f64 = 115.0;

/// The clean channel's fixed mid (a resistor where the mid pot would be) as a share of the pot.
const CLEAN_MID: f64 = 0.68;
/// Clean channel tone stack: Fender-style values (250k treble, 250k bass, 10k "mid", 100k slope,
/// 250 pF / 100 nF / 47 nF).
pub const ORIOLE_CLEAN: [f64; 7] = [250e3, 250e3, 10e3, 100e3, 250e-12, 100e-9, 47e-9];
/// Dirty channel tone stack: 250k treble, 1M bass, 25k mid, 33k slope, 470 pF, 22 nF and a 10 nF
/// mid cap. The small mid cap lifts the stack's notch to about 1.2 kHz and makes it shallow, so the
/// low mids (150-400 Hz) come through 1.5-3 dB fuller than through the Marshall-style stack.
pub const ORIOLE_DIRTY: [f64; 7] = [250e3, 1e6, 25e3, 33e3, 470e-12, 22e-9, 10e-9];

/// Smooth limit of `x` to `lim`, sharpness `p` (higher = harder knee).
#[inline]
fn knee(x: f64, lim: f64, p: f64) -> f64 {
    let r = (x / lim).abs();
    x / (1.0 + r.powf(p)).powf(1.0 / p)
}

/// The knobs the preamp needs, all 0..1.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Knobs {
    pub clean_volume: f64,
    pub clean_treble: f64,
    pub clean_bass: f64,
    pub gain: f64,
    pub bass: f64,
    pub middle: f64,
    pub treble: f64,
}

pub struct Oriole {
    fs: f64,
    input: Stage,
    clean_stack: ToneStack,
    clean: Stage,
    dirty: [Stage; 3],
    dirty_stack: ToneStack,
    /// The peaker cap around the GAIN pot, as a correction on the resistive divider.
    peaker: Biquad,
    dc_clean: OnePole,
    dc_dirty: OnePole,
    /// Smoothed GAIN and clean VOLUME, -1 until first set.
    gain: f64,
    volume: f64,
}

impl Oriole {
    /// `fs` is the rate `process` is called at (the oversampled rate).
    pub fn new(fs: f64) -> Self {
        let st = |c: Circuit| Stage::new(fs, c);
        let input = st(Circuit { vb: 290.0, rp: 100e3, rk: 1.5e3, ck: 22e-6, ro: 10e3, cc: 0.0, rs: 0.0, rg: 1e6, rgs: 34e3, cm: 110e-12, plate_lp: 0.0 });
        // clean recovery stage behind the VOLUME pot (`set` replaces rs and rg)
        let clean = st(Circuit { vb: 290.0, rp: 100e3, rk: 1.5e3, ck: 22e-6, ro: STACK_OUT, cc: 22e-9, rs: 0.0, rg: VOL_POT, rgs: 0.0, cm: 110e-12, plate_lp: 0.0 });
        let dirty = [
            // behind the 220k and the GAIN pot (`set` replaces rs and rg)
            st(Circuit { vb: 290.0, rp: 100e3, rk: 1.8e3, ck: 2.2e-6, ro: 38e3, cc: 22e-9, rs: GAIN_RS, rg: GAIN_POT, rgs: 0.0, cm: 160e-12, plate_lp: 0.0 }),
            // the warm clipper, behind a 470k / 220k divider
            st(Circuit { vb: 300.0, rp: 100e3, rk: 6.8e3, ck: 0.0, ro: 38e3, cc: 22e-9, rs: 470e3, rg: 220e3, rgs: 0.0, cm: 60e-12, plate_lp: 0.0 }),
            // last gain stage, behind 470k / 220k, its 1.5k cathode unbypassed, a plate cap taking the
            // fizz off above ~6.5 kHz
            st(Circuit { vb: 310.0, rp: 100e3, rk: 1.5e3, ck: 0.0, ro: 70e3, cc: 22e-9, rs: 470e3, rg: 220e3, rgs: 0.0, cm: 120e-12, plate_lp: 6500.0 }),
        ];
        let mut dc_clean = OnePole::default();
        dc_clean.set_low_pass(fs, 10.0);
        let mut dc_dirty = OnePole::default();
        dc_dirty.set_low_pass(fs, 10.0);
        Oriole {
            fs,
            input,
            clean_stack: ToneStack::with_parts(fs, ORIOLE_CLEAN),
            clean,
            dirty,
            dirty_stack: ToneStack::with_parts(fs, ORIOLE_DIRTY),
            peaker: Biquad::default(),
            dc_clean,
            dc_dirty,
            gain: -1.0,
            volume: -1.0,
        }
    }

    /// Back to the no-signal operating point (called when the head is selected).
    pub fn reset(&mut self) {
        self.input.reset();
        self.clean.reset();
        for s in self.dirty.iter_mut() {
            s.reset();
        }
        self.peaker.reset();
        self.dc_clean.reset();
        self.dc_dirty.reset();
        self.gain = -1.0;
        self.volume = -1.0;
    }

    fn set_gain_pot(&mut self, w: f64) {
        let r1 = (1.0 - w) * GAIN_POT;
        let r2 = w * GAIN_POT;
        self.dirty[0].set_input(GAIN_RS + r1, r2);
        // Z1 = (RS || C_PEAKER) + r1, H = r2 / (Z1 + r2), divided by H at DC
        let a = GAIN_RS * C_PEAKER;
        let total = GAIN_RS + r1 + r2;
        self.peaker.analog(self.fs, [total, total * a, 0.0], [total, (r1 + r2) * a, 0.0]);
    }

    fn set_volume_pot(&mut self, w: f64) {
        self.clean.set_input((1.0 - w) * VOL_POT, w * VOL_POT);
    }

    /// Once per block of `n` base-rate samples.
    pub fn set(&mut self, k: &Knobs, n: usize, base_rate: f64) {
        let glide = 1.0 - (-(n as f64) / (base_rate * 0.02)).exp();
        let step = |cur: &mut f64, to: f64| {
            let prev = *cur;
            *cur = if prev < 0.0 { to } else { prev + glide * (to - prev) };
            (*cur - prev).abs() > 1e-7
        };
        // audio-taper pots: the wiper's share of the track. GAIN is a steep log pot (about 10% of
        // its track at half rotation), so the first third of its turn covers the edge of breakup
        let (mut g, mut v) = (self.gain, self.volume);
        if step(&mut g, k.gain) {
            self.set_gain_pot(g.clamp(0.0, 1.0).powf(3.0).max(0.0005));
        }
        if step(&mut v, k.clean_volume) {
            self.set_volume_pot(v.clamp(0.0, 1.0).powf(2.2).max(0.0005));
        }
        self.gain = g;
        self.volume = v;
        self.clean_stack.set(k.clean_treble, CLEAN_MID, k.clean_bass);
        self.dirty_stack.set(k.treble, k.middle, k.bass);
    }

    /// One oversampled sample, in volts at the input jack. Returns the selected channel's
    /// output at the level the power amp expects, before its VOLUME (dirty) or after it (clean).
    #[inline]
    pub fn process(&mut self, v: f64, dirty: bool) -> f64 {
        let v = self.input.process(v);
        if dirty {
            let v = self.dirty[0].process(self.peaker.process(v));
            let v = self.dirty[1].process(v);
            let v = self.dirty[2].process(v);
            let v = if v < 0.0 { knee(v, CF_DOWN, 5.0) } else { knee(v, CF_UP, 2.5) };
            self.dirty_stack.process(self.dc_dirty.high_pass(v)) * OUT_SCALE
        } else {
            let v = self.clean.process(self.clean_stack.process(v));
            self.dc_clean.high_pass(v) * OUT_SCALE
        }
    }
}

// ------------------------------------------------------------------ spring reverb

/// One spring: a delay with dispersive all-passes and loss inside its loop, so every return is
/// smeared into a chirp (high frequencies travel more slowly along a helical spring), and the
/// chirps pile up into the tank's familiar drip.
struct Spring {
    line: Vec<f64>,
    pos: usize,
    len: usize,
    ap: Vec<f64>,
    a: f64,
    g: f64,
    lp: OnePole,
    hp: OnePole,
}

/// All-passes per spring and their coefficient (>0: more delay at high frequencies).
const DISPERSION: usize = 80;
const AP_A: f64 = 0.62;

impl Spring {
    fn new(fs: f64, transit_s: f64, t60: f64) -> Self {
        // the all-passes add their own delay (about DISPERSION * (1-a)/(1+a) samples in the lows)
        let ap_delay = DISPERSION as f64 * (1.0 - AP_A) / (1.0 + AP_A);
        let len = ((transit_s * fs) - ap_delay).max(16.0) as usize;
        let loop_s = (len as f64 + ap_delay) / fs;
        let mut lp = OnePole::default();
        lp.set_low_pass(fs, 4200.0);
        let mut hp = OnePole::default();
        hp.set_low_pass(fs, 120.0);
        Spring {
            line: vec![0.0; len + 1],
            pos: 0,
            len,
            ap: vec![0.0; DISPERSION],
            a: AP_A,
            g: 10f64.powf(-3.0 * loop_s / t60),
            lp,
            hp,
        }
    }

    fn reset(&mut self) {
        self.line.iter_mut().for_each(|v| *v = 0.0);
        self.ap.iter_mut().for_each(|v| *v = 0.0);
        self.lp.reset();
        self.hp.reset();
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let out = self.line[self.pos];
        let fb = self.hp.high_pass(self.lp.low_pass(out)) * self.g;
        let mut v = x + fb;
        let a = self.a;
        for z in self.ap.iter_mut() {
            let y = a * v + *z;
            *z = v - a * y;
            v = y;
        }
        self.line[self.pos] = v;
        self.pos = if self.pos == self.len { 0 } else { self.pos + 1 };
        out
    }
}

/// A long-decay three-spring tank with its 12AT7 driver and recovery, at the base sample rate.
pub struct SpringTank {
    springs: [Spring; 3],
    drive_hp: OnePole,
    drive_lp: OnePole,
    out_hp: OnePole,
}

impl SpringTank {
    pub fn new(fs: f64) -> Self {
        // the loop's low-pass takes the treble down faster than this; the mids ring for about 2.8 s
        let t60 = 4.0;
        let mut drive_hp = OnePole::default();
        drive_hp.set_low_pass(fs, 280.0);
        let mut drive_lp = OnePole::default();
        drive_lp.set_low_pass(fs, 5500.0);
        let mut out_hp = OnePole::default();
        out_hp.set_low_pass(fs, 150.0);
        SpringTank {
            springs: [Spring::new(fs, 0.0331, t60), Spring::new(fs, 0.0373, t60), Spring::new(fs, 0.0412, t60)],
            drive_hp,
            drive_lp,
            out_hp,
        }
    }

    pub fn reset(&mut self) {
        for s in self.springs.iter_mut() {
            s.reset();
        }
        self.drive_hp.reset();
        self.drive_lp.reset();
        self.out_hp.reset();
    }

    /// One base-rate sample of the preamp's output; returns the tank's return.
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        // the driver valve and transformer: no lows, and it is easy to overdrive
        let d = self.drive_lp.low_pass(self.drive_hp.high_pass(x)) * 3.0;
        let d = d.tanh();
        let w: f64 = self.springs.iter_mut().map(|s| s.process(d)).sum();
        self.out_hp.high_pass(w) * (1.0 / 3.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const FS: f64 = 384000.0;

    fn knobs() -> Knobs {
        Knobs { clean_volume: 0.5, clean_treble: 0.6, clean_bass: 0.5, gain: 0.55, bass: 0.5, middle: 0.6, treble: 0.55 }
    }

    /// Steady-state peak output and 2nd/3rd harmonic levels (dB re fundamental) for a sine.
    fn run(o: &mut Oriole, dirty: bool, amp: f64, hz: f64) -> (f64, f64, f64) {
        let n = FS as usize / 2;
        let (mut pk, mut h) = (0.0f64, [[0.0f64; 2]; 3]);
        for i in 0..n {
            let t = i as f64 / FS;
            let y = o.process(amp * (2.0 * PI * hz * t).sin(), dirty);
            assert!(y.is_finite());
            if i > n / 2 {
                pk = pk.max(y.abs());
                for (k, hk) in h.iter_mut().enumerate() {
                    let w = 2.0 * PI * hz * (k + 1) as f64 * t;
                    hk[0] += y * w.cos();
                    hk[1] += y * w.sin();
                }
            }
        }
        let m = |k: usize| (h[k][0] * h[k][0] + h[k][1] * h[k][1]).sqrt();
        (pk, 20.0 * (m(1) / m(0)).log10(), 20.0 * (m(2) / m(0)).log10())
    }

    #[test]
    fn operating_points_are_sane() {
        let o = Oriole::new(FS);
        for (i, s) in std::iter::once(&o.input).chain(std::iter::once(&o.clean)).chain(o.dirty.iter()).enumerate() {
            let vp = s.c.vb - s.c.rp * s.ip_q;
            println!("stage {i}: Ip {:.3} mA, Vp {:.1} V", s.ip_q * 1e3, vp);
            assert!(s.ip_q > 0.0 && vp > 0.3 * s.c.vb && vp < 0.99 * s.c.vb);
        }
    }

    #[test]
    fn clean_is_clean_and_dirty_is_dirty() {
        let mut o = Oriole::new(FS);
        o.set(&knobs(), 256, 48000.0);
        // a moderately picked single coil, about 0.3 V at the jack
        let (_, c2, c3) = run(&mut o, false, 0.3, 220.0);
        let mut o = Oriole::new(FS);
        o.set(&knobs(), 256, 48000.0);
        let (_, d2, d3) = run(&mut o, true, 0.3, 220.0);
        println!("clean: H2 {c2:.1} dB, H3 {c3:.1} dB; dirty: H2 {d2:.1} dB, H3 {d3:.1} dB");
        assert!(c2.max(c3) < -25.0, "clean channel at noon stays clean");
        assert!(d2.max(d3) > -15.0, "dirty channel at noon is overdriven");
    }

    #[test]
    fn clean_volume_drives_the_recovery_stage() {
        let thd = |v: f64| {
            let mut o = Oriole::new(FS);
            o.set(&Knobs { clean_volume: v, ..knobs() }, 256, 48000.0);
            let (_, h2, h3) = run(&mut o, false, 0.8, 220.0);
            h2.max(h3)
        };
        let (lo, hi) = (thd(0.4), thd(1.0));
        println!("hot pickup, clean VOLUME 4: {lo:.1} dB, 10: {hi:.1} dB");
        assert!(hi > lo + 10.0);
    }

    #[test]
    fn more_gain_more_saturation() {
        let pk = |g: f64| {
            let mut o = Oriole::new(FS);
            o.set(&Knobs { gain: g, ..knobs() }, 256, 48000.0);
            run(&mut o, true, 0.1, 330.0)
        };
        let (a, m, b) = (pk(0.2), pk(0.5), pk(1.0));
        println!("GAIN 2: peak {:.2}, H3 {:.1}; 5: peak {:.2}, H3 {:.1}; 10: peak {:.2}, H3 {:.1}", a.0, a.2, m.0, m.2, b.0, b.2);
        // edge of breakup low down, well saturated at the top
        assert!(a.2 < -20.0 && b.2 > -14.0 && b.0 < 3.0);
    }

    #[test]
    fn dirty_stack_keeps_the_low_mids() {
        let resp = |parts: [f64; 7], hz: f64| {
            let mut t = ToneStack::with_parts(FS, parts);
            t.set(0.5, 0.5, 0.5);
            let (mut pk, n) = (0.0f64, FS as usize / 4);
            for i in 0..n {
                let y = t.process((2.0 * PI * hz * i as f64 / FS).sin());
                if i > n / 2 {
                    pk = pk.max(y.abs());
                }
            }
            20.0 * pk.log10()
        };
        for (name, p) in [("ORIOLE", ORIOLE_DIRTY), ("JCM800", ToneStack::JCM800), ("CLEAN", ORIOLE_CLEAN)] {
            let g: Vec<String> = [100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0].iter().map(|f| format!("{:+.1}", resp(p, *f))).collect();
            println!("{name}: 100/250/500/1k/2.5k/5k = {}", g.join(" / "));
        }
        // fuller low mids than the Marshall-style stack at the same settings
        assert!(resp(ORIOLE_DIRTY, 250.0) > resp(ToneStack::JCM800, 250.0) + 1.5);
        assert!(resp(ORIOLE_DIRTY, 500.0) > resp(ToneStack::JCM800, 500.0) + 1.5);
    }

    #[test]
    fn spring_tank_rings_and_decays() {
        let fs = 48000.0;
        let mut t = SpringTank::new(fs);
        let mut e = [0.0f64; 8];
        for i in 0..(fs as usize * 4) {
            let x = if i < 48 { 0.5 } else { 0.0 };
            let y = t.process(x);
            assert!(y.is_finite());
            e[i * 8 / (fs as usize * 4)] += y * y;
        }
        let db: Vec<String> = e.iter().map(|v| format!("{:.0}", 10.0 * (v + 1e-30).log10())).collect();
        println!("tank energy per half second: {}", db.join(" "));
        assert!(e[0] > e[2] && e[2] > e[5] && e[1] > 1e-6);
    }

    #[test]
    fn silence_stays_silent_after_drive() {
        let mut o = Oriole::new(FS);
        o.set(&Knobs { gain: 1.0, ..knobs() }, 256, 48000.0);
        for n in 0..FS as usize / 4 {
            o.process(2.0 * (2.0 * PI * 110.0 * n as f64 / FS).sin(), true);
        }
        let mut tail: f64 = 0.0;
        for n in 0..FS as usize {
            let y = o.process(0.0, true);
            if n > FS as usize / 2 {
                tail = tail.max(y.abs());
            }
        }
        println!("tail: {tail:e}");
        assert!(tail < 1e-3);
    }
}


