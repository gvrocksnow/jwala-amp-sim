//! Preamp + tone stack + power amp, all at 4x oversampling. Oversampled-slot pedals
//! (drives/fuzz) run inside the same oversampled region so they don't alias either.
//! Channel 3 (ACOUSTIC) swaps the tube stages for the acoustic-guitar simulator. Channel 4 (LEAD II)
//! is retired: it is read as MYNA OVERDRIVE, the same circuit (`spec::retire_lead_ii`). Channels 5 and 6 are the
//! KESTREL K-800 head's HIGH and LOW inputs: its own circuit-level preamp (`amp_k800`), the
//! JCM800 tone stack and its own power amp, also at 8x. Channels 7 and 8 are the ORIOLE head's
//! CLEAN and DIRTY channels: its own two-channel preamp (`amp_oriole`), a spring tank at the base
//! rate, and four EL34s at full or half power, at 8x. Channels 9 and 10 are the MYNA head's NORMAL and OVERDRIVE:
//! LEAD II's preamp with a NORMAL channel built round it (`amp_myna`), LEAD II's tone stack and power amp, at 8x.
//! Channels 11, 12 and 13 are the NIGHTJAR head's CLEAN, CRUNCH and LEAD: three complete channels round LEAD II's input
//! stage (`amp_nightjar`), each with its own tone stack, VOLUME and PRESENCE, into LEAD II's power amp, at 8x.
//! Channels 14, 15 and 16 are the SILVERBIRD head's three: their own preamp and tone stacks (`amp_silverbird`) and a power
//! amp whose valves, rectifier, supply and feedback are switched with the channel, at 8x.

use super::acoustic::AcousticSim;
use super::amp_hg;
use super::amp_k800::K800;
use super::amp_myna::{self, Myna};
use super::amp_nightjar::{self, Nightjar};
use super::amp_oriole::{self, Oriole, SpringTank};
use super::amp_silverbird::{self, Silverbird};
use super::filters::{Biquad, OnePole, ToneStack};
use super::oversampler::{Doubler, Oversampler, FACTOR};
use super::pedals::Stomp;
use super::power_amp::{self, PowerAmp};
use super::state::AmpState;

fn db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// One triode gain stage: coupling-cap high-pass, Miller-cap band-limiting, asymmetric
/// grid-conduction clipping with dynamic bias shift (the "blocking" that makes hard
/// picking bloom), plate low-pass, phase inversion.
#[derive(Default, Clone, Copy)]
struct TriodeStage {
    drive: f64,
    bias_shift: f64,
    couple: OnePole,
    miller: OnePole,
    plate: OnePole,
    dc: OnePole,
    env: f64,
    atk: f64,
    rel: f64,
}

const BIAS0: f64 = 0.18; // static operating point offset -> even harmonics

impl TriodeStage {
    fn configure(&mut self, fs: f64, hp_hz: f64, lp_hz: f64) {
        self.couple.set_low_pass(fs, hp_hz);
        self.miller.set_low_pass(fs, lp_hz);
        self.plate.set_low_pass(fs, 18000.0);
        self.dc.set_low_pass(fs, 8.0);
        self.atk = 1.0 - (-1.0 / (fs * 0.004)).exp();
        self.rel = 1.0 - (-1.0 / (fs * 0.12)).exp();
    }

    /// Soft, compressive grid-conduction side; harder cutoff side with more headroom.
    #[inline]
    fn shape(v: f64) -> f64 {
        if v >= 0.0 { v / (1.0 + v) } else { -1.6 * (-v / 1.6).tanh() }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let hp = self.couple.high_pass(x);
        let v = self.miller.low_pass(hp) * self.drive;
        let pos = v.max(0.0);
        self.env += (if pos > self.env { self.atk } else { self.rel }) * (pos - self.env);
        let mut y = Self::shape(v + BIAS0 - self.env * self.bias_shift) - Self::shape(BIAS0);
        y = self.plate.low_pass(y);
        y = self.dc.high_pass(y);
        -y
    }
}

