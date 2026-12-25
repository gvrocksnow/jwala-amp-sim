//! Factory presets and user presets. User presets are JSON key→value maps in
//! `%AppData%\Jwala\presets\`, the same files the C# version wrote.

use std::collections::HashMap;
use std::path::PathBuf;

pub type State = HashMap<String, f32>;

/// Factory presets: partial states; unspecified values use defaults, effects off.
pub const FACTORY: [(&str, &str); 41] = [
    ("Init", "amp.CHANNEL=17 onyx.VOLUME 1=0.5 onyx.TREBLE=0.6 onyx.BASS=0.4 onyx.MIDDLE=0.5 onyx.MASTER=0.5"),
    ("Glass Clean", "amp.CHANNEL=17 onyx.VOLUME 1=0.42 onyx.BRIGHT=1 onyx.TREBLE=0.6 onyx.BASS=0.5 onyx.MIDDLE=0.45 onyx.MASTER=0.55 onyx.PRESENCE=0.45 cab.MODEL=1 chorus.MIX=0.35 chorus.ON=1 comp.ON=1 comp.SUSTAIN=0.45 delay.MIX=0.22 delay.ON=1 delay.TIME=0.62 reverb.ON=1 reverb.SHIMMER=0.595"),
    ("Ambient Shimmer", "amp.CHANNEL=17 onyx.VOLUME 1=0.4 onyx.TREBLE=0.6 onyx.BASS=0.6 onyx.MIDDLE=0.4 onyx.MASTER=0.65 onyx.PRESENCE=0.25 cab.MIC POS=0.731 cab.MODEL=1 comp.ON=1 delay.FEEDBACK=0.55 delay.MIX=0.35 delay.MOD=0.45 delay.SPREAD=1 delay.TIME=0.754 reverb.DECAY=0.51 reverb.MIX=0.55 reverb.ON=1 reverb.PREDELAY=0.3 reverb.SHIMMER=0.563 reverb.SIZE=0.9"),
    ("Classic Crunch", "amp.CHANNEL=18 onyx.VOLUME 1=0.6 onyx.LEAD DRIVE=0.3 onyx.LEAD MASTER=0.5 onyx.TREBLE=0.6 onyx.BASS=0.35 onyx.MIDDLE=0.65 onyx.MASTER=0.5 onyx.PRESENCE=0.45 doubler.AMOUNT=0.4 doubler.ON=1 reverb.DECAY=0.3 reverb.MIX=0.18 reverb.ON=1"),
    ("Blues Lead", "amp.CHANNEL=18 onyx.VOLUME 1=0.65 onyx.LEAD DRIVE=0.35 onyx.LEAD MASTER=0.5 onyx.TREBLE=0.5 onyx.BASS=0.4 onyx.MIDDLE=0.7 onyx.MASTER=0.5 onyx.CLASS A=1 cab.MODEL=2 delay.FEEDBACK=0.25 delay.MIX=0.18 delay.ON=1 delay.TIME=0.5 od.DRIVE=0.5 od.LEVEL=0.55 od.ON=1 reverb.MIX=0.22 reverb.ON=1"),
    ("K-800 Crunch", "amp.BASS=0.5 amp.CHANNEL=5 amp.GAIN=0.55 amp.MASTER=0.55 amp.MIDDLE=0.65 amp.PRESENCE=0.45 amp.TREBLE=0.55 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1"),
    ("K-800 Boosted Lead", "amp.BASS=0.45 amp.CHANNEL=5 amp.GAIN=0.85 amp.MASTER=0.55 amp.MIDDLE=0.7 amp.PRESENCE=0.4 amp.TREBLE=0.5 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.55 reverb.MIX=0.2 reverb.ON=1"),
    ("Oriole-100 Clean", "amp.CHANNEL=7 oriole.CLEAN VOLUME=0.55 oriole.CLEAN TREBLE=0.6 oriole.CLEAN BASS=0.55 oriole.ATTENUATOR=0.8 oriole.REVERB=0.35"),
    ("Oriole-100 Crunch", "amp.CHANNEL=8 oriole.GAIN=0.42 oriole.BASS=0.5 oriole.MIDDLE=0.65 oriole.TREBLE=0.55 oriole.VOLUME=0.55 oriole.ATTENUATOR=0.8 oriole.REVERB=0.2"),
    ("Oriole-100 Doom", "amp.CHANNEL=8 oriole.GAIN=0.9 oriole.BASS=0.7 oriole.MIDDLE=0.7 oriole.TREBLE=0.45 oriole.VOLUME=0.6 oriole.ATTENUATOR=0.85 oriole.REVERB=0.15 oriole.HALF=1 cab.MODEL=0"),
    ("Myna Clean", "amp.CHANNEL=9 myna.NORMAL GAIN=0.3 myna.NORMAL VOLUME=0.6 myna.BRIGHT=1 myna.BASS=0.5 myna.MIDDLE=0.5 myna.TREBLE=0.6 myna.PRESENCE=0.45 myna.MASTER=0.75 chorus.MIX=0.3 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1"),
    ("Myna Crunch", "amp.CHANNEL=9 myna.NORMAL GAIN=0.55 myna.NORMAL VOLUME=0.5 myna.CRUNCH=1 myna.BASS=0.55 myna.MIDDLE=0.6 myna.TREBLE=0.55 myna.PRESENCE=0.5 myna.MASTER=0.75 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1"),
    ("Myna Rhythm", "amp.CHANNEL=10 cab.MIC POS=0.25 doubler.ON=1 myna.BASS=0.55 myna.DEPTH=0.6 myna.MASTER=0.75 myna.MIDDLE=0.45 myna.OVERDRIVE GAIN=0.5 myna.OVERDRIVE VOLUME=0.5 myna.PRESENCE=0.55 myna.TREBLE=0.6 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.6"),
    ("Myna Lead", "amp.CHANNEL=10 myna.OVERDRIVE GAIN=0.7 myna.OVERDRIVE VOLUME=0.5 myna.BASS=0.5 myna.MIDDLE=0.65 myna.TREBLE=0.55 myna.PRESENCE=0.5 myna.DEPTH=0.5 myna.MASTER=0.75 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1"),
    ("Myna Solo", "amp.CHANNEL=10 delay.DUCK=0.6 delay.FEEDBACK=0.42 delay.ON=1 delay.SPREAD=0.8 delay.TIME=0.66 myna.BASS=0.5 myna.DEPTH=0.4 myna.MASTER=0.75 myna.MIDDLE=0.65 myna.OVERDRIVE GAIN=0.65 myna.OVERDRIVE VOLUME=0.5 myna.PRESENCE=0.5 myna.TREBLE=0.6 od.DRIVE=0.2 od.LEVEL=0.75 od.ON=1 reverb.DECAY=0.55 reverb.MIX=0.28 reverb.ON=1"),
    ("Nightjar Clean", "amp.CHANNEL=11 nightjar.CH1 GAIN=0.3 nightjar.CH1 LOW=0.5 nightjar.CH1 MID=0.5 nightjar.CH1 HIGH=0.6 nightjar.CH1 VOLUME=0.55 nightjar.CH1 PRESENCE=0.45 chorus.MIX=0.3 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1"),
    ("Nightjar Crunch", "amp.CHANNEL=12 nightjar.CH2 GAIN=0.45 nightjar.CH2 LOW=0.55 nightjar.CH2 MID=0.6 nightjar.CH2 HIGH=0.55 nightjar.CH2 VOLUME=0.5 nightjar.CH2 PRESENCE=0.5 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1"),
    ("Nightjar Rhythm", "amp.CHANNEL=13 nightjar.CH3 GAIN=0.5 nightjar.CH3 LOW=0.55 nightjar.CH3 MID=0.4 nightjar.CH3 HIGH=0.6 nightjar.CH3 VOLUME=0.5 nightjar.CH3 PRESENCE=0.55 doubler.ON=1 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.6"),
    ("Nightjar Lead", "amp.CHANNEL=13 nightjar.CH3 GAIN=0.7 nightjar.CH3 LOW=0.5 nightjar.CH3 MID=0.65 nightjar.CH3 HIGH=0.55 nightjar.CH3 VOLUME=0.5 nightjar.CH3 PRESENCE=0.5 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1"),
    ("Falcon Clean", "amp.CHANNEL=23 falcon.GAIN 1=0.45 falcon.BRIGHT 1=1 falcon.TREBLE 1=0.45 falcon.MIDDLE 1=0.55 falcon.BASS 1=0.45 falcon.VOLUME 1=0.65 falcon.DEEP=0.2 chorus.MIX=0.25 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1"),
    ("Falcon Crunch", "amp.CHANNEL=24 falcon.GAIN 2=0.45 falcon.TREBLE 2=0.55 falcon.MIDDLE 2=0.55 falcon.BASS 2=0.45 falcon.VOLUME 2=0.5 falcon.DEEP=0.25 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1"),
    ("Falcon Heavy Rhythm", "amp.CHANNEL=25 falcon.GAIN 3=0.5 falcon.TREBLE 3=0.5 falcon.MIDDLE 3=0.55 falcon.BASS 3=0.5 falcon.VOLUME 3=0.5 falcon.PRESENCE=0.55 falcon.DEEP=0.45 doubler.ON=1"),
    ("Falcon Lead", "amp.CHANNEL=26 falcon.GAIN 4=0.55 falcon.TREBLE 4=0.5 falcon.MIDDLE 4=0.6 falcon.BASS 4=0.5 falcon.VOLUME 4=0.5 falcon.SEND 2=1 falcon.MIX=0.3 falcon.PRESENCE=0.45 falcon.DEEP=0.3 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1"),
    ("Silverbird Clean", "amp.CHANNEL=14 silverbird.CH1 GAIN=0.45 silverbird.CH1 TREBLE=0.5 silverbird.CH1 MID=0.4 silverbird.CH1 BASS=0.45 silverbird.CH1 PRESENCE=0.6 silverbird.CH1 MASTER=0.6 silverbird.CH1 MODE=0 chorus.MIX=0.3 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1"),
    ("Silverbird Pushed", "amp.CHANNEL=14 silverbird.CH1 GAIN=0.55 silverbird.CH1 TREBLE=0.5 silverbird.CH1 MID=0.55 silverbird.CH1 BASS=0.35 silverbird.CH1 PRESENCE=0.45 silverbird.CH1 MASTER=0.5 silverbird.CH1 MODE=1 silverbird.CH1 50W=1 silverbird.CH1 TUBE=1 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1"),
    ("Silverbird Liquid Lead", "amp.CHANNEL=15 silverbird.CH2 GAIN=0.6 silverbird.CH2 TREBLE=0.5 silverbird.CH2 MID=0.55 silverbird.CH2 BASS=0.45 silverbird.CH2 PRESENCE=0.35 silverbird.CH2 MASTER=0.5 silverbird.CH2 MODE=1 silverbird.CH2 TUBE=1 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1"),
    ("Silverbird Modern Rhythm", "amp.CHANNEL=16 silverbird.CH3 GAIN=0.48 silverbird.CH3 TREBLE=0.55 silverbird.CH3 MID=0.35 silverbird.CH3 BASS=0.45 silverbird.CH3 PRESENCE=0.45 silverbird.CH3 MASTER=0.45 silverbird.CH3 MODE=2 doubler.ON=1 od.DRIVE=0 od.LEVEL=0.85 od.ON=1 od.TONE=0.6"),
    ("Onyx Clean", "amp.CHANNEL=17 onyx.VOLUME 1=0.45 onyx.BRIGHT=1 onyx.TREBLE=0.55 onyx.BASS=0.45 onyx.MIDDLE=0.45 onyx.MASTER=0.6 onyx.PRESENCE=0.4 onyx.REVERB=0.35 chorus.MIX=0.25 chorus.ON=1"),
    ("Onyx Crunch Rhythm", "amp.CHANNEL=18 onyx.VOLUME 1=0.75 onyx.TREBLE=0.7 onyx.BASS=0.2 onyx.MIDDLE=0.25 onyx.MASTER=0.45 onyx.LEAD DRIVE=0.6 onyx.LEAD MASTER=0.5 onyx.PRESENCE=0.4 onyx.TREBLE SHIFT=1 onyx.DEEP=1 onyx.EQ=0 onyx.EQ 80=0.72 onyx.EQ 240=0.55 onyx.EQ 750=0.25 onyx.EQ 2200=0.62 onyx.EQ 6600=0.66 doubler.ON=1"),
    ("Onyx Liquid Lead", "amp.CHANNEL=18 onyx.VOLUME 1=0.75 onyx.TREBLE=0.6 onyx.BASS=0.3 onyx.MIDDLE=0.6 onyx.MASTER=0.5 onyx.LEAD DRIVE=0.75 onyx.LEAD MASTER=0.5 onyx.PRESENCE=0.35 onyx.REVERB=0.2 onyx.EQ=0 onyx.EQ 80=0.55 onyx.EQ 240=0.55 onyx.EQ 750=0.5 onyx.EQ 2200=0.58 onyx.EQ 6600=0.5 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1"),
    ("Ibis Clean", "amp.CHANNEL=19 ibis.GAIN 1=0.35 ibis.BASS 1-2=0.5 ibis.MIDDLE 1-2=0.5 ibis.TREBLE 1-2=0.55 ibis.VOLUME 1=0.6 ibis.SCOOP 1=1 chorus.MIX=0.25 chorus.ON=1 reverb.MIX=0.25 reverb.ON=1"),
    ("Ibis Crunch", "amp.CHANNEL=20 ibis.GAIN 2=0.5 ibis.BASS 1-2=0.55 ibis.MIDDLE 1-2=0.6 ibis.TREBLE 1-2=0.55 ibis.VOLUME 2=0.5 reverb.DECAY=0.3 reverb.MIX=0.15 reverb.ON=1"),
    ("Ibis Modern Rhythm", "amp.CHANNEL=21 ibis.GAIN 3=0.5 ibis.BASS 3-4=0.55 ibis.MIDDLE 3-4=0.5 ibis.TREBLE 3-4=0.55 ibis.VOLUME 3=0.5 ibis.PRESENCE=0.55 ibis.MODERN 3=1 ibis.DEPTH=1 doubler.ON=1"),
    ("Ibis Singing Lead", "amp.CHANNEL=22 ibis.GAIN 4=0.6 ibis.BASS 3-4=0.5 ibis.MIDDLE 3-4=0.65 ibis.TREBLE 3-4=0.5 ibis.VOLUME 4=0.5 ibis.PRESENCE=0.45 ibis.SHIFT=1 delay.FEEDBACK=0.35 delay.MIX=0.2 delay.ON=1 reverb.MIX=0.2 reverb.ON=1"),
    ("Aggro Lush", "amp.CHANNEL=10 cab.DISTANCE=0.12 cab.HIGH CUT=1 cab.LOW CUT=0 cab.MIC POS=0.24 delay.ON=1 eq.125=0.433 eq.16K=0.512 eq.1K=0.568 eq.250=0.458 eq.2K=0.596 eq.4K=0.604 eq.500=0.489 eq.63=0.447 eq.8K=0.578 eq.ON=1 myna.BASS=0.432 myna.DEPTH=0.853 myna.MASTER=0.75 myna.MIDDLE=0.532 myna.OD BRIGHT=1 myna.OVERDRIVE GAIN=0.275 myna.OVERDRIVE VOLUME=0.873 myna.PRESENCE=1 myna.TREBLE=1 reverb.DECAY=0.62 reverb.MIX=0.663 reverb.ON=1 reverb.PREDELAY=0.34 reverb.SHIMMER=1 reverb.TONE=0.7"),
    ("Fuzz Wall", "amp.CHANNEL=17 onyx.VOLUME 1=0.6 onyx.TREBLE=0.55 onyx.BASS=0.45 onyx.MIDDLE=0.6 onyx.MASTER=0.5 fuzz.ON=1 fuzz.SUSTAIN=0.75 fuzz.TONE=0.45 phaser.MIX=0.4 phaser.ON=1 reverb.MIX=0.25 reverb.ON=1"),
    ("Rodent Grunge", "amp.CHANNEL=17 onyx.VOLUME 1=0.65 onyx.TREBLE=0.55 onyx.BASS=0.45 onyx.MIDDLE=0.6 onyx.MASTER=0.5 onyx.DEEP=1 chorus.MIX=0.4 chorus.ON=1 chorus.RATE=0.25 dist.DIST=0.65 dist.FILTER=0.4 dist.ON=1 doubler.ON=1"),
    ("Acoustic 1", "amp.BASS=0 amp.CHANNEL=3 amp.DEPTH=0 amp.GAIN=0.56 amp.MIDDLE=0 amp.PRESENCE=0.45 amp.TREBLE=0.73 cab.ON=0 comp.ATTACK=0.6 comp.LEVEL=0.35 comp.ON=1 comp.SUSTAIN=0.25 reverb.DECAY=0.2 reverb.MIX=0.32 reverb.MOD=0.2 reverb.ON=1 reverb.PREDELAY=0.05 reverb.SIZE=0.5"),
    ("Acoustic 2", "amp.BASS=0.2 amp.CHANNEL=3 amp.DEPTH=0 amp.GAIN=0.85 amp.MIDDLE=0.87 amp.PRESENCE=0.36 amp.TREBLE=1 cab.ON=0 comp.ATTACK=0.6 comp.LEVEL=0.35 comp.ON=1 comp.SUSTAIN=0.25 reverb.DECAY=0.35 reverb.MIX=0.35 reverb.MOD=0.2 reverb.ON=1 reverb.PREDELAY=0.05 reverb.SIZE=0.5"),
    ("Acoustic 3", "amp.ATTACK=1 amp.CHANNEL=3 amp.DECAY=1 amp.DEPTH=0.5 amp.DYNAMIC=1 amp.GAIN=0.5 amp.MIDDLE=0.5 amp.PRESENCE=0.4 amp.TREBLE=0.5 cab.ON=0 comp.ATTACK=0.6 comp.LEVEL=0.35 comp.ON=1 comp.SUSTAIN=0.25 reverb.DECAY=0.35 reverb.MIX=0.15 reverb.MOD=0.2 reverb.ON=1 reverb.PREDELAY=0.05 reverb.SIZE=0.5"),
    ("Acoustic Lake", "amp.BASS=0.625 amp.BRIGHT=1 amp.CHANNEL=3 amp.DEPTH=0.8 amp.GAIN=0.763 amp.MASTER=0.458 amp.MIDDLE=0.537 amp.PRESENCE=0.678 amp.TREBLE=0.657 cab.DISTANCE=0.12 cab.HIGH CUT=1 cab.LOW CUT=0 cab.MIC POS=0.24 delay.ON=1 eq.125=0.836 eq.16K=0.794 eq.1K=0.164 eq.250=0.794 eq.2K=0.193 eq.4K=0.296 eq.500=0.675 eq.63=0.754 eq.8K=0.689 reverb.DECAY=0.62 reverb.MIX=0.663 reverb.ON=1 reverb.PREDELAY=0.34 reverb.SHIMMER=1 reverb.TONE=0.7"),
];

