//! Host-visible parameters. IDs are the preset keys ("amp.GAIN", "comp.SUSTAIN", "delay.ON"…),
//! so presets and plugin state share one vocabulary.

use crate::dsp::state::{AmpState, CabState, EqState, FxState, RigState};
use crate::spec::{self, EffectSpec, ParamSpec};
use nih_plug::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};

/// One effect's bypass switch and knobs.
pub struct FxParams {
    pub spec: &'static EffectSpec,
    pub on: BoolParam,
    pub knobs: Vec<FloatParam>,
}

/// Non-parameter state saved with the plugin (and restored by the host).
#[derive(Default, Clone)]
pub struct Persisted {
    pub preset: String,
    pub ir_path: String,
    pub editor_size: (u32, u32),
}

pub struct TubeParams {
    pub globals: Vec<FloatParam>,
    /// Process the right input channel separately instead of ignoring it (mono input default).
    pub stereo_input: BoolParam,
    pub amp: Vec<FloatParam>,
    pub channel: IntParam,
    pub bright: BoolParam,
    pub decay: BoolParam,
    pub attack: BoolParam,
    pub dynamic: BoolParam,
    /// The KESTREL K-800's, the ORIOLE's and the MYNA's STANDBY switch.
    pub standby: BoolParam,
    /// The ORIOLE's knobs (`spec::ORIOLE_KNOBS`) and its FULL / HALF power switch.
    pub oriole: Vec<FloatParam>,
    pub half_power: BoolParam,
    /// The MYNA's knobs (`spec::MYNA_KNOBS`) and its BRIGHT and CRUNCH switches.
    pub myna: Vec<FloatParam>,
    pub myna_bright: BoolParam,
    pub myna_crunch: BoolParam,
    pub myna_od_bright: BoolParam,
    /// The NIGHTJAR's knobs (`spec::NIGHTJAR_KNOBS`).
    pub nightjar: Vec<FloatParam>,
    /// The SILVERBIRD's knobs (`spec::SILVERBIRD_KNOBS`) and switches (see `AmpState::sb_mode` and on).
    pub silverbird: Vec<FloatParam>,
    pub sb_mode: Vec<IntParam>,
    pub sb_half: Vec<BoolParam>,
    pub sb_tube: Vec<BoolParam>,
    pub sb_el34: BoolParam,
    pub sb_spongy: BoolParam,
    pub sb_solo: BoolParam,
    /// The ONYX's knobs (`spec::ONYX_KNOBS`), switches (`spec::ONYX_SWITCHES`) and EQ toggle (`spec::ONYX_EQ`).
    pub onyx: Vec<FloatParam>,
    pub onyx_switches: Vec<BoolParam>,
    pub onyx_eq: IntParam,
    /// The IBIS's knobs (`spec::IBIS_KNOBS`) and switches (`spec::IBIS_SWITCHES`, `spec::IBIS_SELECTS`).
    pub ibis: Vec<FloatParam>,
    pub ibis_switches: Vec<BoolParam>,
    pub ibis_selects: Vec<IntParam>,
    /// The FALCON's knobs (`spec::FALCON_KNOBS`) and switches (`spec::FALCON_SWITCHES`).
    pub falcon: Vec<FloatParam>,
    pub falcon_switches: Vec<BoolParam>,
    pub cab_on: BoolParam,
    pub cab_model: IntParam,
    pub cab: Vec<FloatParam>,
    pub eq_on: BoolParam,
    /// Graphic EQ bands, then LEVEL.
    pub eq: Vec<FloatParam>,
    pub pre: Vec<FxParams>,
    pub post: Vec<FxParams>,
    pub persisted: RwLock<Persisted>,
}

/// Default editor size in logical pixels (the C# window's client area).
pub const EDITOR_SIZE: (u32, u32) = (1320, 820);
pub const EDITOR_MIN: (u32, u32) = (1180, 720);