pub struct AmpEngine {
    fs_os: f64,
    os: Oversampler,
    stages: [TriodeStage; 4],
    stage_count: usize,
    /// Lead only: how much of the first stage's output is blended past the later stages.
    blend: f64,
    /// Lead only: the bass cut before the stages, put back after them.
    lows: Biquad,
    tone: ToneStack,
    bright_cap: Biquad,
    presence: Biquad,
    resonance: Biquad,
    power_hp: Biquad,
    sag_env: f64,
    sag_atk: f64,
    sag_rel: f64,
    s_gain: f64,
    s_master: f64,
    smooth: f64,
    last_pres: f64,
    last_res: f64,
    last_ch: i32,
    last_bright: bool,
    acoustic: AcousticSim,
    /// The 2x stage that takes the 8x heads from the 4x region up to 8x and back.
    x2: Doubler,
    /// The KESTREL K-800: preamp, tone stack, power amp input high-pass and power amp, at 8x.
    k800: K800,
    k_tone: ToneStack,
    k_hp: Biquad,
    k_pa: PowerAmp,
    /// The K-800's (or the ORIOLE's) output, ramped down while STANDBY is on.
    k_operate: f64,
    /// The ORIOLE: preamp, power amp input high-pass and its power amp at full and half power, at
    /// 8x; the spring tank at the base rate.
    oriole: Oriole,
    o_hp: Biquad,
    o_pa: PowerAmp,
    o_pa_half: PowerAmp,
    o_half: bool,
    tank: SpringTank,
    /// The tank's input summed over one base-rate sample's 8x samples, and its last two returns
    /// (interpolated across the 8x samples), with the position inside the current one.
    tank_acc: f64,
    tank_prev: f64,
    tank_cur: f64,
    tank_sub: usize,
    /// The MYNA: preamp (LEAD II's, with its NORMAL channel), tone stack, power amp input high-pass and power amp, at 8x.
    myna: Myna,
    m_tone: ToneStack,
    m_hp: Biquad,
    m_pa: PowerAmp,
    /// Smoothed: the selected channel's VOLUME times the ATTENUATOR (the MYNA's MASTER), and the REVERB level.
    s_vol: f64,
    s_att: f64,
    s_rev: f64,
    /// The NIGHTJAR: preamp, a tone stack per channel, power amp input high-pass and power amp, at 8x.
    nightjar: Nightjar,
    n_tone: [ToneStack; 3],
    n_hp: Biquad,
    n_pa: PowerAmp,
    /// The SILVERBIRD: preamp (with its tone stacks), power amp input high-pass, and its power amp with 6L6s and with EL34s.
    silverbird: Silverbird,
    s_hp: Biquad,
    s_pa: [PowerAmp; 2],
    s_el34: usize,
    s_power: Option<(usize, amp_silverbird::Power)>,
}

/// Level out of the MYNA's (LEAD II's) tone stack into its power amp.
const HG_TONE_MAKEUP: f64 = 3.2;
/// The K-800's HIGH input (LOW is the next channel).
const K800_HIGH: u8 = 5;
/// Level out of the K-800's tone stack into its power amp.
const K800_TONE_MAKEUP: f64 = 4.0;
/// The ORIOLE's channels (CLEAN, then DIRTY).
const ORIOLE_CLEAN: u8 = 7;
/// The MYNA's channels (NORMAL, then OVERDRIVE).
const MYNA_NORMAL: u8 = 9;
/// The NIGHTJAR's channels (CLEAN, CRUNCH, LEAD).
const NIGHTJAR_CLEAN: u8 = 11;
/// The NIGHTJAR has no RESONANCE (DEPTH) control: the fixed amount its power amp's feedback network leaves.
const NIGHTJAR_DEPTH: f64 = 0.4;
/// Level out of the NIGHTJAR's tone stacks into its power amp.
const NIGHTJAR_TONE_MAKEUP: f64 = 3.2;
/// The SILVERBIRD's channels (1, 2, 3).
const SILVERBIRD_CH1: u8 = 14;
/// The SILVERBIRD's SOLO at 10: how far above OUTPUT it can go.
const SILVERBIRD_SOLO_DB: f64 = 12.0;
/// Level out of the ORIOLE's dirty tone stack, and its clean channel, into the power amp.
const ORIOLE_DIRTY_MAKEUP: f64 = 4.0;
const ORIOLE_CLEAN_MAKEUP: f64 = 7.0;
/// The fixed presence its power amp's feedback network leaves (it has no PRESENCE knob).
const ORIOLE_PRESENCE: f64 = 0.35;
/// Spring return level at REVERB 10, against the dry signal.
const ORIOLE_REVERB: f64 = 1.6;
/// The K-800 has no DEPTH control: its EL34 power amp's light feedback already lets the 4x12's
/// low resonance through.
const K800_DEPTH: f64 = 0.0;

