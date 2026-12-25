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

/// The amp knobs on the ACOUSTIC channel (see `dsp::acoustic`).
pub const ACOUSTIC_KNOB_NAMES: [&str; 7] = ["BODY", "BASS", "MID", "TREBLE", "AIR", "RESO", "LEVEL"];
/// The acoustic channel's switches (see `dsp::acoustic`), as printed under their LEDs.
pub const ACOUSTIC_SWITCHES: [&str; 3] = ["DECAY", "ATTACK", "DYNAMIC"];

pub const CHANNELS: [&str; 27] = ["CLEAN (OLD)", "CRUNCH (OLD)", "LEAD (OLD)", "ACOUSTIC", "LEAD II (OLD)", "K-800 HIGH", "K-800 LOW", "ORIOLE-100 CLEAN", "ORIOLE-100 DIRTY", "MYNA NORMAL", "MYNA OVERDRIVE", "NIGHTJAR CLEAN", "NIGHTJAR CRUNCH", "NIGHTJAR LEAD", "SILVERBIRD CH1", "SILVERBIRD CH2", "SILVERBIRD CH3", "ONYX RHYTHM", "ONYX LEAD", "IBIS CH1", "IBIS CH2", "IBIS CH3", "IBIS CH4", "FALCON CH1", "FALCON CH2", "FALCON CH3", "FALCON CH4"];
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

/// The first ONYX's CLEAN, CRUNCH and LEAD (channels 0 to 2) are retired the same way: a state on one of them opens on the
/// new ONYX, as close as its controls come. CLEAN is RHYTHM, CRUNCH a mild LEAD, LEAD a full one, with GAIN spread over
/// VOLUME 1 and LEAD DRIVE. It is another amp, so the sound changes.
pub fn retire_onyx(st: &mut std::collections::HashMap<String, f32>) {
    let Some(ch) = st.get("amp.CHANNEL").map(|c| c.round() as i32).filter(|c| (0..=2).contains(c)) else { return };
    let a = std::array::from_fn(|i| st.get(&format!("amp.{}", AMP_KNOBS[i].name)).copied().unwrap_or(AMP_KNOBS[i].default));
    let (to, knobs, deep) = retired_onyx(ch, &a);
    for (i, v) in knobs {
        st.insert(format!("onyx.{}", ONYX_KNOBS[i].name), v);
    }
    let bright = st.get("amp.BRIGHT").copied().unwrap_or(0.0);
    st.insert("onyx.BRIGHT".into(), bright);
    st.insert("onyx.DEEP".into(), deep as i32 as f32);
    st.insert("amp.CHANNEL".into(), to as f32);
}

