//! Static description of every control: ids, names, defaults and value formatting.
//! Shared by the plugin parameters, the presets and the UI.

/// Value formatter for a normalised 0..1 knob.
pub type Fmt = fn(f32) -> String;

pub struct ParamSpec {
    pub name: &'static str,
    pub default: f32,
    pub fmt: Fmt,
}

const fn p(name: &'static str, default: f32, fmt: Fmt) -> ParamSpec {
    ParamSpec { name, default, fmt }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Runs at the base rate before the amp (compressor).
    Mono,
    /// Runs inside the amp's 4x oversampled region (drives, fuzz).
    Oversampled,
    /// Stereo, after the cab.
    Stereo,
}

pub struct EffectSpec {
    pub id: &'static str,
    pub name: &'static str,
    /// Category caption under the pedal on the pedalboard pages.
    pub caption: &'static str,
    /// Double-width enclosure in the UI.
    pub wide: bool,
    pub has_tap: bool,
    pub slot: Slot,
    pub params: &'static [ParamSpec],
}

// ------------------------------------------------------------------ formatting helpers

pub fn log(v: f64, lo: f64, hi: f64) -> f64 {
    lo * (hi / lo).powf(v)
}
pub fn fmt_ms(ms: f64) -> String {
    if ms >= 1000.0 { format!("{:.2} s", ms / 1000.0) } else { format!("{:.0} ms", ms) }
}
pub fn fmt_hz(hz: f64) -> String {
    if hz >= 1000.0 { format!("{:.1} kHz", hz / 1000.0) } else { format!("{:.0} Hz", hz) }
}
pub fn ten(v: f32) -> String {
    format!("{:.1}", v * 10.0)
}
pub fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

pub fn delay_time_ms(v: f32) -> f64 {
    log(v as f64, 30.0, 1800.0)
}
pub fn doubler_delay_ms(v: f32) -> f64 {
    log(v as f64, 6.0, 45.0)
}
pub fn reverb_decay_s(v: f32) -> f64 {
    log(v as f64, 0.4, 25.0)
}

// ------------------------------------------------------------------ global / amp / cab

pub const GLOBALS: [ParamSpec; 3] = [
    p("INPUT", 0.5, |v| {
        let db = -12.0 + 24.0 * v;
        format!("{}{:.1} dB", if db >= 0.0 { "+" } else { "" }, db)
    }),
    p("GATE", 0.25, |v| if v < 0.01 { "OFF".into() } else { format!("{:.0} dB", -80.0 + 50.0 * v) }),
    p("OUTPUT", 0.6, |v| format!("{:.1} dB", -40.0 + 46.0 * v)),
];

pub const AMP_KNOBS: [ParamSpec; 7] = [
    p("GAIN", 0.6, ten),
    p("BASS", 0.5, ten),
    p("MIDDLE", 0.6, ten),
    p("TREBLE", 0.6, ten),
    p("PRESENCE", 0.5, ten),
    p("DEPTH", 0.4, ten),
    p("MASTER", 0.5, ten),
];

/// Faceplate labels for the amp knobs (the head is narrow at small window sizes).
pub const AMP_KNOB_NAMES_SHORT: [&str; 7] = ["GAIN", "BASS", "MID", "TREBLE", "PRESENCE", "DEPTH", "MASTER"];
/// The same knobs on the ACOUSTIC channel (see `dsp::acoustic`).
pub const ACOUSTIC_KNOB_NAMES: [&str; 7] = ["BODY", "BASS", "MID", "TREBLE", "AIR", "RESO", "LEVEL"];
/// The acoustic channel's switches (see `dsp::acoustic`), as printed under their LEDs.
pub const ACOUSTIC_SWITCHES: [&str; 3] = ["DECAY", "ATTACK", "DYNAMIC"];

