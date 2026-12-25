//! Images shared with the legacy C# app (`assets/` at the repo root), embedded in the binary and decoded once per process
//! into premultiplied RGBA mip chains ready for upload.

use std::sync::OnceLock;

macro_rules! assets {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../assets/", $name)) as &[u8])),*]
    };
}

static FILES: &[(&str, &[u8])] = assets![
    "logo_header.png",
    "backdrop.jpg", "faceplate.jpg", "grille.jpg", "tolex.jpg",
    "jewel.png", "knob.png", "pedal_knob.png",
    "kestrel_head.png", "kestrel_standby_off.png", "kestrel_power_off.png", "kestrel_jewel_off.png", "kestrel_bright_off.png", "wren_head.png", "wren_cab.png", "wren_knob0.png", "wren_knob1.png", "wren_knob2.png", "wren_knob3.png", "wren_knob4.png", "wren_knob5.png", "wren_knob6.png", "wren_cap0.png", "wren_cap1.png", "wren_cap2.png", "wren_cap3.png", "wren_cap4.png", "wren_cap5.png", "wren_cap6.png", "wren_button_on.png", "wren_button_off.png", "wren_dot.png", "wren_lamp_off.png", "wren_lamp_on.png", "wren_toggle_up.png", "wren_toggle_down.png", "oriole_head.png", "oriole_knob0.png", "oriole_knob1.png", "oriole_knob2.png", "oriole_knob3.png", "oriole_knob4.png", "oriole_knob5.png", "oriole_knob6.png", "oriole_knob7.png", "oriole_knob8.png", "oriole_knob9.png", "oriole_cap0.png", "oriole_cap1.png", "oriole_cap2.png", "oriole_cap3.png", "oriole_cap4.png", "oriole_cap5.png", "oriole_cap6.png", "oriole_cap7.png", "oriole_cap8.png", "oriole_cap9.png", "oriole_lamp_on.png", "oriole_lamp_off.png", "oriole_power.png", "oriole_power_down.png", "oriole_standby.png", "oriole_standby_left.png", "oriole_standby_mid.png", "myna_head.png", "myna_head_off.png", "myna_knob0.png", "myna_knob1.png", "myna_knob2.png", "myna_knob3.png", "myna_knob4.png", "myna_knob5.png", "myna_knob6.png", "myna_knob7.png", "myna_knob8.png", "myna_knob9.png", "myna_pointer.png", "myna_lamp_on.png", "myna_lamp_off.png", "myna_channel_up.png", "myna_channel_down.png", "myna_toggle_up.png", "myna_toggle_down.png", "nightjar_head.png", "nightjar_pointer.png", "nightjar_select1.png", "nightjar_select2.png", "nightjar_select3.png", "nightjar_standby_up.png", "nightjar_standby_down.png", "nightjar_lamp_on.png", "nightjar_lamp_off.png", "amp_cab.png",
    "silverbird_head.png", "silverbird_knob.png", "silverbird_pointer.png", "silverbird_toggle_up.png", "silverbird_toggle_mid.png", "silverbird_toggle_down.png", "silverbird_led_on.png", "silverbird_led_off.png", "silverbird_lamp_on.png", "silverbird_lamp_off.png",
    "onyx_head.png", "onyx_knob.png", "onyx_pointer.png", "onyx_thumb.png", "onyx_toggle_up.png", "onyx_toggle_mid.png", "onyx_toggle_down.png", "onyx_led_on.png", "onyx_led_off.png", "onyx_lamp_on.png", "onyx_lamp_off.png",
    "ibis_head.png", "ibis_knob.png", "ibis_pointer.png", "ibis_toggle_up.png", "ibis_toggle_mid.png", "ibis_toggle_down.png", "ibis_slide_0.png", "ibis_slide_1.png", "ibis_slide_2.png", "ibis_button.png", "ibis_lamp1.png", "ibis_lamp2.png", "ibis_lamp3.png", "ibis_lamp4.png", "ibis_lamp1_off.png", "ibis_lamp2_off.png", "ibis_lamp3_off.png", "ibis_lamp4_off.png",
    "falcon_head.png", "falcon_head_off.png", "falcon_pointer.png", "falcon_lamp.png", "falcon_toggle_up.png", "falcon_rocker.png",
    "cab_412.png", "cab_212.png", "cab_112.png", "cab_mic.png",
    "eq_panel.png", "eq_thumb.png",
    "tuner_glass.jpg", "tuner_sheen.jpg",
    "led_glow.png", "port_left.png", "port_right.png",
    "pastel_comp.png", "pastel_od.png", "pastel_dist.png", "pastel_fuzz.png", "pastel_doubler.png",
    "pastel_chorus.png", "pastel_phaser.png", "pastel_delay.png", "pastel_reverb.png",
    "knob_comp.png", "knob_od.png", "knob_dist.png", "knob_fuzz.png", "knob_doubler.png",
    "knob_chorus.png", "knob_phaser.png", "knob_delay.png", "knob_reverb.png",
    "footswitch_comp.png", "footswitch_od.png", "footswitch_dist.png", "footswitch_fuzz.png", "footswitch_doubler.png",
    "footswitch_chorus.png", "footswitch_phaser.png", "footswitch_delay.png", "footswitch_reverb.png",
    "led_off_comp.png", "led_off_od.png", "led_off_dist.png", "led_off_fuzz.png", "led_off_doubler.png",
    "led_off_chorus.png", "led_off_phaser.png", "led_off_delay.png", "led_off_reverb.png",
];

/// One decoded image: premultiplied RGBA8 mip levels, largest first.
pub struct Decoded {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub mips: Vec<Vec<u8>>,
}

fn decode(name: &'static str, bytes: &[u8]) -> Decoded {
    let img = image::load_from_memory(bytes).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let (w, h) = img.dimensions();
    let mut level = img;
    // premultiply so filtering never bleeds colour out of transparent pixels
    for p in level.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + 127) / 255) as u8;
        }
    }
    let mut mips = Vec::new();
    loop {
        let (lw, lh) = level.dimensions();
        mips.push(level.as_raw().clone());
        if lw == 1 && lh == 1 {
            break;
        }
        // Lanczos keeps each level crisp (GDI+'s HighQualityBicubic in the C# app is the reference)
        level = image::imageops::resize(&level, (lw / 2).max(1), (lh / 2).max(1), image::imageops::FilterType::Lanczos3);
    }
    Decoded { name, width: w, height: h, mips }
}

/// All images, decoded in parallel on first use.
pub fn images() -> &'static [Decoded] {
    static CACHE: OnceLock<Vec<Decoded>> = OnceLock::new();
    CACHE.get_or_init(|| {
        std::thread::scope(|s| {
            let handles: Vec<_> = FILES.iter().map(|&(n, b)| s.spawn(move || decode(n, b))).collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        })
    })
}
