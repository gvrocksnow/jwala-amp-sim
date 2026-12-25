//! A plain snapshot of every control, taken once per audio block. Keeps the DSP independent
//! of the plugin framework (the offline renderer fills it from a preset instead).

use crate::spec::{self, MAX_FX_PARAMS};
use std::collections::HashMap;

#[derive(Clone, Copy, Default)]
pub struct AmpState {
    pub gain: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
    pub presence: f32,
    pub depth: f32,
    pub master: f32,
    /// 0 to 2 the first ONYX's (retired: read as the new one's, see `spec::retire_onyx`), 3 acoustic, 4 lead II (retired: read as MYNA OVERDRIVE, see `spec::retire_lead_ii`); 5 and 6 the KESTREL K-800's HIGH and LOW
    /// inputs; 7 and 8 the ORIOLE's CLEAN and DIRTY channels; 9 and 10 the MYNA's NORMAL and OVERDRIVE; 11, 12 and 13 the
    /// NIGHTJAR's CLEAN, CRUNCH and LEAD; 14, 15 and 16 the SILVERBIRD's channels 1 to 3; 17 and 18 the ONYX's
    /// RHYTHM and LEAD; 19 to 22 the IBIS's channels 1 to 4; 23 to 26 the FALCON's.
    pub channel: u8,
    pub bright: bool,
    /// Acoustic-channel switches (see `dsp::acoustic`).
    pub decay: bool,
    pub attack: bool,
    pub dynamic: bool,
    /// The K-800's, the ORIOLE's and the MYNA's STANDBY switch: the head is muted while it is on.
    pub standby: bool,
    /// The ORIOLE's own knobs (`spec::ORIOLE_KNOBS`) and its FULL / HALF power switch.
    pub oriole: [f32; 10],
    pub half_power: bool,
    /// The MYNA's own knobs (`spec::MYNA_KNOBS`), its NORMAL channel's BRIGHT and CRUNCH switches and its OVERDRIVE
    /// channel's BRIGHT (the panel's one BRIGHT toggle acts on the selected channel).
    pub myna: [f32; 10],
    pub myna_bright: bool,
    pub myna_crunch: bool,
    pub myna_od_bright: bool,
    /// The NIGHTJAR's own knobs (`spec::NIGHTJAR_KNOBS`): six per channel.
    pub nightjar: [f32; 18],
    /// The SILVERBIRD's own knobs (`spec::SILVERBIRD_KNOBS`) and switches: per channel its mode (`spec::SILVERBIRD_MODES`),
    /// 50 WATT and valve rectifier; then for the whole head EL34s, SPONGY mains and the footswitch's SOLO.
    pub silverbird: [f32; 20],
    pub sb_mode: [u8; 3],
    pub sb_half: [bool; 3],
    pub sb_tube: [bool; 3],
    pub sb_el34: bool,
    pub sb_spongy: bool,
    pub sb_solo: bool,
    /// The ONYX's own knobs (`spec::ONYX_KNOBS`), its pulls and SIMUL / CLASS A switch (`spec::ONYX_SWITCHES`) and its EQ toggle
    /// (`spec::ONYX_EQ`).
    pub onyx: [f32; 14],
    pub onyx_switches: [bool; 6],
    pub onyx_eq: u8,
    /// The IBIS's own knobs (`spec::IBIS_KNOBS`) and switches (`spec::IBIS_SWITCHES`, `spec::IBIS_SELECTS`).
    pub ibis: [f32; 16],
    pub ibis_switches: [bool; 6],
    pub ibis_selects: [u8; 6],
    /// The FALCON's own knobs (`spec::FALCON_KNOBS`) and switches (`spec::FALCON_SWITCHES`).
    pub falcon: [f32; 24],
    pub falcon_switches: [bool; 4],
}