pub const CHANNELS: [&str; 17] = ["CLEAN", "CRUNCH", "LEAD", "ACOUSTIC", "LEAD II (OLD)", "K-800 HIGH", "K-800 LOW", "ORIOLE-100 CLEAN", "ORIOLE-100 DIRTY", "MYNA NORMAL", "MYNA OVERDRIVE", "NIGHTJAR CLEAN", "NIGHTJAR CRUNCH", "NIGHTJAR LEAD", "SILVERBIRD CH1", "SILVERBIRD CH2", "SILVERBIRD CH3"];
/// The highest channel number.
pub const LAST_CHANNEL: i32 = CHANNELS.len() as i32 - 1;
/// Index of the ACOUSTIC channel.
pub const ACOUSTIC: i32 = 3;
/// Index of the LEAD II channel (the circuit-level high-gain preamp, see `dsp::amp_hg`). It comes
/// after ACOUSTIC so saved presets keep their channel numbers.
pub const HIGAIN: i32 = 4;

/// LEAD II is retired into the MYNA, whose OVERDRIVE channel is the same circuit: a state on channel 4 (an old preset,
/// a saved session, a host's automation) becomes MYNA OVERDRIVE with the ONYX knobs it used. GAIN, BASS, MIDDLE, TREBLE,
/// PRESENCE and DEPTH carry straight over; LEAD II's MASTER becomes OVERDRIVE VOLUME (the same taper, with the MYNA's
/// MASTER at 7.5, where it is 0 dB); BRIGHT becomes OVERDRIVE BRIGHT. The sound is unchanged.
pub fn retire_lead_ii(st: &mut std::collections::HashMap<String, f32>) {
    if st.get("amp.CHANNEL").map(|c| c.round() as i32) != Some(HIGAIN) {
        return;
    }
    let amp = |st: &std::collections::HashMap<String, f32>, i: usize| st.get(&format!("amp.{}", AMP_KNOBS[i].name)).copied().unwrap_or(AMP_KNOBS[i].default);
    let moves = [(0, myna::OVERDRIVE_GAIN), (1, myna::BASS), (2, myna::MIDDLE), (3, myna::TREBLE), (4, myna::PRESENCE), (5, myna::DEPTH), (6, myna::OVERDRIVE_VOLUME)];
    for (a, m) in moves {
        let v = amp(st, a);
        st.insert(format!("myna.{}", MYNA_KNOBS[m].name), v);
    }
    st.insert(format!("myna.{}", MYNA_KNOBS[myna::MASTER].name), 0.75);
    let bright = st.get("amp.BRIGHT").copied().unwrap_or(0.0);
    st.insert("myna.OD BRIGHT".into(), bright);
    st.insert("amp.CHANNEL".into(), MYNA_OVERDRIVE as f32);
}
/// The KESTREL K-800 head (see `dsp::amp_k800`), a second amp on the amp page. Its HIGH and LOW
/// input jacks are its channels; they come after the Onyx head's so saved presets keep theirs.
pub const K800_HIGH: i32 = 5;
pub const K800_LOW: i32 = 6;

/// Whether `channel` is one of the KESTREL K-800's.
pub fn is_k800(channel: i32) -> bool {
    (K800_HIGH..=K800_LOW).contains(&channel)
}

/// The ORIOLE head (see `dsp::amp_oriole`): its CLEAN and DIRTY channels, after the K-800's.
pub const ORIOLE_CLEAN: i32 = 7;
pub const ORIOLE_DIRTY: i32 = 8;

/// Whether `channel` is one of the ORIOLE's.
pub fn is_oriole(channel: i32) -> bool {
    (ORIOLE_CLEAN..=ORIOLE_DIRTY).contains(&channel)
}

/// The MYNA head (see `dsp::amp_myna`): its NORMAL and OVERDRIVE channels, after the ORIOLE's.
pub const MYNA_NORMAL: i32 = 9;
pub const MYNA_OVERDRIVE: i32 = 10;

/// Whether `channel` is one of the MYNA's.
pub fn is_myna(channel: i32) -> bool {
    (MYNA_NORMAL..=MYNA_OVERDRIVE).contains(&channel)
}

/// The NIGHTJAR head (see `dsp::amp_nightjar`): its three channels, after the MYNA's.
pub const NIGHTJAR_CLEAN: i32 = 11;
pub const NIGHTJAR_CRUNCH: i32 = 12;
pub const NIGHTJAR_LEAD: i32 = 13;