/// Parses "key=value key=value"; keys may contain spaces ("cab.MIC POS"), so split on '=' boundaries.
pub fn parse_spec(spec: &str) -> State {
    let mut d = State::new();
    if spec.trim().is_empty() {
        return d;
    }
    let parts: Vec<&str> = spec.split('=').collect();
    let mut key = parts[0].to_string();
    for (i, seg) in parts.iter().enumerate().skip(1) {
        let sp = if i < parts.len() - 1 { seg.find(' ') } else { None };
        let val = match sp {
            Some(sp) => &seg[..sp],
            None => seg,
        };
        if let Ok(v) = val.trim().parse::<f32>() {
            d.insert(key.trim().to_string(), v);
        }
        if let Some(sp) = sp {
            key = seg[sp + 1..].to_string();
        }
    }
    d
}

/// Factory presets renamed when LEAD II was retired into the MYNA: (old name, new name).
const RENAMED: [(&str, &str); 2] = [("Lead II Rhythm", "Myna Rhythm"), ("Lead II Solo", "Myna Solo")];

/// A factory preset's current name, for a name saved before it was renamed.
pub fn current_name(name: &str) -> &str {
    RENAMED.iter().find(|(old, _)| old.eq_ignore_ascii_case(name)).map(|(_, new)| *new).unwrap_or(name)
}

