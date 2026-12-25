//! Preamp + tone stack + power amp, all at 4x oversampling. Oversampled-slot pedals
//! (drives/fuzz) run inside the same oversampled region so they don't alias either.
//! Channel 3 (ACOUSTIC) swaps the tube stages for the acoustic-guitar simulator. Channel 4 (LEAD II)
//! is retired: it is read as MYNA OVERDRIVE, the same circuit (`spec::retire_lead_ii`); so are channels 0 to 2, the first ONYX's
//! (read as the new one's, `spec::retire_onyx`). Channels 5 and 6 are the
//! KESTREL K-800 head's HIGH and LOW inputs: its own circuit-level preamp (`amp_k800`), the
//! JCM800 tone stack and its own power amp, also at 8x. Channels 7 and 8 are the ORIOLE head's
//! CLEAN and DIRTY channels: its own two-channel preamp (`amp_oriole`), a spring tank at the base
//! rate, and four EL34s at full or half power, at 8x. Channels 9 and 10 are the MYNA head's NORMAL and OVERDRIVE:
//! LEAD II's preamp with a NORMAL channel built round it (`amp_myna`), LEAD II's tone stack and power amp, at 8x.
//! Channels 11, 12 and 13 are the NIGHTJAR head's CLEAN, CRUNCH and LEAD: three complete channels round LEAD II's input
//! stage (`amp_nightjar`), each with its own tone stack, VOLUME and PRESENCE, into LEAD II's power amp, at 8x.
//! Channels 14, 15 and 16 are the SILVERBIRD head's three: their own preamp and tone stacks (`amp_silverbird`) and a power
//! amp whose valves, rectifier, supply and feedback are switched with the channel, at 8x.
//! Channels 17 and 18 are the ONYX head's RHYTHM and LEAD: its own preamp and graphic EQ (`amp_onyx`), the spring tank and a SIMUL or
//! CLASS A power amp, at 8x.
//! Channels 19 to 22 are the IBIS head's four: its own preamp with two tone sections (`amp_ibis`) and four EL34s, at 8x.
//! Channels 23 to 26 are the FALCON head's four: a preamp each (`amp_falcon`) and a master section over them, at 8x.

use super::acoustic::AcousticSim;
use super::amp_falcon::{self, Falcon};
use super::amp_hg;
use super::amp_ibis::{self, Ibis};
use super::amp_k800::K800;
use super::amp_myna::{self, Myna};
use super::amp_nightjar::{self, Nightjar};
use super::amp_onyx::{self, Onyx};
use super::amp_oriole::{self, Oriole, SpringTank};
use super::amp_silverbird::{self, Silverbird};
use super::filters::{Biquad, ToneStack};
use super::oversampler::{Doubler, Oversampler, FACTOR};
use super::pedals::Stomp;
use super::power_amp::{self, PowerAmp};
use super::state::AmpState;

fn db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