/// Whether `channel` is one of the NIGHTJAR's.
pub fn is_nightjar(channel: i32) -> bool {
    (NIGHTJAR_CLEAN..=NIGHTJAR_LEAD).contains(&channel)
}

/// The SILVERBIRD head (see `dsp::amp_silverbird`): its three channels, after the NIGHTJAR's.
pub const SILVERBIRD_CH1: i32 = 14;
pub const SILVERBIRD_CH2: i32 = 15;
pub const SILVERBIRD_CH3: i32 = 16;

/// Whether `channel` is one of the SILVERBIRD's.
pub fn is_silverbird(channel: i32) -> bool {
    (SILVERBIRD_CH1..=SILVERBIRD_CH3).contains(&channel)
}

/// The amp page's heads (ids; the HEAD dropdown lists them in `HEAD_ORDER`).
pub const HEAD_ONYX: usize = 0;
pub const HEAD_K800: usize = 1;
/// The WREN acoustic head: the ACOUSTIC channel, split out of the Onyx head into a head of its own.
pub const HEAD_WREN: usize = 2;
pub const HEAD_ORIOLE: usize = 3;
pub const HEAD_MYNA: usize = 4;
pub const HEAD_NIGHTJAR: usize = 5;
pub const HEAD_SILVERBIRD: usize = 6;
/// The order the HEAD dropdown lists the heads in.
pub const HEAD_ORDER: [usize; 7] = [HEAD_MYNA, HEAD_NIGHTJAR, HEAD_SILVERBIRD, HEAD_ONYX, HEAD_K800, HEAD_WREN, HEAD_ORIOLE];

/// The head that plays `channel`.
pub fn head_of(channel: i32) -> usize {
    if is_k800(channel) {
        HEAD_K800
    } else if is_oriole(channel) {
        HEAD_ORIOLE
    } else if is_myna(channel) {
        HEAD_MYNA
    } else if is_nightjar(channel) {
        HEAD_NIGHTJAR
    } else if is_silverbird(channel) {
        HEAD_SILVERBIRD
    } else if channel == ACOUSTIC {
        HEAD_WREN
    } else {
        HEAD_ONYX
    }
}

/// The K-800's faceplate knobs, left to right, as `AMP_KNOBS` indices with their labels. It has no
/// DEPTH; its PREAMP is the GAIN knob.
pub const K800_KNOBS: [(usize, &str); 6] = [(4, "PRESENCE"), (1, "BASS"), (2, "MIDDLE"), (3, "TREBLE"), (6, "MASTER"), (0, "PREAMP")];

/// The ORIOLE's own knobs (preset keys "oriole.<NAME>"): each channel has its own set, and
/// ATTENUATOR and REVERB act on both. They are separate from `AMP_KNOBS`, which the other heads
/// share, because the real head keeps both channels' settings at once.
pub const ORIOLE_KNOBS: [ParamSpec; 10] = [
    p("CLEAN VOLUME", 0.5, ten),
    p("CLEAN TREBLE", 0.6, ten),
    p("CLEAN BASS", 0.5, ten),
    p("GAIN", 0.5, ten),
    p("BASS", 0.5, ten),
    p("MIDDLE", 0.6, ten),
    p("TREBLE", 0.55, ten),
    p("VOLUME", 0.5, ten),
    p("ATTENUATOR", 0.75, ten),
    p("REVERB", 0.25, ten),
];
/// `ORIOLE_KNOBS` indices.
pub mod oriole {
    pub const CLEAN_VOLUME: usize = 0;
    pub const CLEAN_TREBLE: usize = 1;
    pub const CLEAN_BASS: usize = 2;
    pub const GAIN: usize = 3;
    pub const BASS: usize = 4;
    pub const MIDDLE: usize = 5;
    pub const TREBLE: usize = 6;
    pub const VOLUME: usize = 7;
    pub const ATTENUATOR: usize = 8;
    pub const REVERB: usize = 9;
}