/// `retire_onyx`'s mapping: the old channel and its knobs (`AMP_KNOBS` order) to the new channel, its knobs and DEEP.
pub fn retired_onyx(ch: i32, a: &[f32; 7]) -> (i32, [(usize, f32); 8], bool) {
    let [gain, bass, middle, treble, presence, depth, master] = *a;
    let volume = match ch {
        0 => 0.30 + 0.40 * gain,
        1 => 0.65,
        _ => 0.72,
    };
    let drive = if ch == 1 { 0.15 + 0.40 * gain } else { 0.40 + 0.45 * gain };
    let bass = if ch == 0 { bass } else { 0.6 * bass };
    use onyx as o;
    let k = [(o::VOLUME, volume), (o::LEAD_DRIVE, drive), (o::LEAD_MASTER, 0.5), (o::BASS, bass), (o::MIDDLE, middle), (o::TREBLE, treble), (o::PRESENCE, presence), (o::MASTER, master)];
    (if ch == 0 { ONYX_RHYTHM } else { ONYX_LEAD }, k.map(|(i, v)| (i, v.clamp(0.0, 1.0))), depth > 0.6)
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

/// The ONYX head (see `dsp::amp_onyx`): its RHYTHM and LEAD channels, after the SILVERBIRD's.
pub const ONYX_RHYTHM: i32 = 17;
pub const ONYX_LEAD: i32 = 18;

/// Whether `channel` is one of the ONYX's (the first ONYX's are read as these, see `retire_onyx`).
pub fn is_onyx(channel: i32) -> bool {
    (0..=2).contains(&channel) || (ONYX_RHYTHM..=ONYX_LEAD).contains(&channel)
}

/// The IBIS head (see `dsp::amp_ibis`): its four channels, after the ONYX's.
pub const IBIS_CH1: i32 = 19;
pub const IBIS_CH3: i32 = 21;
pub const IBIS_CH4: i32 = 22;

/// Whether `channel` is one of the IBIS's.
pub fn is_ibis(channel: i32) -> bool {
    (IBIS_CH1..=IBIS_CH4).contains(&channel)
}

/// The FALCON head (see `dsp::amp_falcon`): its four channels, after the IBIS's.
pub const FALCON_CH1: i32 = 23;
pub const FALCON_CH2: i32 = 24;
pub const FALCON_CH3: i32 = 25;
pub const FALCON_CH4: i32 = 26;

/// Whether `channel` is one of the FALCON's.
pub fn is_falcon(channel: i32) -> bool {
    (FALCON_CH1..=FALCON_CH4).contains(&channel)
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
pub const HEAD_IBIS: usize = 7;
pub const HEAD_FALCON: usize = 8;
/// The order the HEAD dropdown lists the heads in.
pub const HEAD_ORDER: [usize; 9] = [HEAD_MYNA, HEAD_NIGHTJAR, HEAD_FALCON, HEAD_SILVERBIRD, HEAD_ONYX, HEAD_IBIS, HEAD_K800, HEAD_WREN, HEAD_ORIOLE];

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
    } else if is_ibis(channel) {
        HEAD_IBIS
    } else if is_falcon(channel) {
        HEAD_FALCON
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

/// The ONYX's own knobs (preset keys "onyx.<NAME>"): the front panel's, left to right, the rear panel's PRESENCE and REVERB,
/// then the graphic EQ's five faders. Its pulls are "onyx.BRIGHT" (VOLUME 1), "onyx.TREBLE SHIFT", "onyx.BASS SHIFT",
/// "onyx.DEEP" (MASTER) and "onyx.LEAD BRIGHT" (LEAD MASTER); LEAD DRIVE's pull is the channel. Its EQ toggle is "onyx.EQ"
/// (`onyx::EQ_AUTO` and on), its SIMUL / CLASS A switch "onyx.CLASS A"; its STANDBY is "amp.STANDBY".
pub const ONYX_KNOBS: [ParamSpec; 14] = [
    p("VOLUME 1", 0.7, ten),
    p("TREBLE", 0.6, ten),
    p("BASS", 0.3, ten),
    p("MIDDLE", 0.4, ten),
    p("MASTER", 0.45, ten),
    p("LEAD DRIVE", 0.6, ten),
    p("LEAD MASTER", 0.5, ten),
    p("PRESENCE", 0.4, ten),
    p("REVERB", 0.0, ten),
    p("EQ 80", 0.5, fmt_db),
    p("EQ 240", 0.5, fmt_db),
    p("EQ 750", 0.5, fmt_db),
    p("EQ 2200", 0.5, fmt_db),
    p("EQ 6600", 0.5, fmt_db),
];
/// `ONYX_KNOBS` indices, and the EQ toggle's positions.
pub mod onyx {
    pub const VOLUME: usize = 0;
    pub const TREBLE: usize = 1;
    pub const BASS: usize = 2;
    pub const MIDDLE: usize = 3;
    pub const MASTER: usize = 4;
    pub const LEAD_DRIVE: usize = 5;
    pub const LEAD_MASTER: usize = 6;
    pub const PRESENCE: usize = 7;
    pub const REVERB: usize = 8;
    /// The first of the EQ's five faders.
    pub const EQ: usize = 9;
    /// AUTO: the EQ is in on LEAD only.
    pub const EQ_AUTO: i32 = 0;
    pub const EQ_IN: i32 = 2;
}
/// The EQ toggle's positions, top to bottom.
pub const ONYX_EQ: [&str; 3] = ["AUTO", "OUT", "IN"];
/// The ONYX's switches as (preset key, parameter name), in `AmpState` order: the pulls, then SIMUL / CLASS A.
pub const ONYX_SWITCHES: [(&str, &str); 6] =
    [("onyx.BRIGHT", "Onyx Bright"), ("onyx.TREBLE SHIFT", "Onyx Treble Shift"), ("onyx.BASS SHIFT", "Onyx Bass Shift"), ("onyx.DEEP", "Onyx Deep"), ("onyx.LEAD BRIGHT", "Onyx Lead Bright"), ("onyx.CLASS A", "Onyx Class A")];

/// The IBIS's own knobs (preset keys "ibis.<NAME>"): each pair of channels' in turn. Channels 1 and 2 share the first tone
/// section, 3 and 4 the second; MASTER is over all four, PRESENCE (on the rear panel) over 3 and 4. Its STANDBY is "amp.STANDBY".
pub const IBIS_KNOBS: [ParamSpec; 16] = [
    p("GAIN 1", 0.4, ten),
    p("GAIN 2", 0.5, ten),
    p("BASS 1-2", 0.5, ten),
    p("MIDDLE 1-2", 0.5, ten),
    p("TREBLE 1-2", 0.55, ten),
    p("VOLUME 1", 0.5, ten),
    p("VOLUME 2", 0.5, ten),
    p("MASTER", 0.5, ten),
    p("GAIN 3", 0.5, ten),
    p("GAIN 4", 0.55, ten),
    p("BASS 3-4", 0.5, ten),
    p("MIDDLE 3-4", 0.55, ten),
    p("TREBLE 3-4", 0.55, ten),
    p("VOLUME 3", 0.5, ten),
    p("VOLUME 4", 0.5, ten),
    p("PRESENCE", 0.5, ten),
];
/// `IBIS_KNOBS` layout: each pair's GAIN, tone and VOLUME knobs from `ROW` * the pair (channels 1 and 2, or 3 and 4), then MASTER
/// and PRESENCE; and `IBIS_SWITCHES` and `IBIS_SELECTS` indices.
pub mod ibis {
    pub const ROW: usize = 8;
    /// The pair's first channel's; its second's is the next one.
    pub const GAIN: usize = 0;
    pub const BASS: usize = 2;
    pub const MIDDLE: usize = 3;
    pub const TREBLE: usize = 4;
    pub const VOLUME: usize = 5;
    pub const MASTER: usize = 7;
    pub const PRESENCE: usize = 15;
    pub const SCOOP: usize = 0;
    pub const SHIFT: usize = 1;
    /// Channel 3's; channel 4's follows.
    pub const MODERN: usize = 2;
    pub const DEPTH: usize = 4;
    pub const BOOST: usize = 5;
    pub const PRE_EQ: usize = 0;
    /// Channel 2's; channel 3's and 4's follow.
    pub const BRIGHT: usize = 1;
    /// Channel 3's gain mode; channel 4's follows.
    pub const MODE: usize = 4;
}
/// The IBIS's two-way switches as (preset key, parameter name).
pub const IBIS_SWITCHES: [(&str, &str); 6] =
    [("ibis.SCOOP 1", "Ibis Scoop 1"), ("ibis.SHIFT", "Ibis Shift"), ("ibis.MODERN 3", "Ibis Modern 3"), ("ibis.MODERN 4", "Ibis Modern 4"), ("ibis.DEPTH", "Ibis Depth"), ("ibis.BOOST", "Ibis Boost")];
/// Its three-way ones as (preset key, parameter name, positions, default): the slides left to right, the gain modes top to bottom.
pub const IBIS_SELECTS: [(&str, &str, [&str; 3], i32); 6] = [
    ("ibis.PRE EQ", "Ibis Pre EQ", ["OFF", "HALF", "FULL"], 0),
    ("ibis.BRIGHT", "Ibis Bright 2", ["OFF", "HALF", "FULL"], 0),
    ("ibis.BRIGHT 3", "Ibis Bright 3", ["OFF", "HALF", "FULL"], 0),
    ("ibis.BRIGHT 4", "Ibis Bright 4", ["OFF", "HALF", "FULL"], 0),
    ("ibis.MODE 3", "Ibis Mode 3", ["HOT", "MIDDLE", "PLEXI"], 1),
    ("ibis.MODE 4", "Ibis Mode 4", ["HOT", "MIDDLE", "80S"], 1),
];

/// The FALCON's own knobs (preset keys "falcon.<NAME>"): each channel's five in turn, then the master section's. Its STANDBY is
/// "amp.STANDBY".
pub const FALCON_KNOBS: [ParamSpec; 24] = [
    p("GAIN 1", 0.45, ten),
    p("VOLUME 1", 0.5, ten),
    p("TREBLE 1", 0.5, ten),
    p("MIDDLE 1", 0.5, ten),
    p("BASS 1", 0.5, ten),
    p("GAIN 2", 0.5, ten),
    p("VOLUME 2", 0.5, ten),
    p("TREBLE 2", 0.5, ten),
    p("MIDDLE 2", 0.5, ten),
    p("BASS 2", 0.5, ten),
    p("GAIN 3", 0.5, ten),
    p("VOLUME 3", 0.5, ten),
    p("TREBLE 3", 0.5, ten),
    p("MIDDLE 3", 0.5, ten),
    p("BASS 3", 0.5, ten),
    p("GAIN 4", 0.5, ten),
    p("VOLUME 4", 0.5, ten),
    p("TREBLE 4", 0.5, ten),
    p("MIDDLE 4", 0.5, ten),
    p("BASS 4", 0.5, ten),
    p("MASTER", 0.5, ten),
    p("MIX", 0.5, ten),
    p("PRESENCE", 0.5, ten),
    p("DEEP", 0.4, ten),
];
/// `FALCON_KNOBS` layout: a channel's knobs from `ROW` * the channel (0 to 3), then the master section; and `FALCON_SWITCHES` indices.
pub mod falcon {
    pub const ROW: usize = 5;
    pub const GAIN: usize = 0;
    pub const VOLUME: usize = 1;
    pub const TREBLE: usize = 2;
    pub const MIDDLE: usize = 3;
    pub const BASS: usize = 4;
    pub const MASTER: usize = 20;
    pub const MIX: usize = 21;
    pub const PRESENCE: usize = 22;
    pub const DEEP: usize = 23;
    /// Channel 1's; channel 2's follows.
    pub const BRIGHT: usize = 0;
    /// Brings MIX in as a second master volume, over the first.
    pub const SEND_2: usize = 2;
    pub const MUTE: usize = 3;
}
/// The FALCON's switches as (preset key, parameter name).
pub const FALCON_SWITCHES: [(&str, &str); 4] = [("falcon.BRIGHT 1", "Falcon Bright 1"), ("falcon.BRIGHT 2", "Falcon Bright 2"), ("falcon.SEND 2", "Falcon Send 2"), ("falcon.MUTE", "Falcon Mute")];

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_onyx_moves_to_the_new_one() {
        for (ch, to) in [(0, ONYX_RHYTHM), (1, ONYX_LEAD), (2, ONYX_LEAD)] {
            let mut st: std::collections::HashMap<String, f32> =
                [("amp.CHANNEL", ch as f32), ("amp.GAIN", 0.5), ("amp.BASS", 0.5), ("amp.MASTER", 0.7), ("amp.BRIGHT", 1.0), ("cab.MODEL", 1.0)].map(|(k, v)| (k.to_string(), v)).into();
            retire_onyx(&mut st);
            assert_eq!(st["amp.CHANNEL"], to as f32);
            assert_eq!(st["onyx.MASTER"], 0.7);
            assert_eq!(st["onyx.BRIGHT"], 1.0);
            assert_eq!(st["cab.MODEL"], 1.0);
            // a live state takes the same road
            let mut a = crate::dsp::state::AmpState { channel: ch as u8, gain: 0.5, bass: 0.5, middle: 0.6, treble: 0.6, presence: 0.5, depth: 0.4, master: 0.7, bright: true, ..Default::default() };
            a.retire_onyx();
            assert_eq!(a.channel as i32, to);
            for i in [onyx::VOLUME, onyx::LEAD_DRIVE, onyx::LEAD_MASTER, onyx::BASS, onyx::MIDDLE, onyx::TREBLE, onyx::PRESENCE, onyx::MASTER] {
                assert_eq!(a.onyx[i], st[&format!("onyx.{}", ONYX_KNOBS[i].name)], "{}", ONYX_KNOBS[i].name);
            }
            assert!(a.onyx_switches[0] && !a.onyx_switches[3]);
            // and is left alone from then on
            let once = st.clone();
            retire_onyx(&mut st);
            assert_eq!(st, once);
        }
    }
}