/// The power amp input's coupling high-pass, at the 8x rate.
fn hg_hp_k(fs: f64) -> Biquad {
    let mut b = Biquad::default();
    b.high_pass(fs, 35.0, 0.7);
    b
}

impl AmpEngine {
    pub fn new(sample_rate: f64, max_block: usize) -> Self {
        let fs_os = sample_rate * FACTOR as f64;
        let mut power_hp = Biquad::default();
        power_hp.high_pass(fs_os, 35.0, 0.7);
        AmpEngine {
            fs_os,
            os: Oversampler::new(),
            stages: [TriodeStage::default(); 4],
            stage_count: 0,
            blend: 0.0,
            lows: Biquad::default(),
            tone: ToneStack::new(fs_os),
            bright_cap: Biquad::default(),
            presence: Biquad::default(),
            resonance: Biquad::default(),
            power_hp,
            sag_env: 0.0,
            sag_atk: 1.0 - (-1.0 / (fs_os * 0.012)).exp(),
            sag_rel: 1.0 - (-1.0 / (fs_os * 0.18)).exp(),
            s_gain: 0.0,
            s_master: 0.0,
            smooth: 1.0 - (-1.0 / (sample_rate * 0.02)).exp(),
            last_pres: -1.0,
            last_res: -1.0,
            last_ch: -1,
            last_bright: false,
            acoustic: AcousticSim::new(sample_rate, max_block),
            x2: Doubler::new(),
            k800: K800::new(fs_os * 2.0),
            k_tone: ToneStack::with_parts(fs_os * 2.0, ToneStack::JCM800),
            k_hp: hg_hp_k(fs_os * 2.0),
            k_pa: PowerAmp::with_voicing(fs_os * 2.0, power_amp::EL34),
            k_operate: 1.0,
            oriole: Oriole::new(fs_os * 2.0),
            o_hp: hg_hp_k(fs_os * 2.0),
            o_pa: PowerAmp::with_voicing(fs_os * 2.0, power_amp::EL34),
            o_pa_half: PowerAmp::with_voicing(fs_os * 2.0, power_amp::EL34_HALF),
            o_half: false,
            tank: SpringTank::new(sample_rate),
            tank_acc: 0.0,
            tank_prev: 0.0,
            tank_cur: 0.0,
            tank_sub: 0,
            myna: Myna::new(fs_os * 2.0),
            m_tone: ToneStack::with_parts(fs_os * 2.0, ToneStack::SLO),
            m_hp: hg_hp_k(fs_os * 2.0),
            m_pa: PowerAmp::new(fs_os * 2.0),
            s_vol: 0.0,
            s_att: 0.0,
            s_rev: 0.0,
            nightjar: Nightjar::new(fs_os * 2.0),
            n_tone: [
                ToneStack::with_parts(fs_os * 2.0, ToneStack::JCM800),
                ToneStack::with_parts(fs_os * 2.0, ToneStack::SLO),
                ToneStack::with_parts(fs_os * 2.0, ToneStack::SLO),
            ],
            n_hp: hg_hp_k(fs_os * 2.0),
            n_pa: PowerAmp::new(fs_os * 2.0),
            silverbird: Silverbird::new(fs_os * 2.0),
            s_hp: {
                let mut b = Biquad::default();
                b.high_pass(fs_os * 2.0, 24.0, 0.7);
                b
            },
            s_pa: [PowerAmp::with_voicing(fs_os * 2.0, amp_silverbird::RECTO_6L6), PowerAmp::with_voicing(fs_os * 2.0, amp_silverbird::RECTO_EL34)],
            s_el34: 0,
            s_power: None,
        }
    }

    pub fn os_rate(&self) -> f64 {
        self.fs_os
    }