/// The MYNA's own knobs (preset keys "myna.<NAME>"): each channel's GAIN and VOLUME, the shared tone stack, the power
/// amp's PRESENCE and DEPTH, and a MASTER for both channels. Separate from `AMP_KNOBS` for the same reason as the
/// ORIOLE's: the real head keeps both channels' settings at once. Its BRIGHT and CRUNCH switches are "myna.BRIGHT" and
/// "myna.CRUNCH"; its STANDBY is "amp.STANDBY".
pub const MYNA_KNOBS: [ParamSpec; 10] = [
    p("NORMAL GAIN", 0.35, ten),
    p("NORMAL VOLUME", 0.55, ten),
    p("OVERDRIVE GAIN", 0.6, ten),
    p("OVERDRIVE VOLUME", 0.5, ten),
    p("BASS", 0.5, ten),
    p("MIDDLE", 0.55, ten),
    p("TREBLE", 0.6, ten),
    p("PRESENCE", 0.5, ten),
    p("DEPTH", 0.4, ten),
    p("MASTER", 0.75, ten),
];
/// `MYNA_KNOBS` indices.
pub mod myna {
    pub const NORMAL_GAIN: usize = 0;
    pub const NORMAL_VOLUME: usize = 1;
    pub const OVERDRIVE_GAIN: usize = 2;
    pub const OVERDRIVE_VOLUME: usize = 3;
    pub const BASS: usize = 4;
    pub const MIDDLE: usize = 5;
    pub const TREBLE: usize = 6;
    pub const PRESENCE: usize = 7;
    pub const DEPTH: usize = 8;
    pub const MASTER: usize = 9;
}

/// The NIGHTJAR's own knobs (preset keys "nightjar.<NAME>"): like the 5150III 100W it is modelled on, each of its three
/// channels has its own GAIN, LOW, MID, HIGH, VOLUME and PRESENCE, and nothing is shared (no master, no resonance). Six
/// per channel, channel 1 first (`nightjar::idx`). Its STANDBY is "amp.STANDBY".
pub const NIGHTJAR_KNOBS: [ParamSpec; 18] = [
    p("CH1 GAIN", 0.4, ten),
    p("CH1 LOW", 0.5, ten),
    p("CH1 MID", 0.5, ten),
    p("CH1 HIGH", 0.6, ten),
    p("CH1 VOLUME", 0.5, ten),
    p("CH1 PRESENCE", 0.5, ten),
    p("CH2 GAIN", 0.55, ten),
    p("CH2 LOW", 0.55, ten),
    p("CH2 MID", 0.5, ten),
    p("CH2 HIGH", 0.55, ten),
    p("CH2 VOLUME", 0.5, ten),
    p("CH2 PRESENCE", 0.5, ten),
    p("CH3 GAIN", 0.6, ten),
    p("CH3 LOW", 0.5, ten),
    p("CH3 MID", 0.5, ten),
    p("CH3 HIGH", 0.55, ten),
    p("CH3 VOLUME", 0.5, ten),
    p("CH3 PRESENCE", 0.5, ten),
];
/// `NIGHTJAR_KNOBS` layout: knob `k` of channel `ch` (0..3) is `idx(ch, k)`.
pub mod nightjar {
    pub const GAIN: usize = 0;
    pub const LOW: usize = 1;
    pub const MID: usize = 2;
    pub const HIGH: usize = 3;
    pub const VOLUME: usize = 4;
    pub const PRESENCE: usize = 5;
    /// Knobs per channel.
    pub const PER: usize = 6;
    pub const fn idx(ch: usize, k: usize) -> usize {
        ch * PER + k
    }
}