fn title(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut c = lower.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn knob(prefix: &str, ps: &ParamSpec) -> FloatParam {
    let fmt = ps.fmt;
    FloatParam::new(format!("{prefix} {}", title(ps.name)), ps.default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(Arc::new(move |v| fmt(v)))
}

fn fx(spec: &'static EffectSpec) -> FxParams {
    let pretty = title(spec.name);
    FxParams {
        spec,
        on: BoolParam::new(format!("{pretty} On"), false),
        knobs: spec.params.iter().map(|p| knob(&pretty, p)).collect(),
    }
}

impl Default for TubeParams {
    fn default() -> Self {
        TubeParams {
            globals: spec::GLOBALS.iter().map(|p| knob("Global", p)).collect(),
            stereo_input: BoolParam::new("Global Stereo Input", false),
            amp: spec::AMP_KNOBS.iter().map(|p| knob("Amp", p)).collect(),
            channel: IntParam::new("Amp Channel", spec::ONYX_LEAD, IntRange::Linear { min: 0, max: spec::LAST_CHANNEL })
                .with_value_to_string(Arc::new(|v| spec::CHANNELS[v.clamp(0, spec::LAST_CHANNEL) as usize].to_string())),
            bright: BoolParam::new("Amp Bright", false),
            decay: BoolParam::new("Amp Decay", false),
            attack: BoolParam::new("Amp Attack", false),
            dynamic: BoolParam::new("Amp Dynamic", false),
            standby: BoolParam::new("Amp Standby", false),
            oriole: spec::ORIOLE_KNOBS.iter().map(|p| knob("Oriole-100", p)).collect(),
            half_power: BoolParam::new("Oriole-100 Half Power", false),
            myna: spec::MYNA_KNOBS.iter().map(|p| knob("Myna", p)).collect(),
            myna_bright: BoolParam::new("Myna Bright", false),
            myna_crunch: BoolParam::new("Myna Crunch", false),
            myna_od_bright: BoolParam::new("Myna OD Bright", false),
            nightjar: spec::NIGHTJAR_KNOBS.iter().map(|p| knob("Nightjar", p)).collect(),
            silverbird: spec::SILVERBIRD_KNOBS.iter().map(|p| knob("Silverbird", p)).collect(),
            sb_mode: (0..3)
                .map(|c| {
                    let m = spec::SILVERBIRD_MODES[c];
                    IntParam::new(format!("Silverbird Ch{} Mode", c + 1), spec::SILVERBIRD_MODE_DEFAULT[c], IntRange::Linear { min: 0, max: m.len() as i32 - 1 })
                        .with_value_to_string(Arc::new(move |v| m[v.clamp(0, m.len() as i32 - 1) as usize].to_string()))
                })
                .collect(),
            sb_half: (1..=3).map(|c| BoolParam::new(format!("Silverbird Ch{c} 50 Watt"), false)).collect(),
            sb_tube: (1..=3).map(|c| BoolParam::new(format!("Silverbird Ch{c} Tube Rectifier"), false)).collect(),
            sb_el34: BoolParam::new("Silverbird EL34", false),
            sb_spongy: BoolParam::new("Silverbird Spongy", false),
            sb_solo: BoolParam::new("Silverbird Solo On", false),
            onyx: spec::ONYX_KNOBS.iter().map(|p| knob("Onyx", p)).collect(),
            onyx_switches: spec::ONYX_SWITCHES.iter().map(|(_, n)| BoolParam::new(*n, false)).collect(),
            onyx_eq: IntParam::new("Onyx EQ Switch", spec::onyx::EQ_AUTO, IntRange::Linear { min: 0, max: 2 }).with_value_to_string(Arc::new(|v| spec::ONYX_EQ[v.clamp(0, 2) as usize].to_string())),
            ibis: spec::IBIS_KNOBS.iter().map(|p| knob("Ibis", p)).collect(),
            ibis_switches: spec::IBIS_SWITCHES.iter().map(|(_, n)| BoolParam::new(*n, false)).collect(),
            ibis_selects: spec::IBIS_SELECTS.iter().map(|&(_, n, names, d)| IntParam::new(n, d, IntRange::Linear { min: 0, max: 2 }).with_value_to_string(Arc::new(move |v| names[v.clamp(0, 2) as usize].to_string()))).collect(),
            falcon: spec::FALCON_KNOBS.iter().map(|p| knob("Falcon", p)).collect(),
            falcon_switches: spec::FALCON_SWITCHES.iter().map(|(_, n)| BoolParam::new(*n, false)).collect(),
            cab_on: BoolParam::new("Cab On", true),
            cab_model: IntParam::new("Cab Model", 0, IntRange::Linear { min: 0, max: 3 })
                .with_value_to_string(Arc::new(|v| spec::CAB_MODELS[v.clamp(0, 3) as usize].to_string())),
            cab: spec::CAB_KNOBS.iter().map(|p| knob("Cab", p)).collect(),
            eq_on: BoolParam::new("EQ On", false),
            eq: spec::EQ_KNOBS.iter().map(|p| knob("EQ", p)).collect(),
            pre: spec::PRE.iter().map(fx).collect(),
            post: spec::POST.iter().map(fx).collect(),
            persisted: RwLock::new(Persisted { editor_size: EDITOR_SIZE, ..Default::default() }),
        }
    }
}

/// A reference to any normalised knob, used by the UI.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Knob {
    Global(usize),
    Amp(usize),
    /// `spec::ORIOLE_KNOBS`
    Oriole(usize),
    /// `spec::MYNA_KNOBS`
    Myna(usize),
    /// `spec::NIGHTJAR_KNOBS`
    Nightjar(usize),
    /// `spec::SILVERBIRD_KNOBS`
    Silverbird(usize),
    /// `spec::ONYX_KNOBS`
    Onyx(usize),
    /// `spec::IBIS_KNOBS`
    Ibis(usize),
    /// `spec::FALCON_KNOBS`
    Falcon(usize),
    Cab(usize),
    Eq(usize),
    Pre(usize, usize),
    Post(usize, usize),
}

impl TubeParams {
    pub fn knob(&self, k: Knob) -> &FloatParam {
        match k {
            Knob::Global(i) => &self.globals[i],
            Knob::Amp(i) => &self.amp[i],
            Knob::Oriole(i) => &self.oriole[i],
            Knob::Myna(i) => &self.myna[i],
            Knob::Nightjar(i) => &self.nightjar[i],
            Knob::Silverbird(i) => &self.silverbird[i],
            Knob::Onyx(i) => &self.onyx[i],
            Knob::Ibis(i) => &self.ibis[i],
            Knob::Falcon(i) => &self.falcon[i],
            Knob::Cab(i) => &self.cab[i],
            Knob::Eq(i) => &self.eq[i],
            Knob::Pre(f, i) => &self.pre[f].knobs[i],
            Knob::Post(f, i) => &self.post[f].knobs[i],
        }
    }

    pub fn knob_spec(&self, k: Knob) -> &'static ParamSpec {
        match k {
            Knob::Global(i) => &spec::GLOBALS[i],
            Knob::Amp(i) => &spec::AMP_KNOBS[i],
            Knob::Oriole(i) => &spec::ORIOLE_KNOBS[i],
            Knob::Myna(i) => &spec::MYNA_KNOBS[i],
            Knob::Nightjar(i) => &spec::NIGHTJAR_KNOBS[i],
            Knob::Silverbird(i) => &spec::SILVERBIRD_KNOBS[i],
            Knob::Onyx(i) => &spec::ONYX_KNOBS[i],
            Knob::Ibis(i) => &spec::IBIS_KNOBS[i],
            Knob::Falcon(i) => &spec::FALCON_KNOBS[i],
            Knob::Cab(i) => &spec::CAB_KNOBS[i],
            Knob::Eq(i) => &spec::EQ_KNOBS[i],
            Knob::Pre(f, i) => &spec::PRE[f].params[i],
            Knob::Post(f, i) => &spec::POST[f].params[i],
        }
    }

    /// Snapshot for the audio thread (no allocation).
    pub fn snapshot(&self) -> RigState {
        let a = |i: usize| self.amp[i].value();
        let fxs = |f: &FxParams| {
            let mut s = FxState { on: f.on.value(), ..Default::default() };
            for (i, k) in f.knobs.iter().enumerate() {
                s.p[i] = k.value();
            }
            s
        };
        let mut st = RigState {
            input: self.globals[0].value(),
            gate: self.globals[1].value(),
            output: self.globals[2].value(),
            stereo_input: self.stereo_input.value(),
            amp: AmpState {
                gain: a(0),
                bass: a(1),
                middle: a(2),
                treble: a(3),
                presence: a(4),
                depth: a(5),
                master: a(6),
                channel: self.channel.value() as u8,
                bright: self.bright.value(),
                decay: self.decay.value(),
                attack: self.attack.value(),
                dynamic: self.dynamic.value(),
                standby: self.standby.value(),
                oriole: std::array::from_fn(|i| self.oriole[i].value()),
                half_power: self.half_power.value(),
                myna: std::array::from_fn(|i| self.myna[i].value()),
                myna_bright: self.myna_bright.value(),
                myna_crunch: self.myna_crunch.value(),
                myna_od_bright: self.myna_od_bright.value(),
                nightjar: std::array::from_fn(|i| self.nightjar[i].value()),
                silverbird: std::array::from_fn(|i| self.silverbird[i].value()),
                sb_mode: std::array::from_fn(|i| self.sb_mode[i].value() as u8),
                sb_half: std::array::from_fn(|i| self.sb_half[i].value()),
                sb_tube: std::array::from_fn(|i| self.sb_tube[i].value()),
                sb_el34: self.sb_el34.value(),
                sb_spongy: self.sb_spongy.value(),
                sb_solo: self.sb_solo.value(),
                onyx: std::array::from_fn(|i| self.onyx[i].value()),
                onyx_switches: std::array::from_fn(|i| self.onyx_switches[i].value()),
                onyx_eq: self.onyx_eq.value() as u8,
                ibis: std::array::from_fn(|i| self.ibis[i].value()),
                ibis_switches: std::array::from_fn(|i| self.ibis_switches[i].value()),
                ibis_selects: std::array::from_fn(|i| self.ibis_selects[i].value() as u8),
                falcon: std::array::from_fn(|i| self.falcon[i].value()),
                falcon_switches: std::array::from_fn(|i| self.falcon_switches[i].value()),
            },
            cab: CabState {
                enabled: self.cab_on.value(),
                model: self.cab_model.value() as u8,
                mic_pos: self.cab[0].value(),
                distance: self.cab[1].value(),
                low_cut: self.cab[2].value(),
                high_cut: self.cab[3].value(),
            },
            eq: EqState { on: self.eq_on.value(), p: std::array::from_fn(|i| self.eq[i].value()) },
            ..Default::default()
        };
        for (s, f) in st.pre.iter_mut().zip(&self.pre) {
            *s = fxs(f);
        }
        for (s, f) in st.post.iter_mut().zip(&self.post) {
            *s = fxs(f);
        }
        st.amp.retire_lead_ii();
        st.amp.retire_onyx();
        st
    }

    /// The current settings as a preset-style key map (what user presets store).
    pub fn to_map(&self) -> HashMap<String, f32> {
        let mut d = HashMap::new();
        for (p, s) in self.globals.iter().zip(&spec::GLOBALS) {
            d.insert(format!("global.{}", s.name), p.value());
        }
        d.insert("global.STEREO".into(), self.stereo_input.value() as i32 as f32);
        for (p, s) in self.amp.iter().zip(&spec::AMP_KNOBS) {
            d.insert(format!("amp.{}", s.name), p.value());
        }
        d.insert("amp.CHANNEL".into(), self.channel.value() as f32);
        d.insert("amp.BRIGHT".into(), self.bright.value() as i32 as f32);
        d.insert("amp.DECAY".into(), self.decay.value() as i32 as f32);
        d.insert("amp.ATTACK".into(), self.attack.value() as i32 as f32);
        d.insert("amp.DYNAMIC".into(), self.dynamic.value() as i32 as f32);
        d.insert("amp.STANDBY".into(), self.standby.value() as i32 as f32);
        for (p, s) in self.oriole.iter().zip(&spec::ORIOLE_KNOBS) {
            d.insert(format!("oriole.{}", s.name), p.value());
        }
        d.insert("oriole.HALF".into(), self.half_power.value() as i32 as f32);
        for (p, s) in self.myna.iter().zip(&spec::MYNA_KNOBS) {
            d.insert(format!("myna.{}", s.name), p.value());
        }
        d.insert("myna.BRIGHT".into(), self.myna_bright.value() as i32 as f32);
        d.insert("myna.CRUNCH".into(), self.myna_crunch.value() as i32 as f32);
        d.insert("myna.OD BRIGHT".into(), self.myna_od_bright.value() as i32 as f32);
        for (p, s) in self.nightjar.iter().zip(&spec::NIGHTJAR_KNOBS) {
            d.insert(format!("nightjar.{}", s.name), p.value());
        }
        for (p, s) in self.silverbird.iter().zip(&spec::SILVERBIRD_KNOBS) {
            d.insert(format!("silverbird.{}", s.name), p.value());
        }
        for c in 0..3 {
            d.insert(format!("silverbird.CH{} MODE", c + 1), self.sb_mode[c].value() as f32);
            d.insert(format!("silverbird.CH{} 50W", c + 1), self.sb_half[c].value() as i32 as f32);
            d.insert(format!("silverbird.CH{} TUBE", c + 1), self.sb_tube[c].value() as i32 as f32);
        }
        d.insert("silverbird.EL34".into(), self.sb_el34.value() as i32 as f32);
        d.insert("silverbird.SPONGY".into(), self.sb_spongy.value() as i32 as f32);
        d.insert("silverbird.SOLO ON".into(), self.sb_solo.value() as i32 as f32);
        for (p, s) in self.onyx.iter().zip(&spec::ONYX_KNOBS) {
            d.insert(format!("onyx.{}", s.name), p.value());
        }
        for (p, (k, _)) in self.onyx_switches.iter().zip(&spec::ONYX_SWITCHES) {
            d.insert(k.to_string(), p.value() as i32 as f32);
        }
        d.insert("onyx.EQ".into(), self.onyx_eq.value() as f32);
        for (p, s) in self.ibis.iter().zip(&spec::IBIS_KNOBS) {
            d.insert(format!("ibis.{}", s.name), p.value());
        }
        for (p, (k, ..)) in self.ibis_selects.iter().zip(&spec::IBIS_SELECTS) {
            d.insert(k.to_string(), p.value() as f32);
        }
        for (p, (k, _)) in self.ibis_switches.iter().zip(&spec::IBIS_SWITCHES) {
            d.insert(k.to_string(), p.value() as i32 as f32);
        }
        for (p, s) in self.falcon.iter().zip(&spec::FALCON_KNOBS) {
            d.insert(format!("falcon.{}", s.name), p.value());
        }
        for (p, (k, _)) in self.falcon_switches.iter().zip(&spec::FALCON_SWITCHES) {
            d.insert(k.to_string(), p.value() as i32 as f32);
        }
        d.insert("cab.ON".into(), self.cab_on.value() as i32 as f32);
        d.insert("cab.MODEL".into(), self.cab_model.value() as f32);
        for (p, s) in self.cab.iter().zip(&spec::CAB_KNOBS) {
            d.insert(format!("cab.{}", s.name), p.value());
        }
        d.insert("eq.ON".into(), self.eq_on.value() as i32 as f32);
        for (p, s) in self.eq.iter().zip(&spec::EQ_KNOBS) {
            d.insert(format!("eq.{}", s.name), p.value());
        }
        for f in self.pre.iter().chain(&self.post) {
            d.insert(format!("{}.ON", f.spec.id), f.on.value() as i32 as f32);
            for (p, s) in f.knobs.iter().zip(f.spec.params) {
                d.insert(format!("{}.{}", f.spec.id, s.name), p.value());
            }
        }
        d
    }

    /// Every parameter with its id, in a stable order.
    fn all(&self) -> Vec<(String, ParamPtr, String)> {
        let mut v = Vec::new();
        for (p, s) in self.globals.iter().zip(&spec::GLOBALS) {
            v.push((format!("global.{}", s.name), p.as_ptr(), "Global".into()));
        }
        v.push(("global.STEREO".into(), self.stereo_input.as_ptr(), "Global".into()));
        for (p, s) in self.amp.iter().zip(&spec::AMP_KNOBS) {
            v.push((format!("amp.{}", s.name), p.as_ptr(), "Amp".into()));
        }
        v.push(("amp.CHANNEL".into(), self.channel.as_ptr(), "Amp".into()));
        v.push(("amp.BRIGHT".into(), self.bright.as_ptr(), "Amp".into()));
        v.push(("amp.DECAY".into(), self.decay.as_ptr(), "Amp".into()));
        v.push(("amp.ATTACK".into(), self.attack.as_ptr(), "Amp".into()));
        v.push(("amp.DYNAMIC".into(), self.dynamic.as_ptr(), "Amp".into()));
        v.push(("amp.STANDBY".into(), self.standby.as_ptr(), "Amp".into()));
        for (p, s) in self.oriole.iter().zip(&spec::ORIOLE_KNOBS) {
            v.push((format!("oriole.{}", s.name), p.as_ptr(), "Oriole-100".into()));
        }
        v.push(("oriole.HALF".into(), self.half_power.as_ptr(), "Oriole-100".into()));
        for (p, s) in self.myna.iter().zip(&spec::MYNA_KNOBS) {
            v.push((format!("myna.{}", s.name), p.as_ptr(), "Myna".into()));
        }
        v.push(("myna.BRIGHT".into(), self.myna_bright.as_ptr(), "Myna".into()));
        v.push(("myna.CRUNCH".into(), self.myna_crunch.as_ptr(), "Myna".into()));
        v.push(("myna.OD BRIGHT".into(), self.myna_od_bright.as_ptr(), "Myna".into()));
        for (p, s) in self.nightjar.iter().zip(&spec::NIGHTJAR_KNOBS) {
            v.push((format!("nightjar.{}", s.name), p.as_ptr(), "Nightjar".into()));
        }
        for (p, s) in self.silverbird.iter().zip(&spec::SILVERBIRD_KNOBS) {
            v.push((format!("silverbird.{}", s.name), p.as_ptr(), "Silverbird".into()));
        }
        for c in 0..3 {
            v.push((format!("silverbird.CH{} MODE", c + 1), self.sb_mode[c].as_ptr(), "Silverbird".into()));
            v.push((format!("silverbird.CH{} 50W", c + 1), self.sb_half[c].as_ptr(), "Silverbird".into()));
            v.push((format!("silverbird.CH{} TUBE", c + 1), self.sb_tube[c].as_ptr(), "Silverbird".into()));
        }
        v.push(("silverbird.EL34".into(), self.sb_el34.as_ptr(), "Silverbird".into()));
        v.push(("silverbird.SPONGY".into(), self.sb_spongy.as_ptr(), "Silverbird".into()));
        v.push(("silverbird.SOLO ON".into(), self.sb_solo.as_ptr(), "Silverbird".into()));
        for (p, s) in self.onyx.iter().zip(&spec::ONYX_KNOBS) {
            v.push((format!("onyx.{}", s.name), p.as_ptr(), "Onyx".into()));
        }
        for (p, (k, _)) in self.onyx_switches.iter().zip(&spec::ONYX_SWITCHES) {
            v.push((k.to_string(), p.as_ptr(), "Onyx".into()));
        }
        v.push(("onyx.EQ".into(), self.onyx_eq.as_ptr(), "Onyx".into()));
        for (p, s) in self.ibis.iter().zip(&spec::IBIS_KNOBS) {
            v.push((format!("ibis.{}", s.name), p.as_ptr(), "Ibis".into()));
        }
        for (p, (k, ..)) in self.ibis_selects.iter().zip(&spec::IBIS_SELECTS) {
            v.push((k.to_string(), p.as_ptr(), "Ibis".into()));
        }
        for (p, (k, _)) in self.ibis_switches.iter().zip(&spec::IBIS_SWITCHES) {
            v.push((k.to_string(), p.as_ptr(), "Ibis".into()));
        }
        for (p, s) in self.falcon.iter().zip(&spec::FALCON_KNOBS) {
            v.push((format!("falcon.{}", s.name), p.as_ptr(), "Falcon".into()));
        }
        for (p, (k, _)) in self.falcon_switches.iter().zip(&spec::FALCON_SWITCHES) {
            v.push((k.to_string(), p.as_ptr(), "Falcon".into()));
        }
        v.push(("cab.ON".into(), self.cab_on.as_ptr(), "Cab".into()));
        v.push(("cab.MODEL".into(), self.cab_model.as_ptr(), "Cab".into()));
        for (p, s) in self.cab.iter().zip(&spec::CAB_KNOBS) {
            v.push((format!("cab.{}", s.name), p.as_ptr(), "Cab".into()));
        }
        v.push(("eq.ON".into(), self.eq_on.as_ptr(), "EQ".into()));
        for (p, s) in self.eq.iter().zip(&spec::EQ_KNOBS) {
            v.push((format!("eq.{}", s.name), p.as_ptr(), "EQ".into()));
        }
        for f in self.pre.iter().chain(&self.post) {
            let group = title(f.spec.name);
            v.push((format!("{}.ON", f.spec.id), f.on.as_ptr(), group.clone()));
            for (p, s) in f.knobs.iter().zip(f.spec.params) {
                v.push((format!("{}.{}", f.spec.id, s.name), p.as_ptr(), group.clone()));
            }
        }
        v
    }

    /// Looks up a parameter by preset key.
    pub fn ptr(&self, key: &str) -> Option<ParamPtr> {
        self.all().into_iter().find(|(k, _, _)| k == key).map(|(_, p, _)| p)
    }
}

unsafe impl Params for TubeParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        // ids must be at most 32 bytes for the CLAP/VST3 wrappers; ours are well under that
        self.all()
    }

    fn serialize_fields(&self) -> BTreeMap<String, String> {
        let p = self.persisted.read().unwrap();
        let mut m = BTreeMap::new();
        m.insert("preset".into(), p.preset.clone());
        m.insert("ir_path".into(), p.ir_path.clone());
        m.insert("editor_size".into(), format!("{}x{}", p.editor_size.0, p.editor_size.1));
        m
    }

    fn deserialize_fields(&self, serialized: &BTreeMap<String, String>) {
        let mut p = self.persisted.write().unwrap();
        if let Some(v) = serialized.get("preset") {
            p.preset = v.clone();
        }
        if let Some(v) = serialized.get("ir_path") {
            p.ir_path = v.clone();
        }
        if let Some((w, h)) = serialized.get("editor_size").and_then(|v| v.split_once('x')) {
            if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                p.editor_size = (u32::max(w, EDITOR_MIN.0), u32::max(h, EDITOR_MIN.1));
            }
        }
    }
}