impl AmpState {
    /// `spec::retire_lead_ii` on a live state (a host automating the old channel 4).
    pub fn retire_lead_ii(&mut self) {
        if self.channel as i32 != spec::HIGAIN {
            return;
        }
        use spec::myna as m;
        let a = [self.gain, self.bass, self.middle, self.treble, self.presence, self.depth, self.master];
        for (v, i) in a.into_iter().zip([m::OVERDRIVE_GAIN, m::BASS, m::MIDDLE, m::TREBLE, m::PRESENCE, m::DEPTH, m::OVERDRIVE_VOLUME]) {
            self.myna[i] = v;
        }
        self.myna[m::MASTER] = 0.75;
        self.myna_od_bright = self.bright;
        self.channel = spec::MYNA_OVERDRIVE as u8;
    }

    /// `spec::retire_onyx` on a live state.
    pub fn retire_onyx(&mut self) {
        if self.channel > 2 {
            return;
        }
        let (to, knobs, deep) = spec::retired_onyx(self.channel as i32, &[self.gain, self.bass, self.middle, self.treble, self.presence, self.depth, self.master]);
        for (i, v) in knobs {
            self.onyx[i] = v;
        }
        self.onyx_switches[0] = self.bright;
        self.onyx_switches[3] = deep;
        self.channel = to as u8;
    }
}

#[derive(Clone, Copy, Default)]
pub struct CabState {
    pub enabled: bool,
    /// 0..2 built-in, 3 = user IR.
    pub model: u8,
    pub mic_pos: f32,
    pub distance: f32,
    pub low_cut: f32,
    pub high_cut: f32,
}

#[derive(Clone, Copy, Default)]
pub struct FxState {
    pub on: bool,
    pub p: [f32; MAX_FX_PARAMS],
}

/// The graphic EQ: band sliders, then LEVEL (see `spec::EQ_KNOBS`).
#[derive(Clone, Copy, Default)]
pub struct EqState {
    pub on: bool,
    pub p: [f32; spec::EQ_BANDS + 1],
}

#[derive(Clone, Copy, Default)]
pub struct RigState {
    pub input: f32,
    pub gate: f32,
    pub output: f32,
    pub stereo_input: bool,
    pub amp: AmpState,
    pub cab: CabState,
    pub eq: EqState,
    pub pre: [FxState; 4],
    pub post: [FxState; 5],
    pub tuner_mute: bool,
}