/// The SILVERBIRD's own knobs (preset keys "silverbird.<NAME>"): like the three-channel Dual Rectifier it is modelled on,
/// each channel has its own GAIN, TREBLE, MID, BASS, PRESENCE and MASTER (channel 1 first, `silverbird::idx`), and OUTPUT
/// and SOLO set the whole head's level. Its switches are "silverbird.CH<n> MODE" (`SILVERBIRD_MODES`), "CH<n> 50W",
/// "CH<n> TUBE" (rectifier), "EL34", "SPONGY" and "SOLO ON"; its STANDBY is "amp.STANDBY".
pub const SILVERBIRD_KNOBS: [ParamSpec; 20] = [
    p("CH1 GAIN", 0.45, ten),
    p("CH1 TREBLE", 0.55, ten),
    p("CH1 MID", 0.4, ten),
    p("CH1 BASS", 0.5, ten),
    p("CH1 PRESENCE", 0.55, ten),
    p("CH1 MASTER", 0.55, ten),
    p("CH2 GAIN", 0.5, ten),
    p("CH2 TREBLE", 0.5, ten),
    p("CH2 MID", 0.5, ten),
    p("CH2 BASS", 0.5, ten),
    p("CH2 PRESENCE", 0.45, ten),
    p("CH2 MASTER", 0.5, ten),
    p("CH3 GAIN", 0.5, ten),
    p("CH3 TREBLE", 0.55, ten),
    p("CH3 MID", 0.4, ten),
    p("CH3 BASS", 0.5, ten),
    p("CH3 PRESENCE", 0.5, ten),
    p("CH3 MASTER", 0.45, ten),
    p("OUTPUT", 0.5, ten),
    p("SOLO", 0.35, ten),
];
/// `SILVERBIRD_KNOBS` layout: knob `k` of channel `ch` (0..3) is `idx(ch, k)`, then OUTPUT and SOLO.
pub mod silverbird {
    pub const GAIN: usize = 0;
    pub const TREBLE: usize = 1;
    pub const MID: usize = 2;
    pub const BASS: usize = 3;
    pub const PRESENCE: usize = 4;
    pub const MASTER: usize = 5;
    /// Knobs per channel.
    pub const PER: usize = 6;
    pub const OUTPUT: usize = 18;
    pub const SOLO: usize = 19;
    pub const fn idx(ch: usize, k: usize) -> usize {
        ch * PER + k
    }
}
/// Each SILVERBIRD channel's modes, top to bottom of its toggle, and the one it starts on.
pub const SILVERBIRD_MODES: [&[&str]; 3] = [&["CLEAN", "PUSHED"], &["RAW", "VINTAGE", "MODERN"], &["RAW", "VINTAGE", "MODERN"]];
pub const SILVERBIRD_MODE_DEFAULT: [i32; 3] = [0, 1, 2];

pub const CAB_KNOBS: [ParamSpec; 4] = [
    p("MIC POS", 0.3, |v| (if v < 0.15 { "CAP" } else if v < 0.6 { "CAP EDGE" } else { "CONE" }).into()),
    p("DISTANCE", 0.15, |v| format!("{:.0} cm", 1.0 + v * 30.0)),
    p("LOW CUT", 0.15, |v| fmt_hz(20.0 * 15f64.powf(v as f64))),
    p("HIGH CUT", 0.8, |v| if v > 0.98 { "OFF".into() } else { fmt_hz(3000.0 * (20000.0f64 / 3000.0).powf(v as f64)) }),
];

pub const CAB_MODELS: [&str; 4] = ["4x12 V30", "2x12 ALNICO", "1x12 OPEN", "USER IR"];

// ------------------------------------------------------------------ graphic EQ (after the cab)