pub struct AmpEngine {
    fs_os: f64,
    os: Oversampler,
    s_gain: f64,
    s_master: f64,
    smooth: f64,
    last_ch: i32,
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
    /// The ONYX: preamp (with its tone stack and EQ), power amp input high-pass, its power amp as SIMUL and as CLASS A. Its reverb
    /// runs through the ORIOLE's tank: only one head plays at a time.
    onyx: Onyx,
    x_hp: Biquad,
    x_pa: [PowerAmp; 2],
    x_class_a: usize,
    /// The IBIS: preamp (with its tone stacks), power amp input high-pass and power amp, at 8x.
    ibis: Ibis,
    i_hp: Biquad,
    i_pa: PowerAmp,
    /// The FALCON: preamp (with its tone stacks and DEEP), power amp input high-pass and power amp, at 8x.
    falcon: Falcon,
    f_hp: Biquad,
    f_pa: PowerAmp,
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
/// The ONYX's channels (RHYTHM, then LEAD).
const ONYX_RHYTHM: u8 = 17;
/// The ONYX's spring return level at REVERB 10, and its fixed depth: its DEEP is in the preamp.
const ONYX_REVERB: f64 = 1.2;
const ONYX_DEPTH: f64 = 0.2;
/// The IBIS's channels (1 to 4).
const IBIS_CH1: u8 = 19;
/// The FALCON's channels (1 to 4).
const FALCON_CH1: u8 = 23;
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
        AmpEngine {
            fs_os,
            os: Oversampler::new(),
            s_gain: 0.0,
            s_master: 0.0,
            smooth: 1.0 - (-1.0 / (sample_rate * 0.02)).exp(),
            last_ch: -1,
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
            onyx: Onyx::new(fs_os * 2.0),
            x_hp: {
                let mut b = Biquad::default();
                b.high_pass(fs_os * 2.0, 30.0, 0.7);
                b
            },
            x_pa: [PowerAmp::with_voicing(fs_os * 2.0, amp_onyx::SIMUL), PowerAmp::with_voicing(fs_os * 2.0, amp_onyx::CLASS_A)],
            x_class_a: 0,
            ibis: Ibis::new(fs_os * 2.0),
            i_hp: {
                let mut b = Biquad::default();
                b.high_pass(fs_os * 2.0, 30.0, 0.7);
                b
            },
            i_pa: PowerAmp::with_voicing(fs_os * 2.0, amp_ibis::POWER),
            falcon: Falcon::new(fs_os * 2.0),
            f_hp: {
                let mut b = Biquad::default();
                b.high_pass(fs_os * 2.0, 28.0, 0.7);
                b
            },
            f_pa: PowerAmp::with_voicing(fs_os * 2.0, amp_falcon::POWER),
        }
    }

    pub fn os_rate(&self) -> f64 {
        self.fs_os
    }

    fn reset_tank(&mut self) {
        self.tank.reset();
        (self.tank_acc, self.tank_prev, self.tank_cur, self.tank_sub) = (0.0, 0.0, 0.0, 0);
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
        let sb = (SILVERBIRD_CH1..=SILVERBIRD_CH1 + 2).contains(&p.channel);
        let nj = (NIGHTJAR_CLEAN..=NIGHTJAR_CLEAN + 2).contains(&p.channel);
        let ib = (IBIS_CH1..=IBIS_CH1 + 3).contains(&p.channel);
        let fa = (FALCON_CH1..=FALCON_CH1 + 3).contains(&p.channel);
        let orl = (ORIOLE_CLEAN..=ORIOLE_CLEAN + 1).contains(&p.channel);
        let k = (K800_HIGH..=K800_HIGH + 1).contains(&p.channel);
        // (everything else is the ONYX: the first one's channels, 0 to 2, have already been moved there too)
        let on = !(fa || ib || sb || nj || my || orl || k);
        let ch = if on { p.channel.clamp(ONYX_RHYTHM, ONYX_RHYTHM + 1) } else { p.channel };
        // whether the last channel was another of this head's (switching between them, the amp keeps running)
        let same_head = |first: u8| (first as i32..=first as i32 + 1).contains(&self.last_ch);
        if ch as i32 != self.last_ch {
            if on {
                // RHYTHM <-> LEAD is the head's own relay
                if !same_head(ONYX_RHYTHM) {
                    self.onyx.reset();
                    self.x_pa.iter_mut().for_each(|a| a.reset());
                    self.x_hp.reset();
                    self.reset_tank();
                    self.x2 = Doubler::new();
                }
            } else if ib {
                // the four channels are the head's own relays
                if !(IBIS_CH1 as i32..=IBIS_CH1 as i32 + 3).contains(&self.last_ch) {
                    self.ibis.reset();
                    self.i_pa.reset();
                    self.i_hp.reset();
                    self.x2 = Doubler::new();
                }
            } else if fa {
                // as are the FALCON's four
                if !(FALCON_CH1 as i32..=FALCON_CH1 as i32 + 3).contains(&self.last_ch) {
                    self.falcon.reset();
                    self.f_pa.reset();
                    self.f_hp.reset();
                    self.x2 = Doubler::new();
                }
            } else if sb {
                // as are the SILVERBIRD's three
                if !(SILVERBIRD_CH1 as i32..=SILVERBIRD_CH1 as i32 + 2).contains(&self.last_ch) {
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
                    self.reset_tank();
                    self.x2 = Doubler::new();
                }
            } else if !same_head(K800_HIGH) {
                // HIGH <-> LOW is only a different jack: the amp keeps running
                self.k800.reset();
                self.k_pa.reset();
                self.k_hp.reset();
                self.x2 = Doubler::new();
            }
            self.last_ch = ch as i32;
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
        if on {
            use crate::spec::onyx as o;
            let q = |i: usize| p.onyx[i] as f64;
            let lead = ch == ONYX_RHYTHM + 1;
            let [bright, treble_shift, bass_shift, deep, lead_bright, class_a] = p.onyx_switches;
            let eq = p.onyx_eq as i32;
            self.onyx.set(
                &amp_onyx::Knobs {
                    volume: q(o::VOLUME),
                    treble: q(o::TREBLE),
                    bass: q(o::BASS),
                    middle: q(o::MIDDLE),
                    lead_drive: q(o::LEAD_DRIVE),
                    lead_master: q(o::LEAD_MASTER),
                    eq: std::array::from_fn(|i| q(o::EQ + i)),
                    lead,
                    bright,
                    treble_shift,
                    bass_shift,
                    deep,
                    lead_bright,
                    eq_on: eq == o::EQ_IN || eq == o::EQ_AUTO && lead,
                },
                buf.len(),
                self.fs_os / FACTOR as f64,
            );
            if class_a as usize != self.x_class_a {
                self.x_class_a = class_a as usize;
                self.x_pa[self.x_class_a].reset();
            }
            self.x_pa[self.x_class_a].set(q(o::PRESENCE), ONYX_DEPTH);
            let v = q(o::MASTER);
            t_vol = db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0);
            t_rev = ONYX_REVERB * q(o::REVERB).powf(1.6);
        }
        if ib {
            use crate::spec::ibis as i;
            let c = (ch - IBIS_CH1) as usize;
            // the pair of channels, and which of the two
            let (row, n) = (c / 2, c % 2);
            let q = |k: usize| p.ibis[k] as f64;
            let (sw, sel) = (&p.ibis_switches, &p.ibis_selects);
            let k = amp_ibis::Knobs {
                gain: q(row * i::ROW + i::GAIN + n),
                bass: q(row * i::ROW + i::BASS),
                middle: q(row * i::ROW + i::MIDDLE),
                treble: q(row * i::ROW + i::TREBLE),
                bright: if c == 0 { 0 } else { sel[i::BRIGHT + c - 1] },
                scoop: sw[i::SCOOP],
                pre_eq: sel[i::PRE_EQ],
                modern: sw[i::MODERN + n],
                shift: sw[i::SHIFT],
                mode: sel[i::MODE + n],
                boost: sw[i::BOOST],
            };
            self.ibis.set(c, &k, buf.len(), self.fs_os / FACTOR as f64);
            self.i_pa.set(if row == 0 { amp_ibis::LOW_PRESENCE } else { q(i::PRESENCE) }, amp_ibis::DEPTH[sw[i::DEPTH] as usize]);
            // the channel's VOLUME, then the MASTER over all four (0 dB at noon)
            let (v, o) = (q(row * i::ROW + i::VOLUME + n), q(i::MASTER));
            t_vol = db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0) * db(30.0 * (o - 0.5)) * (o * 8.0).min(1.0);
        }
        if fa {
            use crate::spec::falcon as f;
            let c = (ch - FALCON_CH1) as usize;
            let q = |k: usize| p.falcon[k] as f64;
            let row = |k: usize| q(c * f::ROW + k);
            let sw = &p.falcon_switches;
            let k = amp_falcon::Knobs { gain: row(f::GAIN), treble: row(f::TREBLE), middle: row(f::MIDDLE), bass: row(f::BASS), deep: q(f::DEEP), bright: c < 2 && sw[f::BRIGHT + c] };
            self.falcon.set(c, &k, buf.len(), self.fs_os / FACTOR as f64);
            self.f_pa.set(q(f::PRESENCE), amp_falcon::DEPTH);
            // the channel's VOLUME, then the MASTER over all four (0 dB at noon); SEND 2 brings MIX in on top of it
            let (v, o) = (row(f::VOLUME), q(f::MASTER));
            let send = if sw[f::SEND_2] { amp_falcon::SEND_DB * q(f::MIX) } else { 0.0 };
            t_vol = if sw[f::MUTE] { 0.0 } else { db(-16.0 + 26.0 * v) * (v * 8.0).min(1.0) * db(30.0 * (o - 0.5) + send) * (o * 8.0).min(1.0) };
        }
        // every head takes real volts at its input jack
        let t_gain = amp_hg::INPUT_VOLTS;
        // power amp drive; the MYNA's is its channel VOLUME times its MASTER, ramped as one (as LEAD II's MASTER was)
        let t_master = if my { t_vol * t_att } else if nj || sb || on || ib || fa { t_vol } else { db(-16.0 + 26.0 * p.master as f64) };

        let mut ob = [0.0f64; FACTOR];
        for s in buf.iter_mut() {
            self.s_gain += self.smooth * (t_gain - self.s_gain);
            self.s_master += self.smooth * (t_master - self.s_master);
            self.k_operate += self.smooth * ((if p.standby { 0.0 } else { 1.0 }) - self.k_operate);
            if orl || on {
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
                let mut pair = self.x2.up(v);
                if on {
                    for w in pair.iter_mut() {
                        // the preamp, with the spring return mixed in, DEEP, the MASTER, the EQ, the power amp
                        let pa = &mut self.x_pa[self.x_class_a];
                        let t = self.onyx.process(*w) * pa.rail();
                        self.tank_acc += t;
                        let f = self.tank_sub as f64 * (1.0 / (2 * FACTOR) as f64);
                        self.tank_sub += 1;
                        let t = t + (self.tank_prev + f * (self.tank_cur - self.tank_prev)) * self.s_rev;
                        let t = self.onyx.deepen(t) * self.s_master;
                        *w = pa.process(self.x_hp.process(self.onyx.equalise(t)));
                    }
                } else if ib {
                    for w in pair.iter_mut() {
                        let t = self.ibis.process(*w) * self.i_pa.rail();
                        *w = self.i_pa.process(self.i_hp.process(t) * self.s_master);
                    }
                } else if fa {
                    for w in pair.iter_mut() {
                        let t = self.falcon.process(*w) * self.f_pa.rail();
                        *w = self.f_pa.process(self.f_hp.process(t) * self.s_master);
                    }
                } else if sb {
                    let pa = &mut self.s_pa[self.s_el34];
                    for w in pair.iter_mut() {
                        let t = self.silverbird.process(*w) * pa.rail();
                        *w = pa.process(self.s_hp.process(t) * self.s_master);
                    }
                } else if nj {                    for w in pair.iter_mut() {
                        // the preamp's rail droops a little with the power amp's supply, as LEAD II's
                        let t = self.nightjar.process(*w, nch) * self.n_pa.rail();
                        let t = self.n_tone[nch].process(t) * NIGHTJAR_TONE_MAKEUP;
                        *w = self.n_pa.process(self.n_hp.process(t) * self.s_master);
                    }
                } else if my {
                    let crunch = p.myna_crunch;
                    for w in pair.iter_mut() {
                        // the preamp's rail droops a little with the power amp's supply, as LEAD II's
                        let t = self.myna.process(*w, overdrive, crunch) * self.m_pa.rail();
                        let t = self.m_tone.process(t) * HG_TONE_MAKEUP;
                        *w = self.m_pa.process(self.m_hp.process(t) * self.s_master);
                    }
                } else if orl {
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
                } else {
                    for w in pair.iter_mut() {
                        let t = self.k800.process(*w) * self.k_pa.rail();
                        let t = self.k_tone.process(t) * K800_TONE_MAKEUP;
                        *w = self.k_pa.process(self.k_hp.process(t) * self.s_master);
                    }
                }
                *o = self.x2.down(pair[0], pair[1]) * self.k_operate;
            }
            *s = self.os.down(&ob) as f32;
            if orl || on {
                // one base-rate sample of the tank, fed the mean of the 8x samples just run
                self.tank_prev = self.tank_cur;
                self.tank_cur = self.tank.process(self.tank_acc * (1.0 / (2 * FACTOR) as f64));
                self.tank_acc = 0.0;
                self.tank_sub = 0;
            }
        }
    }
}