    fn configure_channel(&mut self, ch: u8, bright: bool) {
        // (hp Hz, lp Hz, inter-stage gain, bias shift) per stage
        // Lead: the bass is cut before the first two stages so low notes don't intermodulate with
        // everything above them (tight, even note to note; a shelf after the stages puts it back),
        // and the Miller corners are low so the stages clip a darker signal: less fizz and hiss,
        // the treble comes from the harmonics instead.
        let cfg: &[(f64, f64, f64, f64)] = match ch {
            0 => &[(25.0, 16000.0, 1.0, 0.25), (40.0, 12000.0, 1.8, 0.3)],
            1 => &[(35.0, 14000.0, 1.0, 0.4), (110.0, 10000.0, 5.0, 0.5), (60.0, 8500.0, 2.5, 0.6)],
            _ => &[(440.0, 6000.0, 1.0, 0.52), (215.0, 4500.0, 9.0, 0.63), (60.0, 3750.0, 10.0, 0.63), (55.0, 3400.0, 2.5, 0.63)],
        };
        // a little of the first stage, unclipped, keeps the lead defined and alive under the sustain
        self.blend = if ch == 2 { db(4.3) } else { 0.0 };
        self.lows.low_shelf(self.fs_os, 300.0, if ch == 2 { 8.0 } else { 0.0 });
        self.stage_count = cfg.len();
        for (i, c) in cfg.iter().enumerate() {
            self.stages[i].configure(self.fs_os, c.0, c.1);
            self.stages[i].drive = c.2;
            self.stages[i].bias_shift = c.3;
        }
        let shelf = (if ch == 0 { 5.0 } else { 3.0 }) + if bright { 5.0 } else { 0.0 };
        self.bright_cap.high_shelf(self.fs_os, 2200.0, shelf);
    }

    /// The acoustic channel's stereo side signal for the last block (see `AcousticSim::side`).
    pub fn acoustic_side(&self, n: usize) -> &[f32] {
        self.acoustic.side(n)
    }