pub fn factory(name: &str) -> Option<State> {
    let name = current_name(name);
    FACTORY.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, s)| parse_spec(s))
}

pub fn is_factory(name: &str) -> bool {
    FACTORY.iter().any(|(n, _)| *n == name)
}

/// `%AppData%\Jwala`. On first use, a folder left by the old name (`TubeForge`) is moved
/// here, and its settings file renamed, so user presets and the last state carry over.
pub fn app_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Jwala");
    static MIGRATE: std::sync::Once = std::sync::Once::new();
    MIGRATE.call_once(|| {
        let old = base.join("TubeForge");
        if !dir.exists() && old.is_dir() && std::fs::rename(&old, &dir).is_ok() {
            let _ = std::fs::rename(dir.join("tubeforge-rs.json"), dir.join("jwala-rs.json"));
        }
    });
    dir
}

fn user_dir() -> PathBuf {
    app_dir().join("presets")
}

pub fn user_names() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(user_dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
                .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub fn load_user(name: &str) -> Option<State> {
    let text = std::fs::read_to_string(user_dir().join(format!("{name}.json"))).ok()?;
    let mut st: State = serde_json::from_str(&text).ok()?;
    // presets saved on LEAD II open on the MYNA's OVERDRIVE channel, sounding the same
    crate::spec::retire_lead_ii(&mut st);
    // and those saved on the first ONYX on the new one
    crate::spec::retire_onyx(&mut st);
    Some(st)
}

/// Strips characters that can't be in a file name.
pub fn safe_name(n: &str) -> String {
    n.chars().filter(|c| !r#"<>:"/\|?*"#.contains(*c) && !c.is_control()).collect::<String>().trim().to_string()
}

pub fn save_user(name: &str, st: &State) -> std::io::Result<()> {
    std::fs::create_dir_all(user_dir())?;
    let mut sorted: Vec<(&String, &f32)> = st.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let map: serde_json::Map<String, serde_json::Value> = sorted.into_iter().map(|(k, v)| (k.clone(), serde_json::json!(*v))).collect();
    std::fs::write(user_dir().join(format!("{}.json", safe_name(name))), serde_json::to_string_pretty(&map)?)
}

pub fn delete_user(name: &str) {
    let _ = std::fs::remove_file(user_dir().join(format!("{name}.json")));
}

/// The preset list's amp folders, in the HEAD dropdown's order, with what a preset's name starts with to go in each.
const FOLDERS: [(&str, &[&str]); 9] =
    [("Myna", &["Myna"]), ("Nightjar", &["Nightjar"]), ("Falcon", &["Falcon"]), ("Silverbird", &["Silverbird"]), ("Onyx", &["Onyx"]), ("Ibis", &["Ibis"]), ("K-800", &["K-800", "Kestrel"]), ("Wren", &["Wren"]), ("Oriole-100", &["Oriole"])];

/// The `FOLDERS` index of the amp `name` starts with, if it starts with one (as a whole word).
fn folder_of(name: &str) -> Option<usize> {
    FOLDERS.iter().position(|(_, starts)| {
        starts.iter().any(|s| name.get(..s.len()).is_some_and(|n| n.eq_ignore_ascii_case(s)) && !name[s.len()..].starts_with(|c: char| c.is_alphanumeric()))
    })
}

/// The preset list: presets named after an amp are in that amp's folder, the user's after the factory ones.
pub struct Listing {
    pub factory: Vec<String>,
    /// Folder name and its presets; only folders that hold any.
    pub folders: Vec<(&'static str, Vec<String>)>,
    pub user: Vec<String>,
}

pub fn listing() -> Listing {
    list(user_names())
}

fn list(user: Vec<String>) -> Listing {
    let mut folders: Vec<_> = FOLDERS.iter().map(|(n, _)| (*n, vec![])).collect();
    let mut rest = |names: Vec<String>| -> Vec<String> {
        names.into_iter().filter_map(|n| match folder_of(&n) {
            Some(f) => {
                folders[f].1.push(n);
                None
            }
            None => Some(n),
        }).collect()
    };
    let factory = rest(FACTORY.iter().map(|(n, _)| n.to_string()).collect());
    let user = rest(user);
    folders.retain(|f| !f.1.is_empty());
    Listing { factory, folders, user }
}

/// All preset names in browse order, as listed: factory, the amps' folders, user.
pub fn all_names() -> Vec<String> {
    let l = listing();
    l.factory.into_iter().chain(l.folders.into_iter().flat_map(|f| f.1)).chain(l.user).collect()
}

/// Factory or user preset by name.
pub fn get(name: &str) -> Option<State> {
    if is_factory(current_name(name)) { factory(name) } else { load_user(name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amp_named_presets_are_in_folders() {
        let l = list(["Myna Solo (mine)", "onyx", "Mynah Bird", "Kestrel Bite", "Gazebo Acoustic"].map(String::from).to_vec());
        assert_eq!(l.user, ["Mynah Bird", "Gazebo Acoustic"]);
        assert!(l.factory.iter().all(|n| folder_of(n).is_none()) && l.factory[0] == "Init");
        let names: Vec<_> = l.folders.iter().map(|f| f.0).collect();
        assert_eq!(names, ["Myna", "Nightjar", "Falcon", "Silverbird", "Onyx", "Ibis", "K-800", "Oriole-100"], "no empty WREN folder");
        assert_eq!(l.folders[0].1.last().unwrap(), "Myna Solo (mine)");
        assert_eq!(l.factory.len() + l.user.len() + l.folders.iter().map(|f| f.1.len()).sum::<usize>(), FACTORY.len() + 5);
    }
}