/// Number of EQ bands; `EQ_KNOBS` has one more slider, LEVEL.
pub const EQ_BANDS: usize = 9;
/// Centre frequencies, one octave apart.
pub const EQ_FREQS: [f64; EQ_BANDS] = [63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// Slider travel in each direction.
pub const EQ_RANGE_DB: f64 = 12.0;

/// Slider value (0..1, centre = flat) to dB.
pub fn eq_db(v: f32) -> f64 {
    (v as f64 * 2.0 - 1.0) * EQ_RANGE_DB
}
pub fn fmt_db(v: f32) -> String {
    let d = eq_db(v);
    if d.abs() < 0.05 { "0.0 dB".into() } else { format!("{:+.1} dB", d) }
}

pub const EQ_KNOBS: [ParamSpec; EQ_BANDS + 1] = [
    p("63", 0.5, fmt_db),
    p("125", 0.5, fmt_db),
    p("250", 0.5, fmt_db),
    p("500", 0.5, fmt_db),
    p("1K", 0.5, fmt_db),
    p("2K", 0.5, fmt_db),
    p("4K", 0.5, fmt_db),
    p("8K", 0.5, fmt_db),
    p("16K", 0.5, fmt_db),
    p("LEVEL", 0.5, fmt_db),
];

// ------------------------------------------------------------------ effects

pub const PRE: [EffectSpec; 4] = [
    EffectSpec {
        id: "comp", name: "SQUEEZE", caption: "COMPRESSOR", wide: false, has_tap: false, slot: Slot::Mono,
        params: &[p("SUSTAIN", 0.5, ten), p("ATTACK", 0.35, ten), p("LEVEL", 0.5, ten), p("BLEND", 1.0, pct)],
    },
    EffectSpec {
        id: "od", name: "GREEN DRIVE", caption: "OVERDRIVE", wide: false, has_tap: false, slot: Slot::Oversampled,
        params: &[p("DRIVE", 0.35, ten), p("TONE", 0.5, ten), p("LEVEL", 0.6, ten)],
    },
    EffectSpec {
        id: "dist", name: "RODENT", caption: "DISTORTION", wide: false, has_tap: false, slot: Slot::Oversampled,
        params: &[p("DIST", 0.5, ten), p("FILTER", 0.45, ten), p("VOLUME", 0.5, ten)],
    },
    EffectSpec {
        id: "fuzz", name: "MUFFLER", caption: "FUZZ", wide: false, has_tap: false, slot: Slot::Oversampled,
        params: &[p("SUSTAIN", 0.6, ten), p("TONE", 0.5, ten), p("VOLUME", 0.5, ten)],
    },
];

pub const POST: [EffectSpec; 5] = [
    EffectSpec {
        id: "doubler", name: "DOUBLER", caption: "DOUBLER", wide: false, has_tap: false, slot: Slot::Stereo,
        params: &[
            p("AMOUNT", 0.5, pct),
            p("DELAY", 0.35, |v| format!("{:.0} ms", doubler_delay_ms(v))),
            p("WIDTH", 1.0, pct),
            p("MIX", 0.85, pct),
        ],
    },
    EffectSpec {
        id: "chorus", name: "TRI CHORUS", caption: "CHORUS", wide: false, has_tap: false, slot: Slot::Stereo,
        params: &[p("RATE", 0.3, |v| format!("{:.2} Hz", log(v as f64, 0.08, 6.0))), p("DEPTH", 0.5, ten), p("MIX", 0.5, pct)],
    },
    EffectSpec {
        id: "phaser", name: "PHASE 6", caption: "PHASER", wide: false, has_tap: false, slot: Slot::Stereo,
        params: &[
            p("RATE", 0.25, |v| format!("{:.2} Hz", log(v as f64, 0.05, 8.0))),
            p("DEPTH", 0.75, ten),
            p("RESO", 0.4, ten),
            p("MIX", 0.5, pct),
        ],
    },
    EffectSpec {
        id: "delay", name: "TAPE ECHO", caption: "DELAY", wide: true, has_tap: true, slot: Slot::Stereo,
        params: &[
            p("TIME", 0.6, |v| fmt_ms(delay_time_ms(v))),
            p("FEEDBACK", 0.38, pct),
            p("MIX", 0.3, pct),
            p("TONE", 0.55, ten),
            p("MOD", 0.3, ten),
            p("SPREAD", 0.6, pct),
            p("DUCK", 0.0, ten),
            p("DIFFUSE", 0.4, ten),
        ],
    },
    EffectSpec {
        id: "reverb", name: "CATHEDRAL", caption: "REVERB", wide: true, has_tap: false, slot: Slot::Stereo,
        params: &[
            p("DECAY", 0.45, |v| format!("{:.1} s", reverb_decay_s(v))),
            p("PREDELAY", 0.15, |v| format!("{:.0} ms", v * 200.0)),
            p("SIZE", 0.6, ten),
            p("TONE", 0.5, ten),
            p("MOD", 0.4, ten),
            p("SHIMMER", 0.0, pct),
            p("MIX", 0.3, pct),
        ],
    },
];

/// Most knobs any effect has.
pub const MAX_FX_PARAMS: usize = 8;