    /// Processes a mono block in place. `pedals` run inside the oversampled region,
    /// `pedal_on[i]` is each pedal's bypass state (their `update` has been called this block).
    pub fn process(&mut self, buf: &mut [f32], p: &AmpState, pedals: &mut [(usize, Stomp)], pedal_on: &[bool]) {
        if p.channel == 3 {
            // acoustic: drive pedals still run oversampled, then the body simulator at the base rate
            let mut ob = [0.0f64; FACTOR];
            for s in buf.iter_mut() {
                self.os.up(*s as f64, &mut ob);
                for o in ob.iter_mut() {
                    for ((_, e), on) in pedals.iter_mut().zip(pedal_on) {
                        *o = e.run(*o, *on);
                    }
                }
                *s = self.os.down(&ob) as f32;
            }
            self.acoustic.process(buf, p);
            return;
        }
        // (LEAD II, channel 4, is retired into the MYNA: `AmpState::retire_lead_ii` has already moved it there)
        let my = (MYNA_NORMAL..=MYNA_NORMAL + 1).contains(&p.channel);
        let sb = p.channel >= SILVERBIRD_CH1;
        let nj = (NIGHTJAR_CLEAN..=NIGHTJAR_CLEAN + 2).contains(&p.channel);
        let orl = (ORIOLE_CLEAN..=ORIOLE_CLEAN + 1).contains(&p.channel);
        let k = (K800_HIGH..=K800_HIGH + 1).contains(&p.channel);
        let ch = if sb {
            p.channel.min(SILVERBIRD_CH1 + 2)
        } else if nj || my || orl || k {
            p.channel
        } else {
            p.channel.min(2)
        };
        // whether the last channel was another of this head's (switching between them, the amp keeps running)
        let same_head = |first: u8| (first as i32..=first as i32 + 1).contains(&self.last_ch);
        if ch as i32 != self.last_ch || p.bright != self.last_bright {
            if sb {
                // as are the SILVERBIRD's three
                if self.last_ch < SILVERBIRD_CH1 as i32 {
                    self.silverbird.reset();
                    self.s_pa.iter_mut().for_each(|a| a.reset());
                    self.s_hp.reset();
                    self.x2 = Doubler::new();
                }
            } else if nj {
                // the three channels are the head's own relays
                if !(NIGHTJAR_CLEAN as i32..=NIGHTJAR_CLEAN as i32 + 2).contains(&self.last_ch) {
                    self.nightjar.reset();
                    self.n_pa.reset();
                    self.n_hp.reset();
                    self.x2 = Doubler::new();
                }
            } else if my {
                // NORMAL <-> OVERDRIVE is the head's own relay
                if !same_head(MYNA_NORMAL) {
                    self.myna.reset();
                    self.m_pa.reset();
                    self.m_hp.reset();
                    self.x2 = Doubler::new();
                }
            } else if orl {
                // CLEAN <-> DIRTY is the head's own relay: the amp keeps running
                if !same_head(ORIOLE_CLEAN) {
                    self.oriole.reset();
                    self.o_pa.reset();
                    self.o_pa_half.reset();
                    self.o_hp.reset();
                    self.tank.reset();
                    (self.tank_acc, self.tank_prev, self.tank_cur, self.tank_sub) = (0.0, 0.0, 0.0, 0);
                    self.x2 = Doubler::new();
                }
            } else if k {
                // HIGH <-> LOW is only a different jack: the amp keeps running
                if !same_head(K800_HIGH) {
                    self.k800.reset();
                    self.k_pa.reset();
                    self.k_hp.reset();
                    self.x2 = Doubler::new();
                }
            } else {
                self.configure_channel(ch, p.bright);
            }
            self.last_ch = ch as i32;
            self.last_bright = p.bright;
        }
        if k {
            self.k800.set(p.gain as f64, ch == K800_HIGH + 1, p.bright, buf.len(), self.fs_os / FACTOR as f64);
            self.k_pa.set(p.presence as f64, K800_DEPTH);
            self.k_tone.set(p.treble as f64, p.middle as f64, p.bass as f64);
        }
        let dirty = ch == ORIOLE_CLEAN + 1;
        let (mut t_vol, mut t_att, mut t_rev) = (0.0, 0.0, 0.0);
        if orl {
            use crate::spec::oriole as o;
            let q = |i: usize| p.oriole[i] as f64;
            self.oriole.set(
                &amp_oriole::Knobs {
                    clean_volume: q(o::CLEAN_VOLUME),
                    clean_treble: q(o::CLEAN_TREBLE),
                    clean_bass: q(o::CLEAN_BASS),
                    gain: q(o::GAIN),
                    bass: q(o::BASS),
                    middle: q(o::MIDDLE),
                    treble: q(o::TREBLE),
                },
                buf.len(),
                self.fs_os / FACTOR as f64,
            );
            if p.half_power != self.o_half {
                // the other pair of rails: start it from rest
                self.o_half = p.half_power;
                if self.o_half { self.o_pa_half.reset() } else { self.o_pa.reset() }
            }
            self.o_pa.set(ORIOLE_PRESENCE, 0.0);
            self.o_pa_half.set(ORIOLE_PRESENCE, 0.0);
            // DIRTY's VOLUME is its channel master; CLEAN's VOLUME sits inside the preamp
            t_vol = if dirty {
                let v = q(o::VOLUME);
                db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0) * ORIOLE_DIRTY_MAKEUP
            } else {
                ORIOLE_CLEAN_MAKEUP
            };
            let a = q(o::ATTENUATOR);
            t_att = a * a;
            let r = q(o::REVERB);
            t_rev = ORIOLE_REVERB * r.powf(1.6);
        }
        let overdrive = ch == MYNA_NORMAL + 1;
        if my {
            use crate::spec::myna as m;
            let q = |i: usize| p.myna[i] as f64;
            self.myna.set(
                &amp_myna::Knobs { normal_gain: q(m::NORMAL_GAIN), overdrive_gain: q(m::OVERDRIVE_GAIN), bright: p.myna_bright, crunch: p.myna_crunch, od_bright: p.myna_od_bright },
                buf.len(),
                self.fs_os / FACTOR as f64,
            );
            self.m_pa.set(q(m::PRESENCE), q(m::DEPTH));
            self.m_tone.set(q(m::TREBLE), q(m::MIDDLE), q(m::BASS));
            // each channel's VOLUME is its master, with LEAD II's MASTER taper; MASTER sets both, 0 dB at 7.5
            let v = q(if overdrive { m::OVERDRIVE_VOLUME } else { m::NORMAL_VOLUME });
            t_vol = db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0);
            let a = q(m::MASTER);
            t_att = db(30.0 * (a - 0.75)) * (a * 8.0).min(1.0);
        }
        let nch = (ch.saturating_sub(NIGHTJAR_CLEAN) as usize).min(2);
        if nj {
            use crate::spec::nightjar as n;
            let q = |k: usize| p.nightjar[n::idx(nch, k)] as f64;
            let gain = std::array::from_fn(|c| p.nightjar[n::idx(c, n::GAIN)] as f64);
            self.nightjar.set(&amp_nightjar::Knobs { gain }, buf.len(), self.fs_os / FACTOR as f64);
            // the selected channel's PRESENCE is switched into the feedback loop
            self.n_pa.set(q(n::PRESENCE), NIGHTJAR_DEPTH);
            self.n_tone[nch].set(q(n::HIGH), q(n::MID), q(n::LOW));
            // each channel's VOLUME is its master (there is no other), with LEAD II's MASTER taper
            let v = q(n::VOLUME);
            t_vol = db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0);
        }
        if sb {
            use crate::spec::silverbird as s;
            let c = (ch - SILVERBIRD_CH1) as usize;
            let q = |k: usize| p.silverbird[s::idx(c, k)] as f64;
            let mode = p.sb_mode[c].min(if c == 0 { 1 } else { 2 });
            let modern = c > 0 && mode == amp_silverbird::MODERN;
            self.silverbird.set(
                c,
                &amp_silverbird::Knobs { gain: q(s::GAIN), treble: q(s::TREBLE), mid: q(s::MID), bass: q(s::BASS), presence: q(s::PRESENCE), mode, spongy: p.sb_spongy },
                buf.len(),
                self.fs_os / FACTOR as f64,
            );
            let valves = p.sb_el34 as usize;
            if valves != self.s_el34 {
                self.s_el34 = valves;
                self.s_pa[valves].reset();
            }
            let power = amp_silverbird::Power { modern, half: p.sb_half[c], tube: p.sb_tube[c], spongy: p.sb_spongy };
            if self.s_power != Some((valves, power)) {
                self.s_power = Some((valves, power));
                let base = if valves == 1 { &amp_silverbird::RECTO_EL34 } else { &amp_silverbird::RECTO_6L6 };
                self.s_pa[valves].rewire(amp_silverbird::voicing(base, &power));
            }
            // MODERN has PRESENCE in the preamp instead
            self.s_pa[valves].set(if modern { 0.0 } else { q(s::PRESENCE) }, 0.0);
            // the channel's MASTER, then OUTPUT (0 dB at noon); SOLO adds to OUTPUT, so it can't go below it
            let v = q(s::MASTER);
            let o = p.silverbird[s::OUTPUT] as f64;
            let solo = if p.sb_solo { SILVERBIRD_SOLO_DB * p.silverbird[s::SOLO] as f64 } else { 0.0 };
            t_vol = db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0) * db(30.0 * (o - 0.5) + solo) * (o * 8.0).min(1.0);
        }
        self.tone.set(p.treble as f64, p.middle as f64, p.bass as f64);
        if p.presence as f64 != self.last_pres || p.depth as f64 != self.last_res {
            self.last_pres = p.presence as f64;
            self.last_res = p.depth as f64;
            self.presence.high_shelf(self.fs_os, 3000.0, -3.0 + 11.0 * self.last_pres);
            self.resonance.peak(self.fs_os, 95.0, 0.9, -2.0 + 10.0 * self.last_res);
        }

        let g = p.gain as f64;
        let gain_db = match ch {
            0 => -10.0 + 30.0 * g,
            1 => -6.0 + 34.0 * g,
            _ => 34.0 * g,
        };
        // DI level (~0.1-0.3 peak) -> grid volts scale; LEAD II takes real volts at its input jack
        let t_gain = if k || orl || my || nj || sb { amp_hg::INPUT_VOLTS } else { db(gain_db) * 4.0 };
        // power amp drive; the MYNA's is its channel VOLUME times its MASTER, ramped as one (as LEAD II's MASTER was)
        let t_master = if my { t_vol * t_att } else if nj || sb { t_vol } else { db(-16.0 + 26.0 * p.master as f64) };
        let ch_makeup = if ch == 0 { 1.6 } else { 1.0 };
        const TONE_MAKEUP: f64 = 3.2;

        let mut ob = [0.0f64; FACTOR];
        for s in buf.iter_mut() {
            self.s_gain += self.smooth * (t_gain - self.s_gain);
            self.s_master += self.smooth * (t_master - self.s_master);
            self.k_operate += self.smooth * ((if p.standby { 0.0 } else { 1.0 }) - self.k_operate);
            if orl {
                self.s_vol += self.smooth * (t_vol - self.s_vol);
                self.s_att += self.smooth * (t_att - self.s_att);
                self.s_rev += self.smooth * (t_rev - self.s_rev);
            }
            self.os.up(*s as f64, &mut ob);
            for o in ob.iter_mut() {
                let mut v = *o;
                for ((_, e), on) in pedals.iter_mut().zip(pedal_on) {
                    v = e.run(v, *on);
                }
                v *= self.s_gain;
                if sb {
                    let mut pair = self.x2.up(v);
                    let pa = &mut self.s_pa[self.s_el34];
                    for w in pair.iter_mut() {
                        let t = self.silverbird.process(*w) * pa.rail();
                        *w = pa.process(self.s_hp.process(t) * self.s_master);
                    }
                    *o = self.x2.down(pair[0], pair[1]) * self.k_operate;
                    continue;
                }
                if nj {
                    let mut pair = self.x2.up(v);
                    for w in pair.iter_mut() {
                        // the preamp's rail droops a little with the power amp's supply, as LEAD II's
                        let t = self.nightjar.process(*w, nch) * self.n_pa.rail();
                        let t = self.n_tone[nch].process(t) * NIGHTJAR_TONE_MAKEUP;
                        *w = self.n_pa.process(self.n_hp.process(t) * self.s_master);
                    }
                    *o = self.x2.down(pair[0], pair[1]) * self.k_operate;
                    continue;
                }
                if my {
                    let mut pair = self.x2.up(v);
                    let crunch = p.myna_crunch;
                    for w in pair.iter_mut() {
                        // the preamp's rail droops a little with the power amp's supply, as LEAD II's
                        let t = self.myna.process(*w, overdrive, crunch) * self.m_pa.rail();
                        let t = self.m_tone.process(t) * HG_TONE_MAKEUP;
                        *w = self.m_pa.process(self.m_hp.process(t) * self.s_master);
                    }
                    *o = self.x2.down(pair[0], pair[1]) * self.k_operate;
                    continue;
                }
                if orl {
                    let mut pair = self.x2.up(v);
                    for w in pair.iter_mut() {
                        let pa = if self.o_half { &mut self.o_pa_half } else { &mut self.o_pa };
                        // the channel, through its VOLUME, with the preamp's rail sagging with the supply
                        let t = self.oriole.process(*w, dirty) * pa.rail() * self.s_vol;
                        self.tank_acc += t;
                        let f = self.tank_sub as f64 * (1.0 / (2 * FACTOR) as f64);
                        self.tank_sub += 1;
                        let wet = self.tank_prev + f * (self.tank_cur - self.tank_prev);
                        let t = (t + wet * self.s_rev) * self.s_att;
                        *w = pa.process(self.o_hp.process(t));
                    }
                    *o = self.x2.down(pair[0], pair[1]) * self.k_operate;
                    continue;
                }
                if k {
                    let mut pair = self.x2.up(v);
                    for w in pair.iter_mut() {
                        let t = self.k800.process(*w) * self.k_pa.rail();
                        let t = self.k_tone.process(t) * K800_TONE_MAKEUP;
                        *w = self.k_pa.process(self.k_hp.process(t) * self.s_master);
                    }
                    *o = self.x2.down(pair[0], pair[1]) * self.k_operate;
                    continue;
                }
                {
                    let mut first = 0.0;
                    for st in 0..self.stage_count {
                        v = self.stages[st].process(v);
                        if st == 0 {
                            v = self.bright_cap.process(v);
                            first = v;
                        }
                    }
                    v -= first * self.blend; // one stage is inverted against the four
                    if ch == 2 {
                        v = self.lows.process(v);
                    }
                }
                v = self.tone.process(v * ch_makeup) * TONE_MAKEUP;

                // power amp: presence/depth, push-pull saturation with supply sag
                v = self.resonance.process(self.presence.process(v));
                v = self.power_hp.process(v) * self.s_master;
                let ceiling = 1.0 / (1.0 + 0.6 * self.sag_env);
                let y = ceiling * (v / ceiling).tanh();
                let ay = y.abs();
                self.sag_env += (if ay > self.sag_env { self.sag_atk } else { self.sag_rel }) * (ay - self.sag_env);
                *o = y;
            }
            *s = self.os.down(&ob) as f32;
            if orl {
                // one base-rate sample of the tank, fed the mean of the 8x samples just run
                self.tank_prev = self.tank_cur;
                self.tank_cur = self.tank.process(self.tank_acc * (1.0 / (2 * FACTOR) as f64));
                self.tank_acc = 0.0;
                self.tank_sub = 0;
            }
        }
    }
}