impl RigState {
    /// Builds a state from a preset-style key map; anything missing uses its default
    /// (effects default to off), like `RigModel.Load` in the C# version.
    pub fn from_map(d: &HashMap<String, f32>) -> Self {
        let get = |k: &str, def: f32| d.get(k).copied().unwrap_or(def);
        let mut s = RigState {
            input: get("global.INPUT", spec::GLOBALS[0].default),
            gate: get("global.GATE", spec::GLOBALS[1].default),
            output: get("global.OUTPUT", spec::GLOBALS[2].default),
            stereo_input: get("global.STEREO", 0.0) > 0.5,
            ..Default::default()
        };
        let a: Vec<f32> = spec::AMP_KNOBS.iter().map(|p| get(&format!("amp.{}", p.name), p.default)).collect();
        s.amp = AmpState {
            gain: a[0],
            bass: a[1],
            middle: a[2],
            treble: a[3],
            presence: a[4],
            depth: a[5],
            master: a[6],
            channel: get("amp.CHANNEL", spec::ONYX_LEAD as f32) as u8,
            bright: get("amp.BRIGHT", 0.0) > 0.5,
            decay: get("amp.DECAY", 0.0) > 0.5,
            attack: get("amp.ATTACK", 0.0) > 0.5,
            dynamic: get("amp.DYNAMIC", 0.0) > 0.5,
            standby: get("amp.STANDBY", 0.0) > 0.5,
            oriole: std::array::from_fn(|i| get(&format!("oriole.{}", spec::ORIOLE_KNOBS[i].name), spec::ORIOLE_KNOBS[i].default)),
            half_power: get("oriole.HALF", 0.0) > 0.5,
            myna: std::array::from_fn(|i| get(&format!("myna.{}", spec::MYNA_KNOBS[i].name), spec::MYNA_KNOBS[i].default)),
            myna_bright: get("myna.BRIGHT", 0.0) > 0.5,
            myna_crunch: get("myna.CRUNCH", 0.0) > 0.5,
            myna_od_bright: get("myna.OD BRIGHT", 0.0) > 0.5,
            nightjar: std::array::from_fn(|i| get(&format!("nightjar.{}", spec::NIGHTJAR_KNOBS[i].name), spec::NIGHTJAR_KNOBS[i].default)),
            silverbird: std::array::from_fn(|i| get(&format!("silverbird.{}", spec::SILVERBIRD_KNOBS[i].name), spec::SILVERBIRD_KNOBS[i].default)),
            sb_mode: std::array::from_fn(|c| get(&format!("silverbird.CH{} MODE", c + 1), spec::SILVERBIRD_MODE_DEFAULT[c] as f32).round() as u8),
            sb_half: std::array::from_fn(|c| get(&format!("silverbird.CH{} 50W", c + 1), 0.0) > 0.5),
            sb_tube: std::array::from_fn(|c| get(&format!("silverbird.CH{} TUBE", c + 1), 0.0) > 0.5),
            sb_el34: get("silverbird.EL34", 0.0) > 0.5,
            sb_spongy: get("silverbird.SPONGY", 0.0) > 0.5,
            sb_solo: get("silverbird.SOLO ON", 0.0) > 0.5,
            onyx: std::array::from_fn(|i| get(&format!("onyx.{}", spec::ONYX_KNOBS[i].name), spec::ONYX_KNOBS[i].default)),
            onyx_switches: spec::ONYX_SWITCHES.map(|(k, _)| get(k, 0.0) > 0.5),
            onyx_eq: get("onyx.EQ", 0.0).round() as u8,
            ibis: std::array::from_fn(|i| get(&format!("ibis.{}", spec::IBIS_KNOBS[i].name), spec::IBIS_KNOBS[i].default)),
            ibis_switches: spec::IBIS_SWITCHES.map(|(k, _)| get(k, 0.0) > 0.5),
            ibis_selects: spec::IBIS_SELECTS.map(|(k, _, _, d)| get(k, d as f32).round().clamp(0.0, 2.0) as u8),
            falcon: std::array::from_fn(|i| get(&format!("falcon.{}", spec::FALCON_KNOBS[i].name), spec::FALCON_KNOBS[i].default)),
            falcon_switches: spec::FALCON_SWITCHES.map(|(k, _)| get(k, 0.0) > 0.5),
        };
        s.amp.retire_lead_ii();
        s.amp.retire_onyx();
        let c: Vec<f32> = spec::CAB_KNOBS.iter().map(|p| get(&format!("cab.{}", p.name), p.default)).collect();
        s.cab = CabState {
            enabled: get("cab.ON", 1.0) > 0.5,
            model: get("cab.MODEL", 0.0) as u8,
            mic_pos: c[0],
            distance: c[1],
            low_cut: c[2],
            high_cut: c[3],
        };
        s.eq.on = get("eq.ON", 0.0) > 0.5;
        for (i, ps) in spec::EQ_KNOBS.iter().enumerate() {
            s.eq.p[i] = get(&format!("eq.{}", ps.name), ps.default);
        }
        for (fx, sp) in s.pre.iter_mut().zip(spec::PRE.iter()).chain(s.post.iter_mut().zip(spec::POST.iter())) {
            fx.on = get(&format!("{}.ON", sp.id), 0.0) > 0.5;
            for (i, ps) in sp.params.iter().enumerate() {
                fx.p[i] = get(&format!("{}.{}", sp.id, ps.name), ps.default);
            }
        }
        s
    }
}
