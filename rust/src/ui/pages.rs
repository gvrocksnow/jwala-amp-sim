//! Everything on screen, ported from the C# WinForms pages (HeaderBar, PedalPage, AmpPanel,
//! CabPage, TunerPanel). Drawn every frame; each frame also records the click regions.

use super::painter::{rgb, rgba, with_alpha, Color, Painter, Rect, ShadowTerm, TexId};
use super::text::{self, Font};
use super::{App, Field, Hit, MenuRow};
use crate::params::Knob;
use crate::presets;
use crate::spec::{self, EffectSpec};
use std::sync::atomic::Ordering;

const ACCENT: Color = [228.0 / 255.0, 230.0 / 255.0, 236.0 / 255.0, 1.0];
const TEXT: Color = [235.0 / 255.0, 225.0 / 255.0, 205.0 / 255.0, 1.0];
const DIM: Color = [150.0 / 255.0, 140.0 / 255.0, 125.0 / 255.0, 1.0];
const ROW1: f32 = 66.0;
const ROW2: f32 = 50.0;
const HEADER: f32 = ROW1 + ROW2;

pub fn draw(app: &mut App, p: &mut Painter, dt: f64) {
    let (w, h) = app.size();
    // anything beyond the layout (spare room while the window is being resized) in the frame colour
    p.fill(Rect::new(0.0, 0.0, 1e5, 1e5), rgb(15, 15, 17));
    let body = Rect::new(0.0, HEADER, w, h - HEADER);
    if app.tuner_open {
        tuner(app, p, body, dt);
    } else {
        match app.page {
            0 => pedal_page(app, p, body, false),
            1 => amp_page(app, p, body),
            2 => cab_page(app, p, body),
            3 => eq_page(app, p, body),
            _ => pedal_page(app, p, body, true),
        }
    }
    header(app, p, w);
    if let Some((msg, _)) = &app.message {
        let msg = msg.clone();
        let tw = text::measure(Font::Semibold, 9.5, &msg) + 32.0;
        let r = Rect::new((w - tw) / 2.0, h - 54.0, tw, 32.0);
        p.rrect(r, 8.0, rgba(21, 21, 24, 235));
        p.rrect_stroke(r, 8.0, 1.0, with_alpha(ACCENT, 140));
        p.text_in(Font::Semibold, 9.5, &msg, r, 0.5, 0.5, TEXT);
    }
    update_banner(app, p, w);
    preset_menu(app, p);
    dialog(app, p, w, h);
    audio_settings(app, p, w, h);
    // resize grip
    let g = Rect::new(w - 18.0, h - 18.0, 18.0, 18.0);
    for k in 0..3 {
        let o = 4.0 + k as f32 * 4.0;
        p.line(g.right() - 3.0, g.bottom() - o, g.right() - o, g.bottom() - 3.0, 1.4, rgba(255, 255, 255, 70));
    }
    app.hits.push((g, Hit::Resize));
}

// ===================================================================== widgets

fn hot(app: &App, h: Hit) -> bool {
    app.hot == Some(h) && app.pressed.is_none()
}

fn pressed(app: &App, h: Hit) -> bool {
    app.pressed == Some(h)
}

/// GDI+ `Gfx.Led`.
fn led(p: &mut Painter, r: Rect, on: bool, c: Color) {
    if on {
        p.glow(r.inflate(r.w * 0.9, r.h * 0.9), with_alpha(c, 190), with_alpha(c, 0), 0.0);
    }
    p.ellipse(r, if on { c } else { [c[0] / 4.0, c[1] / 4.0, c[2] / 4.0, 1.0] });
    p.ellipse(Rect::new(r.x + r.w * 0.25, r.y + r.h * 0.18, r.w * 0.35, r.h * 0.3), rgba(255, 255, 255, if on { 200 } else { 70 }));
    p.ellipse_stroke(r, 1.0, rgba(0, 0, 0, 140));
}

fn button(app: &mut App, p: &mut Painter, r: Rect, label: &str, hit: Hit, active: bool, pt: f32) {
    let (h, pr) = (hot(app, hit), pressed(app, hit));
    let bg = if pr { rgb(63, 63, 66) } else if active { rgb(64, 64, 67) } else if h { rgb(51, 51, 54) } else { rgb(37, 37, 40) };
    p.rrect(r, 5.0, bg);
    p.rrect_stroke(r, 5.0, 1.0, if active { ACCENT } else { rgb(73, 73, 76) });
    p.text_in(Font::Bold, pt, label, r, 0.5, 0.5, if active { rgb(255, 255, 255) } else { TEXT });
    app.hits.push((r, hit));
}

/// Latching switch with an LED (channel buttons, cab on…).
fn switch(app: &mut App, p: &mut Painter, r: Rect, label: &str, hit: Hit, on: bool, led_c: Color) {
    switch_scaled(app, p, r, label, hit, on, led_c, 1.0);
}

/// `switch` with its LED, label and corners scaled by `s` (the tuner scales with the window).
#[allow(clippy::too_many_arguments)]
fn switch_scaled(app: &mut App, p: &mut Painter, r: Rect, label: &str, hit: Hit, on: bool, led_c: Color, s: f32) {
    let h = hot(app, hit);
    let top = if on { rgb(59, 59, 62) } else if h { rgb(42, 42, 45) } else { rgb(31, 31, 34) };
    p.grad(r, 5.0 * s, top, rgb(12, 10, 8));
    p.rrect_stroke(r, 5.0 * s, 1.2, if on { with_alpha(led_c, 120) } else { rgba(0, 0, 0, 140) });
    led(p, Rect::new(r.x + 8.0 * s, r.cy() - 3.5 * s, 7.0 * s, 7.0 * s), on, led_c);
    p.text_in(Font::ArialBold, 7.5 * s, label, Rect::new(r.x + 16.0 * s, r.y, r.w - 18.0 * s, r.h), 0.5, 0.5, if on { rgb(245, 235, 210) } else { DIM });
    app.hits.push((r, hit));
}

struct KnobLook {
    ticks: Option<Color>,
    /// The page bakes the shadow (pedal pages), so draw none here.
    baked_shadow: bool,
    /// Where the pointer ends, as a fraction of the knob image's width.
    pointer_to: f32,
}

fn knob(app: &mut App, p: &mut Painter, r: Rect, k: Knob, img: TexId, look: KnobLook) {
    let v = app.params.knob(k).value();
    let (cx, cy) = (r.cx(), r.cy());
    if let Some(tc) = look.ticks {
        let (r0, r1) = (r.w / 2.0 + 3.0, r.w / 2.0 + (r.w * 0.12).max(6.0));
        for t in 0..=10 {
            let a = ((-150.0 + 30.0 * t as f32 - 90.0) as f32).to_radians();
            let len = if t % 5 == 0 { r1 + 3.0 } else { r1 };
            p.line(cx + a.cos() * r0, cy + a.sin() * r0, cx + a.cos() * len, cy + a.sin() * len, 1.6, tc);
        }
    }
    if !look.baked_shadow {
        p.ellipse(Rect::new(r.x + r.w * 0.04, r.y + r.h * 0.09, r.w, r.h), rgba(0, 0, 0, 110));
    }
    p.image(img, r);
    let ang = (-150.0 + 300.0 * v - 90.0f32).to_radians();
    let (p0, p1) = (r.w * 0.1, r.w * look.pointer_to);
    let (x0, y0, x1, y1) = (cx + ang.cos() * p0, cy + ang.sin() * p0, cx + ang.cos() * p1, cy + ang.sin() * p1);
    let w = (r.w * 0.035).max(1.6);
    p.line(x0, y0, x1, y1, w + 2.5, rgba(0, 0, 0, 150));
    p.line(x0, y0, x1, y1, w, rgb(250, 248, 240));
    app.hits.push((r.inflate(6.0, 6.0), Hit::Knob(k)));
}

/// Value bubble under the hovered or dragged knob (drawn last so it sits on top).
fn knob_tooltips(app: &App, p: &mut Painter) {
    let target = match (app.pressed, app.hot) {
        (Some(Hit::Knob(k)), _) => Some(k),
        (None, Some(Hit::Knob(k))) => Some(k),
        _ => None,
    };
    let Some(k) = target else { return };
    let Some((r, _)) = app.hits.iter().find(|(_, h)| *h == Hit::Knob(k)) else { return };
    let r = r.inflate(-6.0, -6.0);
    let s = (app.params.knob_spec(k).fmt)(app.params.knob(k).value());
    let tw = text::measure(Font::Bold, 8.5, &s);
    let b = Rect::new(r.cx() - tw / 2.0 - 5.0, r.bottom() + 4.0, tw + 10.0, 17.0);
    p.rrect(b, 5.0, rgba(15, 15, 18, if app.pressed.is_some() { 235 } else { 190 }));
    p.text_in(Font::Bold, 8.5, &s, b, 0.5, 0.5, ACCENT);
}

fn meter(p: &mut Painter, r: Rect, peak: f32) {
    let db = 20.0 * (peak + 1e-6).log10();
    p.fill(r, rgb(12, 12, 14));
    const SEGS: usize = 16;
    let sl = (r.h - 2.0) / SEGS as f32;
    for i in 0..SEGS {
        let seg_db = -60.0 + i as f32 * 3.75;
        let c = if i >= SEGS - 2 { rgb(255, 50, 40) } else if i >= SEGS - 5 { rgb(255, 190, 40) } else { rgb(70, 220, 90) };
        let c = if db >= seg_db { c } else { with_alpha(c, 35) };
        p.fill(Rect::new(r.x + 1.0, r.bottom() - 1.0 - (i + 1) as f32 * sl + 1.0, r.w - 2.0, sl - 1.5), c);
    }
}

fn vignette(p: &mut Painter, r: Rect, alpha: u8) {
    p.push_clip(r);
    p.glow(r.inflate(r.w * 0.25, r.h * 0.4), rgba(0, 0, 0, 0), rgba(0, 0, 0, alpha), 0.0);
    p.pop_clip();
}

/// GDI+ `Gfx.Shadow`: three stacked translucent rounded rects.
fn box_shadow(p: &mut Painter, r: Rect, rad: f32, alpha: u8, dx: f32, dy: f32) {
    for i in (1..=3).rev() {
        let i = i as f32;
        p.rrect(Rect::new(r.x + dx - i * 2.0, r.y + dy - i * 2.0, r.w + i * 4.0, r.h + i * 4.0), rad + i * 2.0, rgba(0, 0, 0, (alpha as f32 / (i + 1.0)) as u8));
    }
}

// ===================================================================== header

fn header(app: &mut App, p: &mut Painter, w: f32) {
    p.grad(Rect::new(0.0, 0.0, w, ROW1), 0.0, rgb(31, 31, 34), rgb(16, 16, 19));
    p.fill(Rect::new(0.0, ROW1, w, ROW2), rgb(11, 11, 13));
    p.fill(Rect::new(0.0, ROW1, w, 1.0), with_alpha(ACCENT, 70));
    p.fill(Rect::new(0.0, HEADER - 1.0, w, 1.0), with_alpha(ACCENT, 70));
    let (lx, ly, lw, lh) = crate::logo::HEADER;
    p.image(app.tex("logo_header.png"), Rect::new(lx, ly, lw, lh));
    // version, baseline-aligned just after the logo
    let base = crate::logo::HEADER_BASELINE;
    let vx = crate::logo::HEADER_END + 8.0;
    p.text(Font::ArialBold, 14.0, concat!("v", env!("CARGO_PKG_VERSION")), vx, base - text::line_metrics(Font::ArialBold, 14.0).ascent, DIM);

    // right side: (standalone) settings and power, then meters and global knobs
    let mut x = w - 16.0;
    if app.audio.is_some() {
        x -= 34.0;
        let gear = Rect::new(x, 16.0, 34.0, 34.0);
        p.ellipse(gear, if hot(app, Hit::Gear) { rgb(47, 47, 50) } else { rgb(29, 29, 32) });
        p.text_in(Font::Regular, 14.0, "⚙", gear, 0.5, 0.5, TEXT);
        app.hits.push((gear, Hit::Gear));
        x -= 44.0;
        let pw = Rect::new(x, 16.0, 34.0, 34.0);
        let on = app.audio_running();
        let c = if on { rgb(90, 230, 110) } else { rgb(230, 70, 50) };
        if on {
            p.glow(pw.inflate(8.0, 8.0), with_alpha(c, 90), with_alpha(c, 0), 0.0);
        }
        p.ellipse(pw, if hot(app, Hit::Power) { rgb(47, 47, 50) } else { rgb(29, 29, 32) });
        let ir = pw.inflate(-9.0, -9.0);
        p.arc(ir.cx(), ir.cy(), ir.w / 2.0, -60.0, 300.0, 2.4, c);
        p.line(pw.cx(), ir.y - 2.0, pw.cx(), pw.cy(), 2.4, c);
        app.hits.push((pw, Hit::Power));
        x -= 14.0;
    } else {
        x -= 16.0;
    }
    let meter_r = Rect::new(x, 12.0, 8.0, 42.0);
    let meter_l = Rect::new(x - 11.0, 12.0, 8.0, 42.0);
    x -= 47.0;
    let meter_in = Rect::new(x, 12.0, 8.0, 42.0);
    x -= 16.0;
    let pk = app.tex("pedal_knob.png");
    for i in (0..3).rev() {
        x -= 58.0;
        let r = Rect::new(x + 12.0, 7.0, 34.0, 34.0);
        knob(app, p, r, Knob::Global(i), pk, KnobLook { pointer_to: 0.44, ticks: None, baked_shadow: false });
        p.text_in(Font::ArialBold, 6.5, spec::GLOBALS[i].name, Rect::new(r.x - 14.0, r.bottom() + 2.0, r.w + 28.0, 12.0), 0.5, 0.5, DIM);
    }
    let sh = &app.shared;
    meter(p, meter_in, sh.meter_in.load(Ordering::Relaxed));
    meter(p, meter_l, sh.meter_l.load(Ordering::Relaxed));
    meter(p, meter_r, sh.meter_r.load(Ordering::Relaxed));
    p.text_in(Font::ArialBold, 6.5, "IN", Rect::new(meter_in.x - 8.0, meter_in.bottom() + 1.0, 24.0, 10.0), 0.5, 0.5, DIM);
    p.text_in(Font::ArialBold, 6.5, "OUT", Rect::new(meter_l.x - 12.0, meter_l.bottom() + 1.0, 42.0, 10.0), 0.5, 0.5, DIM);

    // preset group centred between the logo and the global knobs
    let cx = (270.0 + x) / 2.0 - 40.0;
    // stereo-input toggle just left of the preset selector
    switch(app, p, Rect::new(cx - 330.0, 17.0, 130.0, 32.0), "STEREO INPUT", Hit::StereoInput, app.params.stereo_input.value(), rgb(90, 176, 255));
    button(app, p, Rect::new(cx - 190.0, 17.0, 32.0, 32.0), "◀", Hit::PresetPrev, false, 8.5);
    let pr = Rect::new(cx - 152.0, 17.0, 304.0, 32.0);
    p.rrect(pr, 6.0, if hot(app, Hit::PresetMenu) { rgb(41, 41, 44) } else { rgb(27, 27, 30) });
    p.rrect_stroke(pr, 6.0, 1.0, with_alpha(ACCENT, 110));
    let name = format!("{}{}", app.preset_name, if app.dirty { " *" } else { "" });
    p.text_fit(Font::Bold, 10.5, &name, Rect::new(pr.x + 10.0, pr.y, pr.w - 34.0, pr.h), 0.5, TEXT);
    p.text_in(Font::Bold, 10.5, "▾", Rect::new(pr.right() - 26.0, pr.y, 20.0, pr.h), 0.5, 0.5, ACCENT);
    app.hits.push((pr, Hit::PresetMenu));
    button(app, p, Rect::new(cx + 158.0, 17.0, 32.0, 32.0), "▶", Hit::PresetNext, false, 8.5);
    button(app, p, Rect::new(cx + 198.0, 17.0, 62.0, 32.0), "SAVE", Hit::Save, false, 8.5);
    let tuner_open = app.tuner_open;
    button(app, p, Rect::new(cx + 268.0, 17.0, 76.0, 32.0), "♩ TUNER", Hit::Tuner, tuner_open, 8.5);

    // row 2: signal chain navigation
    p.text(Font::Bold, 7.5, "SIGNAL CHAIN", 18.0, ROW1 + 18.0, DIM);
    const PAGES: [&str; 5] = ["PEDALS", "AMP", "CAB", "EQ", "EFFECTS"];
    let (tw, gap) = (140.0, 30.0);
    let total = tw * PAGES.len() as f32 + gap * (PAGES.len() - 1) as f32;
    let tx = (w - total) / 2.0;
    for i in 0..PAGES.len() {
        let b = Rect::new(tx + i as f32 * (tw + gap), ROW1 + 6.0, tw, ROW2 - 12.0);
        let active = app.page == i && !app.tuner_open;
        let h = hot(app, Hit::Tab(i));
        p.rrect(b, 6.0, if active { rgb(48, 48, 51) } else if h { rgb(35, 35, 38) } else { rgb(23, 23, 26) });
        p.rrect_stroke(b, 6.0, if active { 1.5 } else { 1.0 }, if active { ACCENT } else { rgb(55, 55, 58) });
        p.text_in(Font::Bold, 8.5, PAGES[i], Rect::new(b.x, b.y + 2.0, b.w, b.h / 2.0), 0.5, 0.5, if active { rgb(255, 255, 255) } else { TEXT });
        let sub = Rect::new(b.x, b.y + b.h / 2.0, b.w, b.h / 2.0 - 2.0);
        if i == 3 && app.params.eq_on.value() {
            // the slider positions in miniature
            let bw = 7.0;
            let start = b.x + (b.w - bw * spec::EQ_BANDS as f32) / 2.0;
            let (mid, half) = (sub.cy(), sub.h / 2.0 - 3.0);
            p.fill(Rect::new(start, mid - 0.5, bw * spec::EQ_BANDS as f32, 1.0), rgba(255, 255, 255, 50));
            for (k, f) in app.params.eq.iter().take(spec::EQ_BANDS).enumerate() {
                let d = (f.value() - 0.5) * 2.0 * half;
                let bar = Rect::new(start + k as f32 * bw + 1.5, mid - d.max(0.0), bw - 3.0, d.abs().max(1.5));
                p.rrect(bar, 1.0, rgba(236, 238, 244, 220));
            }
        } else if i == 3 {
            p.text_in(Font::Bold, 7.0, "BYPASSED", sub, 0.5, 0.5, DIM);
        } else if i == 0 || i == 4 {
            let fx = if i == 0 { &app.params.pre } else { &app.params.post };
            let dw = ((b.w - 12.0) / fx.len() as f32).min(30.0);
            let start = b.x + (b.w - dw * fx.len() as f32) / 2.0;
            for (k, f) in fx.iter().enumerate() {
                let d = Rect::new(start + k as f32 * dw + 3.0, sub.y + 3.0, dw - 6.0, sub.h - 6.0);
                p.rrect(d, 3.0, if f.on.value() { rgba(236, 238, 244, 200) } else { rgba(255, 255, 255, 50) });
            }
        } else {
            let s = if i == 1 {
                let c = app.params.channel.value();
                let ch = spec::CHANNELS[c.clamp(0, spec::LAST_CHANNEL) as usize];
                // the selected head's own BRIGHT: the MYNA's selected channel's, none on the ORIOLE, the NIGHTJAR or the SILVERBIRD
                let bright = if c == spec::MYNA_NORMAL {
                    app.params.myna_bright.value()
                } else if c == spec::MYNA_OVERDRIVE {
                    app.params.myna_od_bright.value()
                } else {
                    if spec::is_onyx(c) { app.params.onyx_switches[0].value() } else if spec::is_ibis(c) { c > spec::IBIS_CH1 && app.params.ibis_selects[spec::ibis::BRIGHT + (c - spec::IBIS_CH1) as usize - 1].value() > 0 } else if spec::is_falcon(c) { c <= spec::FALCON_CH2 && app.params.falcon_switches[spec::falcon::BRIGHT + (c - spec::FALCON_CH1) as usize].value() } else { !spec::is_oriole(c) && !spec::is_nightjar(c) && !spec::is_silverbird(c) && app.params.bright.value() }
                };
                if bright { format!("{ch} · BRIGHT") } else { ch.to_string() }
            } else if !app.params.cab_on.value() {
                "BYPASSED".to_string()
            } else if app.params.channel.value() == spec::ACOUSTIC {
                "MIC ONLY".to_string()
            } else {
                spec::CAB_MODELS[app.params.cab_model.value().clamp(0, 3) as usize].to_string()
            };
            p.text_in(Font::Bold, 7.0, &s, sub, 0.5, 0.5, DIM);
        }
        if i + 1 < PAGES.len() {
            p.text_in(Font::Bold, 12.0, "→", Rect::new(b.right(), b.y, gap, b.h), 0.5, 0.5, with_alpha(ACCENT, 120));
        }
        app.hits.push((b, Hit::Tab(i)));
    }
    let sr = app.shared.sample_rate.load(Ordering::Relaxed);
    let status = if let Some(a) = &app.audio {
        if a.host.running() { format!("{}  ·  CPU {:.0}%", a.host.status(), app.shared.cpu.load(Ordering::Relaxed) * 100.0) } else { a.error.clone().unwrap_or_else(|| a.host.status()) }
    } else if sr > 0.0 {
        format!("{:.1} kHz · {} smp · CPU {:.0}%", sr / 1000.0, app.shared.block_size.load(Ordering::Relaxed), app.shared.cpu.load(Ordering::Relaxed) * 100.0)
    } else {
        "audio stopped".to_string()
    };
    let st = Rect::new(tx + total + 20.0, ROW1, w - (tx + total + 20.0) - 24.0, ROW2);
    let status = if app.software_render() { format!("{status}  ·  CPU rendering (no GPU)") } else { status };
    let bad = app.audio.as_ref().is_some_and(|a| !a.host.running());
    p.text_fit(Font::Regular, 7.5, &status, st, 1.0, if bad { rgb(230, 120, 90) } else { DIM });
    knob_tooltips(app, p);
}

// ===================================================================== pedal pages

const SLATE: Color = [42.0 / 255.0, 45.0 / 255.0, 50.0 / 255.0, 1.0];
const INK: Color = [34.0 / 255.0, 36.0 / 255.0, 42.0 / 255.0, 225.0 / 255.0];

/// Accent colours matching the pastel enclosures.
fn accent(id: &str) -> Color {
    match id {
        "comp" => rgb(227, 180, 179),
        "od" => rgb(173, 211, 196),
        "dist" => rgb(152, 191, 213),
        "fuzz" => rgb(222, 204, 153),
        "doubler" => rgb(220, 180, 188),
        "chorus" => rgb(157, 209, 205),
        "phaser" => rgb(234, 174, 147),
        "delay" => rgb(217, 204, 186),
        _ => rgb(182, 174, 216),
    }
}

/// Width of a small pedal at this pedal's height: concept measurements are fractions of it.
fn unit(b: Rect) -> f32 {
    b.h * 200.0 / 360.0
}

fn knob_size(b: Rect) -> f32 {
    unit(b) * 0.24
}

/// Knobs in two rows: small pedals 2 per row (odd one centred), wide pedals 4 per row.
fn knob_center(sp: &EffectSpec, b: Rect, k: usize) -> (f32, f32) {
    let n = sp.params.len();
    let per_row = if sp.wide { 4 } else { 2 };
    let (row, col) = (k / per_row, k % per_row);
    let in_row = per_row.min(n - row * per_row);
    let cx = if sp.wide {
        b.x + b.w * (0.5 + (col as f32 - (in_row as f32 - 1.0) / 2.0) * 0.2)
    } else {
        b.x + b.w * if in_row == 1 { 0.5 } else if col == 0 { 0.28 } else { 0.72 }
    };
    (cx, b.y + b.h * (0.095 + row as f32 * 0.18))
}

struct PedalLayout {
    bodies: Vec<Rect>,
    scale: f32,
    divider_y: f32,
}

fn pedal_layout(specs: &[EffectSpec], area: Rect) -> PedalLayout {
    // concept proportions: a small pedal is ~12% of the page width with ~0.9 pedal-widths between
    // pedals; the five-pedal effects page tightens the gaps so its pedals stay about the same size
    let (base_h, small_w, wide_w, top, bottom) = (360.0, 200.0, 390.0, 100.0, 124.0);
    let gap = if specs.len() > 4 { 120.0 } else { 176.0 };
    let total: f32 = specs.iter().map(|e| if e.wide { wide_w } else { small_w }).sum::<f32>() + gap * (specs.len() - 1) as f32;
    let s = ((area.w - 100.0) / total).min((area.h - top - bottom) / base_h).min(0.117 * area.w / small_w).clamp(0.45, 1.45);
    let mut x = area.x + (area.w - total * s) / 2.0;
    let y = area.y + top + (area.h - top - bottom - base_h * s) / 2.0;
    let bodies = specs
        .iter()
        .map(|e| {
            let w = if e.wide { wide_w } else { small_w } * s;
            let b = Rect::new(x, y, w, base_h * s);
            x += w + gap * s;
            b
        })
        .collect();
    PedalLayout { bodies, scale: s, divider_y: y + base_h * s + 30.0 * s }
}

/// The enclosure: side chrome ports cut from the concept, then the pastel body over them.
fn enclosure(app: &App, p: &mut Painter, sp: &EffectSpec, b: Rect) {
    let u = unit(b);
    let (left, right) = (app.tex("port_left.png"), app.tex("port_right.png"));
    let sz = |t: TexId| p.tex_sizes[t.0];
    let py = b.y + b.h * 0.44;
    let (lw0, lh0) = sz(left);
    let (lw, lh) = (u * 0.069, u * 0.069 * lh0 as f32 / lw0 as f32);
    p.image(left, Rect::new(b.x - lw + 1.0, py - lh / 2.0, lw, lh));
    let (rw0, rh0) = sz(right);
    let (rw, rh) = (u * 0.064, u * 0.064 * rh0 as f32 / rw0 as f32);
    p.image(right, Rect::new(b.right() - 1.0, py - rh / 2.0, rw, rh));
    p.image(app.tex(&format!("pastel_{}.png", sp.id)), b);
}

fn footswitch_rect(sp: &EffectSpec, b: Rect, second: bool) -> Rect {
    let u = unit(b);
    let fs = u * 0.29;
    let cx = if sp.has_tap { b.x + b.w * if second { 0.7 } else { 0.3 } } else { b.cx() };
    Rect::centered(cx, b.y + b.h * 0.755, fs, fs)
}

fn led_rect(sp: &EffectSpec, b: Rect, second: bool) -> Rect {
    let u = unit(b);
    let s = u * 0.085;
    let cx = if sp.has_tap { b.x + b.w * if second { 0.7 } else { 0.3 } } else { b.cx() };
    Rect::centered(cx, b.y + b.h * 0.615, s, s)
}

fn pedal_page(app: &mut App, p: &mut Painter, area: Rect, post: bool) {
    let specs: &[EffectSpec] = if post { &spec::POST } else { &spec::PRE };
    let (title, subtitle) = if post {
        ("POST EFFECTS", "Stereo doubler, modulation, delay and reverb after the cab — delay and reverb tails ring out when switched off")
    } else {
        ("PRE-AMP PEDALS", "Dynamics and drive in front of the amp — click a footswitch to engage, drag knobs (Shift = fine, double-click = reset)")
    };
    let lay = pedal_layout(specs, area);
    let s = lay.scale;

    p.fill(area, SLATE);
    p.text(Font::Semibold, 15.0, title, 30.0, area.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, subtitle, 33.0, area.y + 52.0, rgba(205, 210, 220, 150));

    // GPU soft shadows (light from the upper left: twice as far right as down), cached per layout:
    // the pedals with their ports on the slate, then knobs and footswitches on the pedal lids
    let u = unit(lay.bodies[0]);
    let key = layout_key(area, post as u64);
    let bodies = lay.bodies.clone();
    p.shadow(
        0,
        key,
        [
            ShadowTerm { dx: u * 0.024, dy: u * 0.012, blur: u * 0.015, strength: 0.6 },
            ShadowTerm { dx: u * 0.14, dy: u * 0.07, blur: u * 0.1, strength: 0.5 },
            ShadowTerm { dx: u * 0.32, dy: u * 0.16, blur: u * 0.32, strength: 0.4 },
        ],
        |op| {
            for (sp, b) in specs.iter().zip(&bodies) {
                enclosure(app, op, sp, *b);
            }
        },
        None,
    );
    for (sp, b) in specs.iter().zip(&lay.bodies) {
        enclosure(app, p, sp, *b);
    }
    let parts = |op: &mut Painter| {
        for (sp, b) in specs.iter().zip(&bodies) {
            let ks = knob_size(*b);
            for k in 0..sp.params.len() {
                let (cx, cy) = knob_center(sp, *b, k);
                op.image(app.tex(&format!("knob_{}.png", sp.id)), Rect::centered(cx, cy, ks, ks));
            }
            let fs = app.tex(&format!("footswitch_{}.png", sp.id));
            op.image(fs, footswitch_rect(sp, *b, false));
            if sp.has_tap {
                op.image(fs, footswitch_rect(sp, *b, true));
            }
        }
    };
    let lids = |op: &mut Painter| {
        for (sp, b) in specs.iter().zip(&bodies) {
            op.image(app.tex(&format!("pastel_{}.png", sp.id)), *b);
        }
    };
    p.shadow(
        1,
        key,
        [
            ShadowTerm { dx: u * 0.03, dy: u * 0.015, blur: u * 0.012, strength: 0.75 },
            ShadowTerm { dx: u * 0.14, dy: u * 0.07, blur: u * 0.06, strength: 0.65 },
            ShadowTerm { dx: u * 0.24, dy: u * 0.12, blur: u * 0.16, strength: 0.4 },
        ],
        parts,
        Some(&lids),
    );

    for (i, (sp, b)) in specs.iter().zip(&lay.bodies).enumerate() {
        let b = *b;
        let params = app.params.clone();
        let fx = if post { &params.post[i] } else { &params.pre[i] };
        let on = fx.on.value();
        print(p, sp, b, s);

        let ks = knob_size(b);
        let img = app.tex(&format!("knob_{}.png", sp.id));
        for k in 0..sp.params.len() {
            let (cx, cy) = knob_center(sp, b, k);
            let kn = if post { Knob::Post(i, k) } else { Knob::Pre(i, k) };
            knob(app, p, Rect::centered(cx, cy, ks, ks), kn, img, KnobLook { pointer_to: 0.44, ticks: None, baked_shadow: true });
        }

        let fs_img = app.tex(&format!("footswitch_{}.png", sp.id));
        let dot = app.tex(&format!("led_off_{}.png", sp.id));
        let stomp = Hit::Stomp(post, i);
        let fr = footswitch_rect(sp, b, false);
        p.image(fs_img, if pressed(app, stomp) { fr.inflate(-2.0, -2.0) } else { fr });
        app.hits.push((fr.inflate(10.0, 10.0), stomp));
        led_glow(app, p, led_rect(sp, b, false), on, dot, None);
        if sp.has_tap {
            let tr = footswitch_rect(sp, b, true);
            p.image(fs_img, if pressed(app, Hit::Tap) { tr.inflate(-2.0, -2.0) } else { tr });
            app.hits.push((tr.inflate(10.0, 10.0), Hit::Tap));
            let period = spec::delay_time_ms(fx.knobs[0].value()).max(1.0) as u128;
            let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() % period < 70).unwrap_or(false);
            led_glow(app, p, led_rect(sp, b, true), blink, dot, Some(rgb(120, 255, 150)));
        }
    }

    // divider and caption row
    let r = area;
    p.fill(Rect::new(40.0, lay.divider_y, r.w - 80.0, 1.0), rgba(255, 255, 255, 40));
    let mut slots = vec![0.0; specs.len()];
    for i in 0..specs.len() {
        let cx = lay.bodies[i].cx();
        let left = if i > 0 { cx - lay.bodies[i - 1].cx() } else { 2.0 * (cx - 20.0) };
        let right = if i + 1 < specs.len() { lay.bodies[i + 1].cx() - cx } else { 2.0 * (r.w - 20.0 - cx) };
        slots[i] = left.min(right) * 0.92;
    }
    let mut cs = (r.w / 80.0).clamp(11.0, 22.0);
    for (i, sp) in specs.iter().enumerate() {
        cs = cs.min(20.0 * slots[i] / text::measure(Font::Bold, 20.0, sp.caption));
    }
    let cs = cs.max(6.0);
    let ch = text::line_metrics(Font::Bold, cs).height() * 1.1;
    for (i, sp) in specs.iter().enumerate() {
        let b = lay.bodies[i];
        let on = if post { app.params.post[i].on.value() } else { app.params.pre[i].on.value() };
        let cr = Rect::new(b.cx() - slots[i] / 2.0, lay.divider_y + 12.0, slots[i], ch);
        p.text_in(Font::Bold, cs, sp.caption, cr, 0.5, 0.5, if on { rgb(245, 246, 248) } else { rgba(245, 246, 248, 105) });
        if on {
            let uw = (b.w * 0.3).min(46.0 * s);
            p.rrect(Rect::new(b.cx() - uw / 2.0, cr.bottom() + 4.0 * s, uw, (3.0 * s).max(2.0)), 1.5 * s, accent(sp.id));
        }
    }
}

/// Text printed on the lid: knob labels, the pedal name, ON/TAP.
fn print(p: &mut Painter, sp: &EffectSpec, b: Rect, s: f32) {
    let u = unit(b);
    let kf = (6.75 * s).max(5.6);
    let ks = knob_size(b);
    // drawn at 80% size but letter-spaced out to the width the label has at full size
    for (k, ps) in sp.params.iter().enumerate() {
        let (cx, cy) = knob_center(sp, b, k);
        let width = text::measure(Font::Semibold, kf, ps.name);
        let top = cy + ks / 2.0 + (text::line_metrics(Font::Semibold, kf).height() - text::line_metrics(Font::Semibold, kf * 0.8).height()) / 2.0 + kf * 0.75;
        p.text_spaced(Font::Semibold, kf * 0.8, ps.name, cx - width / 2.0, top, width, INK);
    }
    let _ = u;

    // the pedal name: one bold line, or two lines with the top word in the regular weight. Every pedal
    // on both pages uses GREEN DRIVE's size (two lines fitted to a small pedal), so the names match;
    // a name only shrinks below it if it couldn't otherwise fit its own pedal.
    let words: Vec<&str> = sp.name.splitn(2, ' ').collect();
    let name_r = Rect::new(b.x + b.w * 0.08, b.y + b.h * 0.405, b.w * 0.84, b.h * 0.155);
    let fonts: Vec<Font> = if words.len() == 2 { vec![Font::Regular, Font::Bold] } else { vec![Font::Bold] };
    let mut nf = pedal_name_size(b);
    for (w, f) in words.iter().zip(&fonts) {
        nf = nf.min(20.0 * name_r.w / text::measure(*f, 20.0, w));
    }
    let nf = nf.max(8.0);
    let lh = text::line_metrics(Font::Bold, nf).height() * 0.9;
    let mut ny = name_r.y + (name_r.h - lh * words.len() as f32) / 2.0;
    for (w, f) in words.iter().zip(&fonts) {
        p.text_in(*f, nf, w, Rect::new(b.x, ny, b.w, lh), 0.5, 0.5, INK);
        ny += lh;
    }

    if sp.has_tap {
        let lf = (7.5 * s).max(6.0);
        let ly = b.y + b.h * 0.615;
        p.text_in(Font::Bold, lf, "ON", Rect::new(b.x + b.w * 0.3 + 10.0 * s, ly - lf, 60.0, lf * 2.0), 0.0, 0.5, INK);
        p.text_in(Font::Bold, lf, "TAP", Rect::new(b.x + b.w * 0.7 + 10.0 * s, ly - lf, 60.0, lf * 2.0), 0.0, 0.5, INK);
    }
}

/// Font size of "GREEN DRIVE" (two lines) fitted to a small pedal of this height: the size every
/// pedal name uses.
fn pedal_name_size(b: Rect) -> f32 {
    let s = b.h / 360.0;
    let small_w = unit(b);
    let name_w = small_w * 0.84;
    let name_h = b.h * 0.155;
    let lh_unit = text::line_metrics(Font::Bold, 1.0).height();
    let mut nf = (28.0 * s).min(name_h / (2.0 * lh_unit * 0.9));
    for (w, f) in [("GREEN", Font::Regular), ("DRIVE", Font::Bold)] {
        nf = nf.min(20.0 * name_w / text::measure(f, 20.0, w));
    }
    nf
}

/// The concept's LED: the unlit dot, or its glow (3x the LED size) when lit; `tint` recolours the glow.
fn led_glow(app: &App, p: &mut Painter, r: Rect, on: bool, off: TexId, tint: Option<Color>) {
    if !on {
        p.image(off, r);
        return;
    }
    let glow = app.tex("led_glow.png");
    p.image_tinted(glow, r.inflate(r.w, r.h), tint.unwrap_or([1.0; 4]));
}

fn layout_key(area: Rect, extra: u64) -> u64 {
    ((area.w as u64) << 40) ^ ((area.h as u64) << 20) ^ ((area.y as u64) << 8) ^ extra
}

// ===================================================================== amp page

fn tolex_box(app: &App, p: &mut Painter, r: Rect, scale: f32) {
    box_shadow(p, r, 18.0, 160, 6.0, 10.0);
    p.tile(app.tex("tolex.jpg"), r, scale, 18.0);
    p.grad(r, 18.0, rgba(255, 255, 255, 50), rgba(0, 0, 0, 90));
    p.rrect_stroke(r.inflate(-8.0, -8.0), 12.0, 1.5, with_alpha(ACCENT, 160));
    for (cx, cy) in [(r.x, r.y), (r.right() - 30.0, r.y), (r.x, r.bottom() - 30.0), (r.right() - 30.0, r.bottom() - 30.0)] {
        let c = Rect::new(cx, cy, 30.0, 30.0);
        p.grad(c, 9.0, rgb(230, 230, 225), rgb(90, 90, 95));
        p.ellipse(Rect::new(cx + 12.0, cy + 12.0, 6.0, 6.0), rgb(60, 60, 60));
    }
}

/// Cabinet width relative to the head in the stack render.
const AMP_CAB_W: f32 = 1.15;

/// The amp page: the head that plays the current channel (the Onyx, the KESTREL K-800 when one of its
/// inputs is the channel, the WREN on the acoustic channel, the ORIOLE on its CLEAN and DIRTY), and the selector
/// between them.
fn amp_page(app: &mut App, p: &mut Painter, r: Rect) {
    let head = spec::head_of(app.params.channel.value());
    match head {
        spec::HEAD_K800 => kestrel_page(app, p, r),
        spec::HEAD_WREN => wren_page(app, p, r),
        spec::HEAD_ORIOLE => oriole_page(app, p, r),
        spec::HEAD_MYNA => myna_page(app, p, r),
        spec::HEAD_NIGHTJAR => nightjar_page(app, p, r),
        spec::HEAD_SILVERBIRD => silverbird_page(app, p, r),
        spec::HEAD_IBIS => ibis_page(app, p, r),
        spec::HEAD_FALCON => falcon_page(app, p, r),
        _ => onyx_page(app, p, r),
    }
    head_select(app, p, r, head);
}

/// The heads offered by the amp page's HEAD dropdown, in `spec::HEAD_*` order: (name, blurb, faceplate image).
const HEADS: [(&str, &str, &str); 9] = [
    ("ONYX", "2-channel lead, Mesa/Boogie Mark IIC+", "onyx_head.png"),
    ("KESTREL K-800", "Lead head, Marshall JCM800 2203", "kestrel_head.png"),
    ("WREN", "Acoustic guitar simulator (original design)", "wren_head.png"),
    ("ORIOLE-100", "2-channel, Orange Rockerverb 100", "oriole_head.png"),
    ("MYNA", "2-channel lead, Soldano SLO-100", "myna_head.png"),
    ("NIGHTJAR", "Three-channel 100 W, EVH 5150III 6L6", "nightjar_head.png"),
    ("SILVERBIRD", "Three-channel 100 W, Mesa Dual Rectifier", "silverbird_head.png"),
    ("IBIS", "4-channel, Bogner Ecstasy 104BV", "ibis_head.png"),
    ("FALCON", "4-channel 100 W, Diezel VH4", "falcon_head.png"),
];

/// A head's faceplate shrunk to fit `b` (aspect kept, centred), on a dark well.
fn head_thumb(app: &App, p: &mut Painter, b: Rect, img: &str) {
    p.rrect(b, 3.0, rgb(16, 16, 18));
    let (iw, ih) = app.tex_size(img);
    let s = ((b.w - 4.0) / iw).min((b.h - 4.0) / ih);
    let head = Rect::new(b.cx() - iw * s / 2.0, b.cy() - ih * s / 2.0, iw * s, ih * s);
    p.image(app.tex(img), head);
    if img == "onyx_head.png" {
        // the ONYX's panel is bare: its knobs, faders, toggles and lamp
        let mut put = |img: &str, f: (f32, f32), w: f32, h: f32| p.image(app.tex(img), Rect::centered(head.x + head.w * f.0, head.y + head.h * f.1, head.w * w, head.w * h));
        for fx in X_KNOB_X {
            put("onyx_knob.png", (fx, X_ROW_Y), X_KNOB_TEX_D, X_KNOB_TEX_D);
            put("onyx_pointer.png", (fx, X_ROW_Y), X_KNOB_TEX_D, X_KNOB_TEX_D);
        }
        for fx in X_FADER_X {
            put("onyx_thumb.png", (fx, (X_FADER_Y.0 + X_FADER_Y.1) / 2.0), X_THUMB.0, X_THUMB.1);
        }
        put("onyx_lamp_on.png", X_LAMP, X_LAMP_D, X_LAMP_D);
        put("onyx_toggle_mid.png", X_EQ, X_TOGGLE_D, X_TOGGLE_D);
        for f in [X_STANDBY, X_POWER] {
            put("onyx_toggle_up.png", f, X_TOGGLE_D, X_TOGGLE_D);
        }
    } else if img == "wren_head.png" {
        // the WREN's knobs too
        let kd = head.w * W_KNOB_TEX_D;
        for i in 0..7 {
            p.image(app.tex(W_KNOB_IMG[i]), Rect::centered(head.x + head.w * W_KNOB_X[i], head.y + head.h * W_KNOB_Y[i], kd, kd));
        }
    } else if img == "oriole_head.png" {
        // the ORIOLE's panel is cleared too: its knobs and caps, toggles and lamp
        for i in 0..10 {
            let c = (head.x + head.w * O_KNOB_X[i], head.y + head.h * O_KNOB_Y[i]);
            let kd = head.w * O_KNOB_TEX_D[i];
            p.image(app.tex(O_KNOB_IMG[i]), Rect::centered(c.0, c.1, kd, kd));
            let cd = head.w * O_CAP_D[i];
            p.image(app.tex(O_CAP_IMG[i]), Rect::centered(c.0, c.1, cd, cd));
        }
        let put = |p: &mut Painter, img: &str, f: (f32, f32), d: f32| p.image(app.tex(img), Rect::centered(head.x + head.w * f.0, head.y + head.h * f.1, head.w * d, head.w * d));
        put(p, "oriole_lamp_on.png", O_LAMP, O_LAMP_D);
        put(p, "oriole_power.png", O_POWER, O_POWER_D);
        put(p, "oriole_standby.png", O_STANDBY, O_STANDBY_D);
    } else if img == "myna_head.png" {
        // the MYNA's panel is cleared too: its knobs, toggles and lamp
        let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);
        let put = |p: &mut Painter, img: &str, c: (f32, f32), d: f32| p.image(app.tex(img), Rect::centered(c.0, c.1, head.w * d, head.w * d));
        for i in 0..10 {
            put(p, M_KNOB_IMG[i], at((M_KNOB_X[i], M_KNOB_Y[i])), M_KNOB_TEX_D);
        }
        put(p, "myna_channel_down.png", at(M_CHANNEL), M_CHANNEL_D);
        for (j, fx) in M_RIGHT_X.iter().enumerate() {
            let (img, d) = if j == 2 { ("myna_lamp_on.png", M_LAMP_D) } else { (if j >= 3 { "myna_toggle_up.png" } else { "myna_toggle_down.png" }, M_TOGGLE_D) };
            put(p, img, at((*fx, M_ROW_Y)), d);
        }
    } else if img == "nightjar_head.png" {
        // the NIGHTJAR's knobs and print are in the render; light its LEAD channel's SELECT
        let c = (head.x + head.w * N_SELECT_X[2], head.y + head.h * N_SELECT_Y);
        p.image(app.tex("nightjar_select3.png"), Rect::centered(c.0, c.1, head.w * N_SELECT_D, head.w * N_SELECT_D));
    } else if img == "silverbird_head.png" {
        // the SILVERBIRD's panel is bare: its knobs, toggles and lamps, on channel 3
        let mut put = |img: &str, f: (f32, f32), d: f32| p.image(app.tex(img), Rect::centered(head.x + head.w * f.0, head.y + head.h * f.1, head.w * d, head.w * d));
        for f in S_KNOBS {
            put("silverbird_knob.png", f, S_KNOB_TEX_D);
            put("silverbird_pointer.png", f, S_KNOB_TEX_D);
        }
        for f in S_MODE.into_iter().chain(S_WATT).chain([S_POWER, S_STANDBY]) {
            put("silverbird_toggle_up.png", f, S_TOGGLE_D);
        }
        for (i, f) in S_LED.into_iter().enumerate() {
            put(if i == 2 { "silverbird_led_on.png" } else { "silverbird_led_off.png" }, f, S_LED_D);
        }
        put("silverbird_lamp_on.png", S_LAMP, S_LAMP_D);
    } else if img == "ibis_head.png" {
        // the IBIS's panel is bare: its knobs, toggles and lamps, on channel 3
        let mut put = |img: &str, f: (f32, f32), d: f32| p.image(app.tex(img), Rect::centered(head.x + head.w * f.0, head.y + head.h * f.1, head.w * d, head.w * d));
        for fx in I_KNOB_X {
            put("ibis_knob.png", (fx, I_KNOB_Y), I_KNOB_TEX_D);
            put("ibis_pointer.png", (fx, I_KNOB_Y), I_KNOB_TEX_D);
        }
        for fx in I_LAMP_X[2] {
            put(I_LAMP_ON[2], (fx, I_LAMP_Y), I_LAMP_D);
        }
        put(I_LAMP_ON[2], I_JEWEL, I_LAMP_D * 1.75);
    } else if img == "falcon_head.png" {
        // the FALCON's knobs are in the render; their pointers and channel 3's lamp
        let mut put = |img: &str, f: (f32, f32), d: f32| p.image(app.tex(img), Rect::centered(head.x + head.w * f.0, head.y + head.h * f.1, head.w * d, head.w * d));
        for i in 0..spec::FALCON_KNOBS.len() {
            let (f, d) = falcon_knob_at(i);
            put("falcon_pointer.png", f, d);
        }
        put("falcon_lamp.png", (F_KNOB_0.0 + 2.0 * F_KNOB_DX, F_LAMP_Y), F_LAMP_D);
    }
}

/// The HEAD dropdown at the top right of the amp page: the current head's thumbnail and name, opening into a
/// list of every head with a larger thumbnail.
fn head_select(app: &mut App, p: &mut Painter, r: Rect, cur: usize) {
    let (bw, bh) = (236.0, 30.0);
    let br = Rect::new(r.right() - 30.0 - bw, r.y + 16.0, bw, bh);
    let open = app.head_menu;
    p.text_in(Font::Bold, 8.0, "HEAD", Rect::new(br.x - 60.0, br.y, 52.0, bh), 1.0, 0.5, DIM);
    let bg = if open { rgb(51, 51, 54) } else if hot(app, Hit::HeadMenu) { rgb(41, 41, 44) } else { rgb(27, 27, 30) };
    p.rrect(br, 6.0, bg);
    p.rrect_stroke(br, 6.0, 1.0, with_alpha(ACCENT, 110));
    let (name, _, img) = HEADS[cur];
    head_thumb(app, p, Rect::new(br.x + 4.0, br.y + 4.0, 56.0, bh - 8.0), img);
    p.text_fit(Font::Bold, 9.5, name, Rect::new(br.x + 68.0, br.y, bw - 96.0, bh), 0.0, TEXT);
    p.text_in(Font::Bold, 10.5, if open { "▴" } else { "▾" }, Rect::new(br.right() - 26.0, br.y, 20.0, bh), 0.5, 0.5, ACCENT);
    app.hits.push((br, Hit::HeadMenu));
    if !open {
        return;
    }

    let row = 52.0;
    let mw = 320.0;
    let notice = wrap_lines(Font::Regular, NOTICE_PT, TRADEMARK_NOTICE, mw - 28.0);
    let foot = 14.0 + notice.len() as f32 * NOTICE_LINE;
    let m = Rect::new(br.right() - mw, br.bottom() + 4.0, mw, HEADS.len() as f32 * row + 8.0 + foot);
    p.rrect(Rect::new(m.x + 4.0, m.y + 6.0, m.w, m.h), 8.0, rgba(0, 0, 0, 120));
    p.rrect(m, 8.0, rgb(27, 27, 30));
    p.rrect_stroke(m, 8.0, 1.0, rgb(71, 71, 74));
    app.hits.push((m, Hit::Block));
    // the footer: the trademark notice under the list
    let fy = m.y + 4.0 + HEADS.len() as f32 * row + 6.0;
    p.line(m.x + 14.0, fy, m.right() - 14.0, fy, 1.0, rgba(255, 255, 255, 18));
    for (k, line) in notice.iter().enumerate() {
        p.text(Font::Regular, NOTICE_PT, line, m.x + 14.0, fy + 6.0 + k as f32 * NOTICE_LINE, rgba(205, 210, 220, 110));
    }
    for (slot, &i) in spec::HEAD_ORDER.iter().enumerate() {
        let (name, blurb, img) = HEADS[i];
        let hit = Hit::AmpModel(i as u8);
        let ir = Rect::new(m.x + 4.0, m.y + 4.0 + slot as f32 * row, m.w - 8.0, row);
        if i == cur {
            p.rrect(ir, 5.0, rgb(44, 44, 48));
            p.rrect_stroke(ir, 5.0, 1.0, with_alpha(ACCENT, 70));
        } else if hot(app, hit) {
            p.rrect(ir, 5.0, rgb(58, 58, 61));
        }
        head_thumb(app, p, Rect::new(ir.x + 6.0, ir.y + 6.0, 86.0, row - 12.0), img);
        let tx = ir.x + 102.0;
        let tw = ir.right() - tx - 22.0;
        p.text_fit(Font::Bold, 9.5, name, Rect::new(tx, ir.y + 8.0, tw, 18.0), 0.0, if i == cur { rgb(255, 255, 255) } else { TEXT });
        p.text_fit(Font::Regular, 7.5, blurb, Rect::new(tx, ir.y + 26.0, tw, 16.0), 0.0, DIM);
        if i == cur {
            p.text_in(Font::Bold, 9.5, "✓", Rect::new(ir.right() - 22.0, ir.y, 18.0, row), 0.5, 0.5, ACCENT);
        }
        app.hits.push((ir, hit));
    }
}

/// The legal notice at the foot of the HEAD dropdown: the real amps the heads are based on are named only to describe them.
pub(crate) const TRADEMARK_NOTICE: &str = "Marshall, JCM800, Orange, Rockerverb, Soldano, SLO-100, EVH, 5150III, Mesa/Boogie, Mark IIC+, Dual Rectifier, Bogner, Ecstasy, Diezel and VH4 are trademarks or registered trademarks of their respective owners. They are named only to identify the amps whose sound or design was studied. Jwala is not affiliated with or endorsed by them.";
const NOTICE_PT: f32 = 7.0;
const NOTICE_LINE: f32 = 11.0;

/// `s` word-wrapped to lines no wider than `width`.
fn wrap_lines(font: Font, pt: f32, s: &str, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in s.split(' ') {
        let trial = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if !cur.is_empty() && text::measure(font, pt, &trial) > width {
            lines.push(std::mem::replace(&mut cur, w.to_string()));
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

// The ONYX: a two-channel lead head in the Mark IIC+ family (dsp::amp_onyx). The faceplate is the concept render with a
// panel laid out like the real head's (concepts/onyx_final.png); tools/cut_onyx.py builds it and the sprites from
// concepts/onyx_H2_2.png, and prints these positions as fractions of onyx_head.png (diameters and X_THUMB of its width).
/// VOLUME 1, TREBLE, BASS, MIDDLE, MASTER, LEAD DRIVE, LEAD MASTER: `spec::ONYX_KNOBS` order.
const X_KNOB_X: [f32; 7] = [0.1685, 0.2266, 0.2848, 0.3430, 0.4011, 0.4593, 0.5175];
const X_ROW_Y: f32 = 0.2495;
const X_KNOB_TEX_D: f32 = 0.0537;
const X_KNOB_D: f32 = 0.0414;
/// The knobs' PULL names: their row, their lamps left of the knobs' centres (0: a knob that doesn't pull), their size.
const X_PULL_Y: f32 = 0.3082;
const X_PULL_LED_DX: [f32; 7] = [0.0223, 0.0195, 0.0195, 0.0, 0.0189, 0.0189, 0.0223];
const X_PULL_H: f32 = 0.0187;
const X_LED_D: f32 = 0.0066;
/// What each pull is: a `spec::ONYX_SWITCHES` index; LEAD DRIVE's is the channel.
const X_PULL: [Option<u8>; 7] = [Some(0), Some(1), Some(2), None, Some(3), None, Some(4)];
const X_LEAD_PULL: usize = 5;
const X_LAMP: (f32, f32) = (0.5839, 0.1841);
const X_LAMP_D: f32 = 0.0289;
/// The EQ toggle, the distance between its positions and how far right of it their names reach.
const X_EQ: (f32, f32) = (0.5703, 0.2775);
const X_EQ_THROW: f32 = 0.0200;
const X_EQ_W: f32 = 0.0328;
const X_STANDBY: (f32, f32) = (0.8494, 0.2508);
const X_POWER: (f32, f32) = (0.8965, 0.2508);
const X_TOGGLE_D: f32 = 0.0622;
/// The EQ's faders: the thumbs' centres at +12 and -12 dB, and a thumb's size.
const X_FADER_X: [f32; 5] = [0.6453, 0.6827, 0.7202, 0.7577, 0.7951];
const X_FADER_Y: (f32, f32) = (0.2115, 0.2929);
const X_THUMB: (f32, f32) = (0.0212, 0.0319);

/// The head's width relative to the cabinet's: a little over a real Mark IIC+ head's 0.61 (18.5 in on a 30 1/8 in 4x12), to keep the panel readable.
const X_WIDTH: f32 = 0.68;

/// How far from a fader's thumb centre a click still grabs it (px).
pub fn fader_grab(k: Knob, track: Rect) -> f32 {
    if matches!(k, Knob::Onyx(_)) { track.h * 0.265 } else { FADER_THUMB_H / 2.0 + 2.0 }
}

fn onyx_page(app: &mut App, p: &mut Painter, r: Rect) {
    let (xw0, xh0) = app.tex_size("onyx_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let cw = hw * AMP_CAB_W;
    let sw = cw * X_WIDTH;
    let head = Rect::new(r.x + (r.w - sw) / 2.0, r.y + 118.0, sw, sw * xh0 / xw0);
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "ONYX: a two-channel lead head based on the Mesa/Boogie Mark IIC+ — click PULL LEAD to change channel, drag knobs and faders (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = sw / 1.6;
    let key = layout_key(r, 7);
    let (head_t, cab_t) = (app.tex("onyx_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);

    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(235, 238, 245, 150));
    let knob_at = |app: &mut App, p: &mut Painter, i: usize, c: (f32, f32), d: f32, near: f32| {
        let k = Knob::Onyx(i);
        let v = app.params.knob(k).value();
        let td = d * near * X_KNOB_TEX_D / X_KNOB_D;
        let kr = Rect::centered(c.0, c.1, td, td);
        p.image(app.tex("onyx_knob.png"), kr);
        p.image_rotated(app.tex("onyx_pointer.png"), kr, (-150.0 + 300.0 * v).to_radians());
        if hot(app, Hit::Knob(k)) {
            ring(p, c, d * near * 1.06);
        }
        app.hits.push((Rect::centered(c.0, c.1, d, d).inflate(3.0, 3.0), Hit::Knob(k)));
    };

    // the knobs, and their pulls: the printed name and the lamp beside it. A pulled knob stands a little nearer
    let (kd, ld) = (sw * X_KNOB_D, sw * X_LED_D);
    let lead = app.params.channel.value() == spec::ONYX_LEAD;
    for i in 0..X_KNOB_X.len() {
        let (on, hit) = match X_PULL[i] {
            Some(s) => (app.params.onyx_switches[s as usize].value(), Some(Hit::OnyxSwitch(s))),
            None if i == X_LEAD_PULL => (lead, Some(Hit::Channel(if lead { spec::ONYX_RHYTHM } else { spec::ONYX_LEAD } as u8))),
            None => (false, None),
        };
        knob_at(app, p, i, at((X_KNOB_X[i], X_ROW_Y)), kd, if on { 1.07 } else { 1.0 });
        let Some(hit) = hit else { continue };
        let c = at((X_KNOB_X[i], X_PULL_Y));
        let lx = c.0 - sw * X_PULL_LED_DX[i];
        let ph = head.h * X_PULL_H;
        let b = Rect::new(lx - ld, c.1 - ph / 2.0, c.0 + sw * (X_PULL_LED_DX[i] + 0.004) - lx + ld, ph);
        if hot(app, hit) {
            p.rrect(b, 3.0, rgba(255, 255, 255, 34));
        }
        if on {
            p.glow(Rect::centered(lx, c.1, ld * 3.0, ld * 3.0), rgba(255, 45, 30, 130), rgba(255, 45, 30, 0), 0.2);
        }
        p.image(app.tex(if on { "onyx_led_on.png" } else { "onyx_led_off.png" }), Rect::centered(lx, c.1, ld, ld));
        app.hits.push((b, hit));
    }

    // the EQ toggle: a click on a position or its name throws it there
    let td = sw * X_TOGGLE_D;
    let nut = td * 0.36;
    let toggle = |app: &App, p: &mut Painter, c: (f32, f32), pos: i32| {
        p.image(app.tex(["onyx_toggle_up.png", "onyx_toggle_mid.png", "onyx_toggle_down.png"][pos.clamp(0, 2) as usize]), Rect::centered(c.0, c.1, td, td));
    };
    let c = at(X_EQ);
    let eq = app.params.onyx_eq.value();
    toggle(app, p, c, eq);
    let th = head.h * X_EQ_THROW;
    for m in 0..3u8 {
        let hit = Hit::OnyxEq(m);
        let b = Rect::new(c.0 - nut * 0.6, c.1 + (m as f32 - 1.5) * th, nut * 0.6 + sw * X_EQ_W, th);
        if hot(app, hit) {
            let x = c.0 + nut * 0.62;
            p.rrect(Rect::new(x, b.y, b.right() - x, th), 2.0, rgba(255, 255, 255, 34));
        }
        app.hits.push((b, hit));
    }

    // the EQ's faders, each with its value under it while it is touched
    let (tw, fh) = (sw * X_THUMB.0, sw * X_THUMB.1);
    for i in 0..X_FADER_X.len() {
        let k = Knob::Onyx(spec::onyx::EQ + i);
        let (x, y0) = at((X_FADER_X[i], X_FADER_Y.0));
        let y1 = at((0.0, X_FADER_Y.1)).1;
        let v = app.params.knob(k).value();
        p.image(app.tex("onyx_thumb.png"), Rect::centered(x, y1 - v * (y1 - y0), tw, fh));
        app.hits.push((Rect::new(x - tw * 0.65, y0 - fh / 2.0 - 2.0, tw * 1.3, y1 - y0 + fh + 4.0), Hit::Fader(k)));
        app.fader_tracks.push((k, Rect::new(x - 1.0, y0, 2.0, y1 - y0)));
        let held = pressed(app, Hit::Fader(k));
        if held || hot(app, Hit::Fader(k)) {
            let s = (spec::ONYX_KNOBS[spec::onyx::EQ + i].fmt)(v);
            let w = text::measure(Font::Bold, 8.5, &s) + 10.0;
            let b = Rect::new(x - w / 2.0, y1 + fh / 2.0 + 2.0, w, 17.0);
            p.rrect(b, 5.0, rgba(18, 15, 12, if held { 235 } else { 190 }));
            p.text_in(Font::Bold, 8.5, &s, b, 0.5, 0.5, ACCENT);
        }
    }

    // STANDBY, POWER and the pilot lamp, lit while audio runs
    let on = app.audio.is_none() || app.audio_running();
    let c = at(X_STANDBY);
    toggle(app, p, c, if app.params.standby.value() { 2 } else { 0 });
    if hot(app, Hit::Standby) {
        ring(p, c, nut * 1.1);
    }
    app.hits.push((Rect::centered(c.0, c.1, nut * 1.2, td * 0.95), Hit::Standby));
    let c = at(X_POWER);
    toggle(app, p, c, if on { 0 } else { 2 });
    let (lc, d) = (at(X_LAMP), sw * X_LAMP_D);
    if app.audio.is_some() {
        if hot(app, Hit::Power) {
            ring(p, c, nut * 1.1);
        }
        app.hits.push((Rect::centered(c.0, c.1, nut * 1.2, td * 0.95), Hit::Power));
        app.hits.push((Rect::centered(lc.0, lc.1, d, d), Hit::Power));
    }
    if on {
        p.glow(Rect::centered(lc.0, lc.1, d * 2.2, d * 2.2), rgba(255, 40, 30, 110), rgba(255, 40, 30, 0), 0.2);
    }
    p.image(app.tex(if on { "onyx_lamp_on.png" } else { "onyx_lamp_off.png" }), Rect::centered(lc.0, lc.1, d, d));

    // the rear panel's SIMUL / CLASS A switch, PRESENCE and REVERB, on a strip above the head
    let y = r.y + 78.0;
    p.text_in(Font::Bold, 7.5, "REAR PANEL", Rect::new(33.0, y, 70.0, 20.0), 0.0, 0.5, DIM);
    let class_a = app.params.onyx_switches[5].value();
    let mut x = rear_switch(app, p, 33.0 + 84.0, y, "POWER AMP", ["SIMUL", "CLASS A"], class_a, Hit::OnyxSwitch(5));
    for i in [spec::onyx::PRESENCE, spec::onyx::REVERB] {
        let name = spec::ONYX_KNOBS[i].name;
        let lw = text::measure(Font::Bold, 7.5, name) + 8.0;
        p.text_in(Font::Bold, 7.5, name, Rect::new(x, y, lw, 20.0), 0.0, 0.5, rgb(196, 200, 208));
        knob_at(app, p, i, (x + lw + 17.0, y + 10.0), 32.0, 1.0);
        x += lw + 34.0 + 20.0;
    }
}

// ------------------------------------------------------------------ KESTREL K-800

// The faceplate is the concept render itself (tools/gen_kestrel_panel.py, cut by tools/cut_kestrel.py), with
// every knob, jack, toggle and the jewel as drawn; the page only adds what moves. Positions are fractions of
// kestrel_head.png, as printed by tools/cut_kestrel.py.
/// PRESENCE BASS MIDDLE TREBLE MASTER PREAMP VOLUME.
/// Each knob's pivot: the centre of its skirt and of its printed scale (tools/kestrel_scale.py).
const K_KNOB_X: [f32; 7] = [0.2883, 0.3584, 0.4249, 0.4926, 0.5585, 0.6225, 0.6875];
const K_KNOB_Y: f32 = 0.7125;
const K_KNOB_D: f32 = 0.0557;
const K_JACK_HIGH: (f32, f32) = (0.1053, 0.7494);
const K_BRIGHT: (f32, f32) = (0.1627, 0.7494);
const K_JACK_LOW: (f32, f32) = (0.2206, 0.7494);
const K_STANDBY: (f32, f32) = (0.7483, 0.7177);
const K_POWER: (f32, f32) = (0.8131, 0.7177);
const K_JEWEL: (f32, f32) = (0.8857, 0.7086);
/// Patches of the render with the switch in its other position (BRIGHT and both toggles down, jewel unlit).
const K_BRIGHT_PATCH: [f32; 4] = [0.1469, 0.7154, 0.1785, 0.7834];
const K_STANDBY_PATCH: [f32; 4] = [0.7209, 0.6587, 0.7757, 0.7766];
const K_POWER_PATCH: [f32; 4] = [0.7857, 0.6587, 0.8404, 0.7766];
const K_JEWEL_PATCH: [f32; 4] = [0.8594, 0.6519, 0.9121, 0.7653];
/// Jack bore diameter, as a fraction of the head's width.
const K_JACK_D: f32 = 0.0135;
/// The head's width relative to the Onyx head's (it is a taller box).
const K_WIDTH: f32 = 0.9;

/// The knob under each of the seven knobs: VOLUME is the rig's OUTPUT level.
fn k800_knob(i: usize) -> Knob {
    if i < spec::K800_KNOBS.len() { Knob::Amp(spec::K800_KNOBS[i].0) } else { Knob::Global(2) }
}

fn kestrel_page(app: &mut App, p: &mut Painter, r: Rect) {
    let (kw0, kh0) = app.tex_size("kestrel_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let kw = hw * K_WIDTH;
    let head = Rect::new(r.x + (r.w - kw) / 2.0, r.y + 96.0, kw, kw * kh0 / kw0);
    let cw = hw * AMP_CAB_W;
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);
    let patch = |b: [f32; 4]| Rect::new(head.x + head.w * b[0], head.y + head.h * b[1], head.w * (b[2] - b[0]), head.h * (b[3] - b[1]));

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "KESTREL K-800: a 100 W single-channel master-volume lead head based on the Marshall JCM800 2203 — click a jack for the HIGH or LOW input, drag knobs (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = kw / 1.6;
    let key = layout_key(r, 8);
    let (head_t, cab_t) = (app.tex("kestrel_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);
    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(255, 255, 255, 110));

    // the knobs are the render's own; a pointer shows where each is set
    let kd = kw * K_KNOB_D;
    for (i, fx) in K_KNOB_X.iter().enumerate() {
        let k = k800_knob(i);
        let c = at((*fx, K_KNOB_Y));
        let v = app.params.knob(k).value();
        let ang = (-150.0 + 300.0 * v - 90.0f32).to_radians();
        let (p0, p1) = (kd * 0.12, kd * 0.47);
        let (x0, y0, x1, y1) = (c.0 + ang.cos() * p0, c.1 + ang.sin() * p0, c.0 + ang.cos() * p1, c.1 + ang.sin() * p1);
        let w = (kd * 0.045).max(1.6);
        p.line(x0, y0, x1, y1, w + 2.0, rgba(0, 0, 0, 170));
        p.line(x0, y0, x1, y1, w, rgb(250, 248, 240));
        let kr = Rect::centered(c.0, c.1, kd, kd);
        if hot(app, Hit::Knob(k)) {
            ring(p, c, kd * 1.12);
        }
        app.hits.push((kr.inflate(6.0, 6.0), Hit::Knob(k)));
    }

    // input jacks: the selected one has the guitar's plug in it
    let ch = app.params.channel.value();
    let jd = kw * K_JACK_D;
    for (j, pos) in [K_JACK_HIGH, K_JACK_LOW].into_iter().enumerate() {
        let c = at(pos);
        let chan = spec::K800_HIGH + j as i32;
        if ch == chan {
            // a chrome sleeve filling the bore, the plug's black barrel inside it
            let jr = Rect::centered(c.0, c.1, jd * 1.3, jd * 1.3);
            p.ellipse(jr.inflate(jd * 0.12, jd * 0.12), rgba(0, 0, 0, 120));
            p.grad(jr, jr.w * 0.5, rgb(236, 236, 234), rgb(112, 112, 116));
            p.grad(jr.inflate(-jd * 0.28, -jd * 0.28), jd * 0.4, rgb(78, 78, 82), rgb(10, 10, 12));
        }
        if hot(app, Hit::Channel(chan as u8)) {
            ring(p, c, jd * 2.6);
        }
        app.hits.push((Rect::centered(c.0, c.1, jd * 2.6, jd * 2.6), Hit::Channel(chan as u8)));
    }

    // BRIGHT: the render has the mini toggle up (on), the patch down
    let c = at(K_BRIGHT);
    if !app.params.bright.value() {
        p.image(app.tex("kestrel_bright_off.png"), patch(K_BRIGHT_PATCH));
    }
    if hot(app, Hit::Bright) {
        ring(p, c, jd * 2.6);
    }
    app.hits.push((Rect::centered(c.0, c.1, jd * 2.6, jd * 2.6), Hit::Bright));

    // STANDBY (the big black toggle) and POWER (the chrome one): the render has both up, the patches down
    if app.params.standby.value() {
        p.image(app.tex("kestrel_standby_off.png"), patch(K_STANDBY_PATCH));
    }
    let on = app.audio.is_none() || app.audio_running();
    if !on {
        p.image(app.tex("kestrel_power_off.png"), patch(K_POWER_PATCH));
        p.image(app.tex("kestrel_jewel_off.png"), patch(K_JEWEL_PATCH));
    } else {
        let jc = at(K_JEWEL);
        let g = kw * 0.05;
        p.glow(Rect::centered(jc.0, jc.1, g, g), rgba(255, 40, 30, 90), rgba(255, 40, 30, 0), 0.15);
    }
    let sb = patch(K_STANDBY_PATCH);
    if hot(app, Hit::Standby) {
        ring(p, at(K_STANDBY), sb.w * 0.9);
    }
    app.hits.push((sb, Hit::Standby));
    if app.audio.is_some() {
        let pw = patch(K_POWER_PATCH);
        if hot(app, Hit::Power) {
            ring(p, at(K_POWER), pw.w * 0.9);
        }
        app.hits.push((pw, Hit::Power));
        app.hits.push((patch(K_JEWEL_PATCH), Hit::Power));
    }
}

// ------------------------------------------------------------------ WREN

// The acoustic channel's head. The faceplate is the concept render (concepts/acoustic_W3wren_3mesh_802.png)
// with its control panel cleared and the lit power lamp kept; tools/cut_wren.py cuts it and prints these
// positions as fractions of wren_head.png. The knobs and small buttons are the render's own.
/// BODY BASS MID TREBLE AIR RESO LEVEL, each where it stands in the render.
const W_KNOB_X: [f32; 7] = [0.2685, 0.3401, 0.4123, 0.4851, 0.5583, 0.6298, 0.7042];
const W_KNOB_Y: [f32; 7] = [0.8072, 0.8072, 0.8079, 0.8085, 0.8098, 0.8111, 0.8118];
/// DECAY (a brass toggle), ATTACK and DYNAMIC (small push buttons), left of the knobs.
const W_SWITCH_X: [f32; 3] = [0.0950, 0.1457, 0.2046];
/// BRIGHT, a brass toggle between the knobs and the lamp.
const W_BRIGHT_X: f32 = 0.7783;
const W_ROW_Y: f32 = 0.8092;
/// The labels' centre, and the printed ring-and-dot above each button.
const W_LABEL_Y: f32 = 0.7025;
const W_DOT_Y: f32 = 0.7490;
/// Fractions of the head's width (tools/cut_wren_knob.py): a knob's cap and skirt (for its shadow), its sprite with
/// the printed ticks, the turning faces, a button's sprite and the ring-and-dot's.
const W_KNOB_D: f32 = 0.0460;
const W_KNOB_TEX_D: f32 = 0.0836;
const W_CAP_D: [f32; 7] = [0.0393, 0.0399, 0.0393, 0.0386, 0.0386, 0.0393, 0.0386];
const W_BUTTON_D: f32 = 0.0507;
/// A button itself within its sprite (for its shadow).
const W_BUTTON_FACE_D: f32 = 0.0240;
const W_DOT_D: f32 = 0.0114;
const W_KNOB_IMG: [&str; 7] = ["wren_knob0.png", "wren_knob1.png", "wren_knob2.png", "wren_knob3.png", "wren_knob4.png", "wren_knob5.png", "wren_knob6.png"];
const W_CAP_IMG: [&str; 7] = ["wren_cap0.png", "wren_cap1.png", "wren_cap2.png", "wren_cap3.png", "wren_cap4.png", "wren_cap5.png", "wren_cap6.png"];
const W_LAMP: (f32, f32) = (0.8613, 0.7981);
/// The lamp unlit (wren_lamp_off.png), over the render's lit lamp.
const W_LAMP_PATCH: [f32; 4] = [0.8309, 0.7361, 0.8904, 0.8577];
/// The lamp lit with its halo (wren_lamp_on.png).
const W_LAMP_ON_PATCH: [f32; 4] = [0.81188, 0.69604, 0.91125, 0.89911];
/// The head's width relative to the Onyx head's (it is a taller box).
const W_WIDTH: f32 = 0.88;
/// A toggle's nut, across the flats, as a fraction of the head's width; and the nut's width in its sprites
/// (wren_toggle_up.png / _down.png, printed by tools/cut_wren_toggle.py).
const W_TOGGLE_D: f32 = 0.030;
const W_TOGGLE_NUT: f32 = 0.4167;

fn wren_page(app: &mut App, p: &mut Painter, r: Rect) {
    const PRINT: Color = [58.0 / 255.0, 52.0 / 255.0, 46.0 / 255.0, 0.92];
    let (ww0, wh0) = app.tex_size("wren_head.png");
    let (cw0, ch0) = app.tex_size("wren_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let ww = hw * W_WIDTH;
    let head = Rect::new(r.x + (r.w - ww) / 2.0, r.y + 96.0, ww, ww * wh0 / ww0);
    let cw = hw * AMP_CAB_W;
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |fx: f32, fy: f32| (head.x + head.w * fx, head.y + head.h * fy);
    let patch = |b: [f32; 4]| Rect::new(head.x + head.w * b[0], head.y + head.h * b[1], head.w * (b[2] - b[0]), head.h * (b[3] - b[1]));

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "WREN: an original acoustic simulator, not based on a real amp; it turns a magnetic-pickup DI into a miked acoustic guitar — drag knobs (Shift = fine, double-click = reset), flip the toggles", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    // GPU soft shadows like the Onyx page: the stack on the slate, then the knobs on the panel
    let u = ww / 1.6;
    let key = layout_key(r, 9);
    let (head_t, cab_t) = (app.tex("wren_head.png"), app.tex("wren_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);

    let kd = ww * W_KNOB_TEX_D;
    let parts = |op: &mut Painter| {
        for i in 0..7 {
            let c = at(W_KNOB_X[i], W_KNOB_Y[i]);
            let d = ww * W_KNOB_D;
            op.ellipse(Rect::centered(c.0 + d * 0.04, c.1 - d * 0.05, d, d), [0.0, 0.0, 0.0, 1.0]);
        }
        for fx in [W_SWITCH_X[1], W_SWITCH_X[2]] {
            let c = at(fx, W_ROW_Y);
            let d = ww * W_BUTTON_FACE_D;
            op.ellipse(Rect::centered(c.0, c.1, d, d), [0.0, 0.0, 0.0, 1.0]);
        }
    };
    let face = |op: &mut Painter| op.image(head_t, head);
    p.shadow(
        3,
        layout_key(r, 10),
        [
            ShadowTerm { dx: kd * 0.03, dy: kd * 0.04, blur: kd * 0.03, strength: 0.5 },
            ShadowTerm { dx: kd * 0.09, dy: kd * 0.11, blur: kd * 0.09, strength: 0.4 },
            ShadowTerm { dx: kd * 0.19, dy: kd * 0.23, blur: kd * 0.2, strength: 0.25 },
        ],
        parts,
        Some(&face),
    );

    // printing on the panel: labels above the controls, dark on the cream
    let lf = (ww / 140.0).clamp(6.0, 9.5);
    let label = |p: &mut Painter, x: f32, s: &str| p.text_in(Font::ArialBold, lf, s, Rect::new(x - 60.0, head.y + head.h * W_LABEL_Y - lf, 120.0, lf * 2.0), 0.5, 0.5, PRINT);

    // the render's knobs (tools/cut_wren_knob.py): body, ticks and index line stay put, the cap's face turns
    for i in 0..7 {
        let c = at(W_KNOB_X[i], W_KNOB_Y[i]);
        p.image(app.tex(W_KNOB_IMG[i]), Rect::centered(c.0, c.1, kd, kd));
        let v = app.params.knob(Knob::Amp(i)).value();
        let d = ww * W_CAP_D[i];
        p.image_rotated(app.tex(W_CAP_IMG[i]), Rect::centered(c.0, c.1, d, d), (-150.0 + 300.0 * v).to_radians());
        let hit = ww * W_KNOB_D;
        app.hits.push((Rect::centered(c.0, c.1, hit, hit).inflate(6.0, 6.0), Hit::Knob(Knob::Amp(i))));
        label(p, c.0, spec::ACOUSTIC_KNOB_NAMES[i]);
    }

    // DECAY and BRIGHT: the brass toggle render (tools/cut_wren_toggle.py), bat up when on. ATTACK and DYNAMIC: the
    // concept's clear button, glowing white when on
    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, with_alpha(PRINT, 140));
    let nut = ww * W_TOGGLE_D;
    let sd = nut / 1.25;
    let (t_up, t_down) = (app.tex("wren_toggle_up.png"), app.tex("wren_toggle_down.png"));
    let toggle = |p: &mut Painter, c: (f32, f32), on: bool| {
        let s = nut / W_TOGGLE_NUT;
        p.image(if on { t_up } else { t_down }, Rect::centered(c.0, c.1, s, s));
    };
    let sw = [app.params.decay.value(), app.params.attack.value(), app.params.dynamic.value()];
    for (i, fx) in W_SWITCH_X.iter().enumerate() {
        let c = at(*fx, W_ROW_Y);
        if i == 0 {
            toggle(p, c, sw[i]);
        } else {
            let dc = at(*fx, W_DOT_Y);
            let (dd, bd) = (ww * W_DOT_D, ww * W_BUTTON_D);
            p.image(app.tex("wren_dot.png"), Rect::centered(dc.0, dc.1, dd, dd));
            let img = app.tex(if sw[i] { "wren_button_on.png" } else { "wren_button_off.png" });
            p.image(img, Rect::centered(c.0, c.1, bd, bd));
        }
        label(p, c.0, spec::ACOUSTIC_SWITCHES[i]);
        if hot(app, Hit::Acoustic(i as u8)) {
            ring(p, c, sd * 2.4);
        }
        app.hits.push((Rect::centered(c.0, c.1, sd * 2.4, sd * 2.4), Hit::Acoustic(i as u8)));
    }
    let c = at(W_BRIGHT_X, W_ROW_Y);
    toggle(p, c, app.params.bright.value());
    label(p, c.0, "BRIGHT");
    if hot(app, Hit::Bright) {
        ring(p, c, sd * 2.4);
    }
    app.hits.push((Rect::centered(c.0, c.1, sd * 2.4, sd * 2.4), Hit::Bright));

    // power: the lamp lit and glowing, or put out
    let on = app.audio.is_none() || app.audio_running();
    let lc = at(W_LAMP.0, W_LAMP.1);
    if on {
        p.image(app.tex("wren_lamp_on.png"), patch(W_LAMP_ON_PATCH));
    } else {
        p.image(app.tex("wren_lamp_off.png"), patch(W_LAMP_PATCH));
    }
    label(p, lc.0, "POWER");
    if app.audio.is_some() {
        let lr = Rect::centered(lc.0, lc.1, ww * 0.05, ww * 0.05);
        if hot(app, Hit::Power) {
            ring(p, lc, lr.w);
        }
        app.hits.push((lr, Hit::Power));
    }
}

// ------------------------------------------------------------------ ORIOLE

// The ORIOLE: a two-channel 100 W head with spring reverb (dsp::amp_oriole). The faceplate is the concept render
// (concepts/oriole_G_clean_1403_1503.png) with its panel cleared and the logo kept; tools/cut_oriole.py cuts it
// and the controls, and prints these positions as fractions of oriole_head.png.
/// Clean VOLUME TREBLE BASS, dirty GAIN BASS MIDDLE TREBLE VOLUME, ATTENUATOR, REVERB (`spec::oriole` order).
const O_KNOB_X: [f32; 10] = [0.0902, 0.1611, 0.2304, 0.3864, 0.4590, 0.5290, 0.5893, 0.6519, 0.7134, 0.9135];
const O_KNOB_Y: [f32; 10] = [0.6488, 0.6504, 0.6519, 0.6446, 0.6446, 0.6433, 0.6446, 0.6446, 0.6506, 0.6493];
/// A knob's sprite (the knob, and the soft shadow it casts on the panel as the concept has it) and its turning face,
/// as fractions of the head's width.
const O_KNOB_TEX_D: [f32; 10] = [0.0859, 0.0859, 0.0859, 0.0859, 0.0859, 0.0859, 0.0859, 0.0859, 0.0859, 0.0969];
/// A knob with its skirt (its hit area).
const O_KNOB_D: [f32; 10] = [0.0396, 0.0396, 0.0396, 0.0336, 0.0336, 0.0336, 0.0336, 0.0336, 0.0336, 0.0430];
/// The printed scale round each knob: eleven ticks, 0 to 10, centred on the knob as a whole, from O_SCALE_R out,
/// short and long (0, 5 and 10). Fractions of the head's width.
const O_SCALE_X: [f32; 10] = [0.0963, 0.1672, 0.2359, 0.3881, 0.4601, 0.5301, 0.5893, 0.6514, 0.7128, 0.9075];
const O_SCALE_Y: [f32; 10] = [0.6419, 0.6435, 0.6450, 0.6419, 0.6419, 0.6405, 0.6433, 0.6433, 0.6421, 0.6424];
const O_SCALE_R: [f32; 10] = [0.0271, 0.0271, 0.0268, 0.0223, 0.0226, 0.0226, 0.0230, 0.0235, 0.0272, 0.0328];
const O_TICK: [(f32, f32); 10] = [
    (0.0030, 0.0054), (0.0030, 0.0054), (0.0030, 0.0054), (0.0024, 0.0043), (0.0024, 0.0043),
    (0.0024, 0.0043), (0.0024, 0.0043), (0.0024, 0.0043), (0.0024, 0.0043), (0.0033, 0.0059),
];
const O_CAP_D: [f32; 10] = [0.0319, 0.0319, 0.0319, 0.0259, 0.0259, 0.0259, 0.0259, 0.0259, 0.0259, 0.0352];
const O_KNOB_IMG: [&str; 10] = [
    "oriole_knob0.png", "oriole_knob1.png", "oriole_knob2.png", "oriole_knob3.png", "oriole_knob4.png",
    "oriole_knob5.png", "oriole_knob6.png", "oriole_knob7.png", "oriole_knob8.png", "oriole_knob9.png",
];
const O_CAP_IMG: [&str; 10] = [
    "oriole_cap0.png", "oriole_cap1.png", "oriole_cap2.png", "oriole_cap3.png", "oriole_cap4.png",
    "oriole_cap5.png", "oriole_cap6.png", "oriole_cap7.png", "oriole_cap8.png", "oriole_cap9.png",
];
const O_KNOB_NAMES: [&str; 10] = ["VOLUME", "TREBLE", "BASS", "GAIN", "BASS", "MIDDLE", "TREBLE", "VOLUME", "ATTENUATOR", "REVERB"];
/// The jewel lamp (POWER), the slot toggle (CLEAN up / DIRTY down) and the bat toggle (HALF / STANDBY / FULL):
/// centres, and their square sprites' widths.
const O_LAMP: (f32, f32) = (0.3056, 0.6446);
const O_LAMP_D: f32 = 0.0452;
const O_POWER: (f32, f32) = (0.7654, 0.6446);
const O_POWER_D: f32 = 0.0485;
const O_STANDBY: (f32, f32) = (0.8153, 0.6446);
const O_STANDBY_D: f32 = 0.0385;
/// The knob names' row and the CLEAN / DIRTY headings' row.
const O_LABEL_Y: f32 = 0.5372;
const O_GROUP_Y: f32 = 0.4986;
/// The head's width relative to the Onyx head's.
const O_WIDTH: f32 = 0.92;

fn oriole_page(app: &mut App, p: &mut Painter, r: Rect) {
    const PRINT: Color = [18.0 / 255.0, 14.0 / 255.0, 10.0 / 255.0, 0.9];
    let (ow0, oh0) = app.tex_size("oriole_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let ow = hw * O_WIDTH;
    let head = Rect::new(r.x + (r.w - ow) / 2.0, r.y + 96.0, ow, ow * oh0 / ow0);
    let cw = hw * AMP_CAB_W;
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "ORIOLE-100: a two-channel 100 W head with spring reverb, based on the Orange Rockerverb 100 — flip the slot toggle for CLEAN or DIRTY, drag knobs (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = ow / 1.6;
    let key = layout_key(r, 11);
    let (head_t, cab_t) = (app.tex("oriole_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);

    // printing on the panel: black on the saffron, names above the knobs and the channel headings above them
    let lf = (ow / 150.0).clamp(6.0, 9.5);
    let row = |p: &mut Painter, x: f32, w: f32, fy: f32, s: &str, pt: f32| {
        p.text_in(Font::ArialBold, pt, s, Rect::new(x - w / 2.0, head.y + head.h * fy - pt, w, pt * 2.0), 0.5, 0.5, PRINT)
    };
    let label = |p: &mut Painter, x: f32, s: &str| row(p, x, 120.0, O_LABEL_Y, s, lf);
    let group = |p: &mut Painter, a: usize, b: usize, s: &str| {
        let (x0, x1) = (head.x + head.w * O_KNOB_X[a], head.x + head.w * O_KNOB_X[b]);
        let y = head.y + head.h * O_GROUP_Y;
        let tw = s.len() as f32 * lf * 1.1 + lf * 2.0;
        let mid = (x0 + x1) / 2.0;
        p.line(x0, y, mid - tw / 2.0, y, 1.2, PRINT);
        p.line(mid + tw / 2.0, y, x1, y, 1.2, PRINT);
        row(p, mid, tw, O_GROUP_Y, s, lf * 1.1);
    };
    group(p, 0, 2, "CLEAN");
    group(p, 3, 7, "DIRTY");

    // the printed scales, under the knobs and their shadows
    for i in 0..10 {
        let (sx, sy) = at((O_SCALE_X[i], O_SCALE_Y[i]));
        let r0 = ow * O_SCALE_R[i];
        let w = (ow * 0.0011).max(1.1);
        for t in 0..11 {
            let a = (-150.0 + 30.0 * t as f32).to_radians();
            let len = ow * if t % 5 == 0 { O_TICK[i].1 } else { O_TICK[i].0 };
            let (sn, cs) = (a.sin(), -a.cos());
            p.line(sx + sn * r0, sy + cs * r0, sx + sn * (r0 + len), sy + cs * (r0 + len), w, PRINT);
        }
    }

    // the render's knobs: body and skirt stay put, the face with its pointer turns
    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(30, 20, 10, 150));
    for i in 0..10 {
        let c = at((O_KNOB_X[i], O_KNOB_Y[i]));
        let kd = ow * O_KNOB_TEX_D[i];
        p.image(app.tex(O_KNOB_IMG[i]), Rect::centered(c.0, c.1, kd, kd));
        let k = Knob::Oriole(i);
        let v = app.params.knob(k).value();
        let d = ow * O_CAP_D[i];
        p.image_rotated(app.tex(O_CAP_IMG[i]), Rect::centered(c.0, c.1, d, d), (-150.0 + 300.0 * v).to_radians());
        let hit = ow * O_KNOB_D[i];
        if hot(app, Hit::Knob(k)) {
            ring(p, c, hit * 1.05);
        }
        app.hits.push((Rect::centered(c.0, c.1, hit, hit).inflate(6.0, 6.0), Hit::Knob(k)));
        if i == spec::oriole::ATTENUATOR {
            row(p, c.0, 120.0, O_LABEL_Y, O_KNOB_NAMES[i], lf * 0.85);
        } else {
            label(p, c.0, O_KNOB_NAMES[i]);
        }
    }

    // CLEAN / DIRTY: the slot toggle, up for CLEAN
    let dirty = app.params.channel.value() == spec::ORIOLE_DIRTY;
    let c = at(O_POWER);
    let d = ow * O_POWER_D;
    p.image(app.tex(if dirty { "oriole_power_down.png" } else { "oriole_power.png" }), Rect::centered(c.0, c.1, d, d));
    p.text_in(Font::ArialBold, lf, "CLEAN", Rect::new(c.0 - 30.0, c.1 - d * 0.5 - lf * 1.8, 60.0, lf * 2.0), 0.5, 0.5, PRINT);
    p.text_in(Font::ArialBold, lf, "DIRTY", Rect::new(c.0 - 30.0, c.1 + d * 0.5 - lf * 0.2, 60.0, lf * 2.0), 0.5, 0.5, PRINT);
    let to = if dirty { spec::ORIOLE_CLEAN } else { spec::ORIOLE_DIRTY } as u8;
    if hot(app, Hit::Channel(to)) {
        ring(p, c, d * 0.9);
    }
    app.hits.push((Rect::centered(c.0, c.1, d * 0.8, d), Hit::Channel(to)));

    // HALF / STANDBY / FULL: the bat toggle left, centre (end-on) or right
    let c = at(O_STANDBY);
    let d = ow * O_STANDBY_D;
    let img = if app.params.standby.value() {
        "oriole_standby_mid.png"
    } else if app.params.half_power.value() {
        "oriole_standby_left.png"
    } else {
        "oriole_standby.png"
    };
    p.image(app.tex(img), Rect::centered(c.0, c.1, d, d));
    label(p, c.0, "STANDBY");
    let fy = c.1 + d * 0.5 - lf * 0.2;
    p.text_in(Font::ArialBold, lf * 0.85, "HALF", Rect::new(c.0 - d * 0.55 - 20.0, fy, 40.0, lf * 2.0), 0.5, 0.5, PRINT);
    p.text_in(Font::ArialBold, lf * 0.85, "FULL", Rect::new(c.0 + d * 0.55 - 20.0, fy, 40.0, lf * 2.0), 0.5, 0.5, PRINT);
    for (j, mode) in [2u8, 1, 0].into_iter().enumerate() {
        let zr = Rect::new((c.0 - d * 0.6) + j as f32 * d * 0.4, c.1 - d * 0.5, d * 0.4, d);
        if hot(app, Hit::PowerMode(mode)) {
            ring(p, c, d * 1.1);
        }
        app.hits.push((zr, Hit::PowerMode(mode)));
    }

    // POWER: the jewel lit (with a glow) while audio runs
    let on = app.audio.is_none() || app.audio_running();
    let c = at(O_LAMP);
    let d = ow * O_LAMP_D;
    if on {
        p.glow(Rect::centered(c.0, c.1, d * 1.8, d * 1.8), rgba(255, 250, 230, 110), rgba(255, 240, 200, 0), 0.2);
    }
    p.image(app.tex(if on { "oriole_lamp_on.png" } else { "oriole_lamp_off.png" }), Rect::centered(c.0, c.1, d, d));
    label(p, c.0, "POWER");
    if app.audio.is_some() {
        if hot(app, Hit::Power) {
            ring(p, c, d * 0.95);
        }
        app.hits.push((Rect::centered(c.0, c.1, d * 0.9, d * 0.9), Hit::Power));
    }
}

// ------------------------------------------------------------------ MYNA

// The MYNA: a two-channel 100 W lead head in the SLO-100 family (dsp::amp_myna). The faceplate is the concept render
// (concepts/myna_F_2002.png) with its silver panel cleared and the MYNA logo kept; tools/cut_myna.py cuts it and the
// controls, and prints these positions as fractions of myna_head.png.
/// NORMAL GAIN VOLUME, OVERDRIVE GAIN VOLUME, BASS MIDDLE TREBLE PRESENCE DEPTH MASTER (`spec::myna` order): each
/// channel's GAIN and VOLUME as far apart as the tone knobs, on one row, with the slot toggle centred between the
/// pairs; the rest where they stand in the render.
const M_KNOB_X: [f32; 10] = [0.0833, 0.1375, 0.2316, 0.2858, 0.3471, 0.4018, 0.4565, 0.5111, 0.5643, 0.6180];
const M_KNOB_Y: [f32; 10] = [0.7827, 0.7827, 0.7827, 0.7827, 0.7849, 0.7836, 0.7836, 0.7836, 0.7849, 0.7849];
/// A knob's sprite (with its soft contact shadow), as a fraction of the head's width; the knob itself (its hit area).
const M_KNOB_TEX_D: f32 = 0.0484;
const M_KNOB_D: f32 = 0.0383;
/// The printed scale round each knob: eleven ticks, 0 to 10, from M_SCALE_R out, short and long (0, 5 and 10).
const M_SCALE_R: f32 = 0.0202;
const M_TICK: (f32, f32) = (0.0029, 0.0051);
const M_KNOB_IMG: [&str; 10] = [
    "myna_knob0.png", "myna_knob1.png", "myna_knob2.png", "myna_knob3.png", "myna_knob4.png",
    "myna_knob5.png", "myna_knob6.png", "myna_knob7.png", "myna_knob8.png", "myna_knob9.png",
];
const M_KNOB_NAMES: [&str; 10] = ["GAIN", "VOLUME", "GAIN", "VOLUME", "BASS", "MIDDLE", "TREBLE", "PRESENCE", "DEPTH", "MASTER"];
/// The NORMAL / OVERDRIVE slot toggle between the two channels' knobs, and its square sprite's width.
const M_CHANNEL: (f32, f32) = (0.1845, 0.7827);
const M_CHANNEL_D: f32 = 0.0263;
/// The right section, left to right: the BRIGHT and CRUNCH toggles, the jewel lamp, the STANDBY and POWER toggles.
const M_RIGHT_X: [f32; 5] = [0.6846, 0.7418, 0.7995, 0.8572, 0.9149];
const M_ROW_Y: f32 = 0.7830;
const M_TOGGLE_D: f32 = 0.0344;
const M_LAMP_D: f32 = 0.0385;
/// The names' row above the controls, and the NORMAL / OVERDRIVE headings' row under their knobs.
const M_LABEL_Y: f32 = 0.7030;
const M_GROUP_Y: f32 = 0.8693;
/// The head's width relative to the Onyx head's.
const M_WIDTH: f32 = 0.92;

fn myna_page(app: &mut App, p: &mut Painter, r: Rect) {
    const PRINT: Color = [16.0 / 255.0, 16.0 / 255.0, 18.0 / 255.0, 0.9];
    let (mw0, mh0) = app.tex_size("myna_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let mw = hw * M_WIDTH;
    let head = Rect::new(r.x + (r.w - mw) / 2.0, r.y + 96.0, mw, mw * mh0 / mw0);
    let cw = hw * AMP_CAB_W;
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "MYNA: a two-channel 100 W lead head based on the Soldano SLO-100 — flip the slot toggle for NORMAL or OVERDRIVE, drag knobs (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = mw / 1.6;
    let key = layout_key(r, 12);
    let (head_t, cab_t) = (app.tex("myna_head.png"), app.tex("amp_cab.png"));
    // the tubes glow while the power is on: they warm up and cool down over a moment (myna_head_off.png is the head
    // with them cold, from tools/myna_tubes_off.py; the lit head fades in over it)
    let glow = app.step_tubes();
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    if glow < 1.0 {
        p.image(app.tex("myna_head_off.png"), head);
    }
    if glow > 0.0 {
        p.image_tinted(head_t, head, [glow; 4]);
    }

    // printing on the panel: black on the silver, names above the controls, the channel headings under their knobs
    let lf = (mw / 155.0).clamp(6.0, 9.0);
    let row = |p: &mut Painter, x: f32, w: f32, y: f32, s: &str, pt: f32| {
        p.text_in(Font::ArialBold, pt, s, Rect::new(x - w / 2.0, y - pt, w, pt * 2.0), 0.5, 0.5, PRINT)
    };
    let label_y = head.y + head.h * M_LABEL_Y;
    let label = |p: &mut Painter, x: f32, s: &str| row(p, x, 120.0, label_y, s, lf);
    let group = |p: &mut Painter, a: usize, b: usize, s: &str| {
        let (x0, x1) = (head.x + head.w * M_KNOB_X[a] - mw * 0.012, head.x + head.w * M_KNOB_X[b] + mw * 0.012);
        let y = head.y + head.h * M_GROUP_Y;
        let tw = s.len() as f32 * lf * 0.95 + lf * 1.6;
        let mid = (x0 + x1) / 2.0;
        p.line(x0, y, mid - tw / 2.0, y, 1.1, PRINT);
        p.line(mid + tw / 2.0, y, x1, y, 1.1, PRINT);
        row(p, mid, tw, y, s, lf);
    };
    group(p, 0, 1, "NORMAL");
    group(p, 2, 3, "OVERDRIVE");

    // the printed scales, under the knobs and their shadows
    let tick_w = (mw * 0.0011).max(1.1);
    for i in 0..10 {
        let (sx, sy) = at((M_KNOB_X[i], M_KNOB_Y[i]));
        let r0 = mw * M_SCALE_R;
        for t in 0..11 {
            let a = (-150.0 + 30.0 * t as f32).to_radians();
            let len = mw * if t % 5 == 0 { M_TICK.1 } else { M_TICK.0 };
            let (sn, cs) = (a.sin(), -a.cos());
            p.line(sx + sn * r0, sy + cs * r0, sx + sn * (r0 + len), sy + cs * (r0 + len), tick_w, PRINT);
        }
    }

    // the render's knobs stay put; the white pointer turns on each
    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(20, 20, 24, 150));
    let kd = mw * M_KNOB_TEX_D;
    for i in 0..10 {
        let c = at((M_KNOB_X[i], M_KNOB_Y[i]));
        p.image(app.tex(M_KNOB_IMG[i]), Rect::centered(c.0, c.1, kd, kd));
        let k = Knob::Myna(i);
        let v = app.params.knob(k).value();
        p.image_rotated(app.tex("myna_pointer.png"), Rect::centered(c.0, c.1, kd, kd), (-150.0 + 300.0 * v).to_radians());
        let hit = mw * M_KNOB_D;
        if hot(app, Hit::Knob(k)) {
            ring(p, c, hit * 1.08);
        }
        app.hits.push((Rect::centered(c.0, c.1, hit, hit).inflate(6.0, 6.0), Hit::Knob(k)));
        label(p, c.0, M_KNOB_NAMES[i]);
    }

    // NORMAL / OVERDRIVE: the slot toggle, up for NORMAL
    let od = app.params.channel.value() == spec::MYNA_OVERDRIVE;
    let c = at(M_CHANNEL);
    let d = mw * M_CHANNEL_D;
    p.image(app.tex(if od { "myna_channel_down.png" } else { "myna_channel_up.png" }), Rect::centered(c.0, c.1, d, d));
    // too narrow a gap for the names: short marks just above and below the slot
    row(p, c.0, 40.0, c.1 - d * 0.5 - lf * 0.45, "NRM", lf * 0.7);
    row(p, c.0, 40.0, c.1 + d * 0.5 + lf * 0.45, "OD", lf * 0.7);
    let to = if od { spec::MYNA_NORMAL } else { spec::MYNA_OVERDRIVE } as u8;
    if hot(app, Hit::Channel(to)) {
        ring(p, c, d * 1.0);
    }
    app.hits.push((Rect::centered(c.0, c.1, d * 0.9, d), Hit::Channel(to)));

    // the right section: BRIGHT, CRUNCH, the jewel, STANDBY (up = operate), POWER
    let td = mw * M_TOGGLE_D;
    let on = app.audio.is_none() || app.audio_running();
    let toggles: [(&str, bool, Option<Hit>); 4] = [
        // one BRIGHT toggle: it shows and flips the selected channel's
        ("BRIGHT", if od { app.params.myna_od_bright.value() } else { app.params.myna_bright.value() }, Some(Hit::MynaSwitch(0))),
        ("CRUNCH", app.params.myna_crunch.value(), Some(Hit::MynaSwitch(1))),
        ("STANDBY", !app.params.standby.value(), Some(Hit::Standby)),
        ("POWER", on, if app.audio.is_some() { Some(Hit::Power) } else { None }),
    ];
    for (j, (name, up, hit)) in toggles.into_iter().enumerate() {
        let c = at((M_RIGHT_X[if j < 2 { j } else { j + 1 }], M_ROW_Y));
        p.image(app.tex(if up { "myna_toggle_up.png" } else { "myna_toggle_down.png" }), Rect::centered(c.0, c.1, td, td));
        label(p, c.0, name);
        if let Some(h) = hit {
            if hot(app, h) {
                ring(p, c, td * 1.05);
            }
            app.hits.push((Rect::centered(c.0, c.1, td, td), h));
        }
    }

    // the jewel: lit (with a glow) while audio runs
    let c = at((M_RIGHT_X[2], M_ROW_Y));
    let d = mw * M_LAMP_D;
    if on {
        p.glow(Rect::centered(c.0, c.1, d * 2.0, d * 2.0), rgba(255, 40, 30, 110), rgba(255, 40, 30, 0), 0.2);
    }
    p.image(app.tex(if on { "myna_lamp_on.png" } else { "myna_lamp_off.png" }), Rect::centered(c.0, c.1, d, d));
    if app.audio.is_some() {
        app.hits.push((Rect::centered(c.0, c.1, d * 0.9, d * 0.9), Hit::Power));
    }
}

// ------------------------------------------------------------------ NIGHTJAR

// The NIGHTJAR: a three-channel 100 W head in the 5150III family (dsp::amp_nightjar). The faceplate is the concept render
// (concepts/nightjar_panel_F_final.png: panel concept F, gloss black with a racing stripe), whose panel already carries the knobs and all the print; tools/cut_nightjar.py paints
// out the knobs' pointers and darkens the SELECT lamps, cuts the sprites the page draws over it, and prints these
// positions as fractions of nightjar_head.png.
/// The knobs, channel by channel: GAIN LOW MID HIGH VOLUME PRESENCE (`spec::nightjar::idx` order).
const N_KNOB_X: [f32; 18] = [0.0713, 0.1054, 0.1404, 0.1753, 0.2097, 0.2445, 0.3202, 0.3549, 0.3899, 0.4243, 0.4595, 0.4951, 0.5698, 0.6042, 0.6388, 0.6733, 0.7084, 0.7434];
const N_KNOB_Y: [f32; 18] = [0.8319, 0.8307, 0.8300, 0.8316, 0.8299, 0.8322, 0.8302, 0.8314, 0.8340, 0.8309, 0.8331, 0.8302, 0.8321, 0.8337, 0.8307, 0.8322, 0.8330, 0.8325];
/// The pointer sprite (a square as wide as a knob with its skirt), and a knob's hit area, as fractions of the head's width.
const N_KNOB_TEX_D: f32 = 0.0431;
const N_KNOB_D: f32 = 0.0343;
/// Each channel's SELECT button (lit sprites `nightjar_select1..3.png`).
const N_SELECT_X: [f32; 3] = [0.2788, 0.5277, 0.7765];
const N_SELECT_Y: f32 = 0.8305;
const N_SELECT_D: f32 = 0.0265;
/// The STANDBY rocker, the POWER switch (a hit area only) and the pilot lamp.
const N_STANDBY: (f32, f32) = (0.8739, 0.8331);
const N_STANDBY_D: f32 = 0.0420;
const N_POWER: (f32, f32) = (0.8197, 0.8577);
const N_POWER_D: f32 = 0.0277;
const N_LAMP: (f32, f32) = (0.8720, 0.8978);
const N_LAMP_D: f32 = 0.0155;
/// The SELECT lamps' colours, for their glow.
const N_SELECT_GLOW: [Color; 3] = [[0.2, 1.0, 0.35, 1.0], [0.25, 0.45, 1.0, 1.0], [1.0, 0.2, 0.15, 1.0]];
/// The head's width relative to the Onyx head's.
const N_WIDTH: f32 = 0.96;

fn nightjar_page(app: &mut App, p: &mut Painter, r: Rect) {
    let (nw0, nh0) = app.tex_size("nightjar_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let nw = hw * N_WIDTH;
    let head = Rect::new(r.x + (r.w - nw) / 2.0, r.y + 96.0, nw, nw * nh0 / nw0);
    let cw = hw * AMP_CAB_W;
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "NIGHTJAR: a three-channel 100 W head based on the EVH 5150III 100W 6L6 — press SELECT for a channel, drag knobs (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = nw / 1.6;
    let key = layout_key(r, 13);
    let (head_t, cab_t) = (app.tex("nightjar_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);

    // the knobs are the render's; the pointer turns on each cap
    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(230, 230, 236, 120));
    let kd = nw * N_KNOB_TEX_D;
    for i in 0..18 {
        let c = at((N_KNOB_X[i], N_KNOB_Y[i]));
        let k = Knob::Nightjar(i);
        let v = app.params.knob(k).value();
        p.image_rotated(app.tex("nightjar_pointer.png"), Rect::centered(c.0, c.1, kd, kd), (-150.0 + 300.0 * v).to_radians());
        let hit = nw * N_KNOB_D;
        if hot(app, Hit::Knob(k)) {
            ring(p, c, hit * 1.08);
        }
        app.hits.push((Rect::centered(c.0, c.1, hit, hit).inflate(4.0, 6.0), Hit::Knob(k)));
    }

    // SELECT: the selected channel's lamp lit
    let cur = app.params.channel.value();
    let sd = nw * N_SELECT_D;
    for g in 0..3 {
        let c = at((N_SELECT_X[g], N_SELECT_Y));
        let ch = spec::NIGHTJAR_CLEAN + g as i32;
        if cur == ch {
            let gl = N_SELECT_GLOW[g];
            p.glow(Rect::centered(c.0, c.1, sd * 2.2, sd * 2.2), with_alpha(gl, 90), with_alpha(gl, 0), 0.2);
            p.image(app.tex(["nightjar_select1.png", "nightjar_select2.png", "nightjar_select3.png"][g]), Rect::centered(c.0, c.1, sd, sd));
        }
        let h = Hit::Channel(ch as u8);
        if hot(app, h) {
            ring(p, c, sd * 1.15);
        }
        app.hits.push((Rect::centered(c.0, c.1, sd, sd), h));
    }

    // STANDBY: rocked up to play (as the render has it), down for standby
    let c = at(N_STANDBY);
    let d = nw * N_STANDBY_D;
    if app.params.standby.value() {
        p.image(app.tex("nightjar_standby_down.png"), Rect::centered(c.0, c.1, d, d));
    }
    if hot(app, Hit::Standby) {
        ring(p, c, d * 1.0);
    }
    app.hits.push((Rect::centered(c.0, c.1, d * 0.65, d), Hit::Standby));

    // POWER and the pilot lamp: lit (with a glow) while audio runs
    let on = app.audio.is_none() || app.audio_running();
    let c = at(N_LAMP);
    let d = nw * N_LAMP_D;
    if on {
        p.glow(Rect::centered(c.0, c.1, d * 2.6, d * 2.6), rgba(255, 40, 30, 110), rgba(255, 40, 30, 0), 0.2);
    } else {
        p.image(app.tex("nightjar_lamp_off.png"), Rect::centered(c.0, c.1, d, d));
    }
    if app.audio.is_some() {
        let c = at(N_POWER);
        let d = nw * N_POWER_D;
        if hot(app, Hit::Power) {
            ring(p, c, d * 1.1);
        }
        app.hits.push((Rect::centered(c.0, c.1, d, d), Hit::Power));
    }
}

// ---------------------------------------------------------------- SILVERBIRD

// The SILVERBIRD: a three-channel 100 W head in the Dual Rectifier family (dsp::amp_silverbird). The faceplate is the
// concept render at the real head's proportions with a panel laid out like the real one (concepts/silverbird_final.png);
// tools/cut_silverbird.py builds it and the sprites, and prints these positions as fractions of silverbird_head.png.
/// The knobs in `spec::SILVERBIRD_KNOBS` order: each channel's GAIN TREBLE MID BASS PRESENCE MASTER, then OUTPUT and SOLO.
const S_KNOBS: [(f32, f32); 20] = [(0.8139, 0.2445), (0.8139, 0.3508), (0.7683, 0.3508), (0.7228, 0.3508), (0.7228, 0.2445), (0.7683, 0.2445), (0.6190, 0.2445), (0.6190, 0.3508), (0.5735, 0.3508), (0.5279, 0.3508), (0.5279, 0.2445), (0.5735, 0.2445), (0.4241, 0.2445), (0.4241, 0.3508), (0.3786, 0.3508), (0.3331, 0.3508), (0.3331, 0.2445), (0.3786, 0.2445), (0.2536, 0.3508), (0.1816, 0.3508)];
const S_KNOB_TEX_D: f32 = 0.0419;
const S_KNOB_D: f32 = 0.0297;
const S_MODE: [(f32, f32); 3] = [(0.8488, 0.2497), (0.6540, 0.2497), (0.4591, 0.2497)];
const S_WATT: [(f32, f32); 3] = [(0.8488, 0.3560), (0.6540, 0.3560), (0.4591, 0.3560)];
const S_TOGGLE_D: f32 = 0.0201;
const S_LED: [(f32, f32); 3] = [(0.8806, 0.1885), (0.6857, 0.1885), (0.4909, 0.1885)];
const S_LED_D: f32 = 0.0085;
const S_LAMP_D: f32 = 0.0201;
const S_POWER: (f32, f32) = (0.0884, 0.3560);
const S_STANDBY: (f32, f32) = (0.1266, 0.3560);
const S_LAMP: (f32, f32) = (0.1075, 0.2435);
const S_SOLO_LED: (f32, f32) = (0.1816, 0.2910);
/// Where each channel's section starts, its width, and its header (a click there selects the channel).
const S_GROUP_X: [f32; 3] = [0.6974, 0.5025, 0.3077];
const S_GROUP_W: f32 = 0.1949;
const S_HEADER_Y: (f32, f32) = (0.1710, 0.2035);
/// From a toggle's centre to its labels' right end, and half the height its positions spread over (of the head's height).
const S_LABEL_W: f32 = 0.0400;
const S_THROW_H: f32 = 0.0350;

/// A two-way switch on the SILVERBIRD's rear panel strip: both positions printed, the live one lit.
fn rear_switch(app: &mut App, p: &mut Painter, x: f32, y: f32, label: &str, opts: [&str; 2], on: bool, hit: Hit) -> f32 {
    let lw = text::measure(Font::Bold, 7.5, label) + 8.0;
    p.text_in(Font::Bold, 7.5, label, Rect::new(x, y, lw, 20.0), 0.0, 0.5, rgb(196, 200, 208));
    let b = Rect::new(x + lw, y, 104.0, 20.0);
    p.rrect(b, 4.0, rgb(17, 17, 19));
    let half = b.w / 2.0;
    p.rrect(Rect::new(b.x + if on { half } else { 0.0 } + 2.0, b.y + 2.0, half - 4.0, 16.0), 3.0, rgb(196, 200, 208));
    p.rrect_stroke(b, 4.0, 1.0, if hot(app, hit) { rgba(236, 238, 244, 190) } else { rgba(255, 255, 255, 50) });
    for (i, o) in opts.iter().enumerate() {
        p.text_in(Font::Bold, 7.5, o, Rect::new(b.x + i as f32 * half, b.y, half, 20.0), 0.5, 0.5, if on == (i == 1) { rgb(16, 16, 18) } else { rgb(150, 154, 162) });
    }
    app.hits.push((b, hit));
    b.right() + 16.0
}

fn silverbird_page(app: &mut App, p: &mut Painter, r: Rect) {
    let (sw0, sh0) = app.tex_size("silverbird_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    // wider than the other heads beside the cab: its panel carries two rows of small knobs
    let sw = hw * 1.06;
    let head = Rect::new(r.x + (r.w - sw) / 2.0, r.y + 118.0, sw, sw * sh0 / sw0);
    let cw = hw * AMP_CAB_W;
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "SILVERBIRD: a three-channel 100 W head based on the Mesa/Boogie Dual Rectifier — click a channel's name to select it, drag knobs (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = sw / 1.6;
    let key = layout_key(r, 14);
    let (head_t, cab_t) = (app.tex("silverbird_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);

    let cur = app.params.channel.value() - spec::SILVERBIRD_CH1;
    // the channel headers: lamp lit on the selected one
    let ld = sw * S_LED_D;
    for g in 0..3 {
        let hit = Hit::Channel((spec::SILVERBIRD_CH1 + g as i32) as u8);
        let (x0, y0) = at((S_GROUP_X[g], S_HEADER_Y.0));
        let hr = Rect::new(x0, y0, sw * S_GROUP_W, head.h * (S_HEADER_Y.1 - S_HEADER_Y.0)).inflate(-2.0, -1.0);
        if hot(app, hit) {
            p.rrect(hr, 3.0, rgba(0, 0, 0, 26));
        }
        let c = at(S_LED[g]);
        if cur == g as i32 {
            p.glow(Rect::centered(c.0, c.1, ld * 3.0, ld * 3.0), rgba(255, 50, 30, 120), rgba(255, 50, 30, 0), 0.2);
        }
        p.image(app.tex(if cur == g as i32 { "silverbird_led_on.png" } else { "silverbird_led_off.png" }), Rect::centered(c.0, c.1, ld, ld));
        app.hits.push((hr, hit));
    }

    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(20, 20, 24, 150));
    let (kd, hit_d) = (sw * S_KNOB_TEX_D, sw * S_KNOB_D);
    for i in 0..20 {
        let c = at(S_KNOBS[i]);
        let k = Knob::Silverbird(i);
        let v = app.params.knob(k).value();
        let kr = Rect::centered(c.0, c.1, kd, kd);
        p.image(app.tex("silverbird_knob.png"), kr);
        p.image_rotated(app.tex("silverbird_pointer.png"), kr, (-150.0 + 300.0 * v).to_radians());
        if hot(app, Hit::Knob(k)) {
            // the skirt hangs a little below the cap the pointer turns on
            ring(p, (c.0, c.1 + sw * 0.0022), hit_d * 1.08);
        }
        app.hits.push((Rect::centered(c.0, c.1, hit_d, hit_d).inflate(4.0, 5.0), Hit::Knob(k)));
    }

    // the toggles: each channel's mode (a click on a position or its name throws it there) and its 100 / 50 WATT
    let td = sw * S_TOGGLE_D;
    let toggle = |app: &App, p: &mut Painter, c: (f32, f32), pos: i32| {
        p.image(app.tex(["silverbird_toggle_up.png", "silverbird_toggle_mid.png", "silverbird_toggle_down.png"][pos as usize]), Rect::centered(c.0, c.1, td, td));
    };
    let th = head.h * S_THROW_H;
    for g in 0..3 {
        let c = at(S_MODE[g]);
        let n = spec::SILVERBIRD_MODES[g].len();
        let mode = app.params.sb_mode[g].value();
        toggle(app, p, c, if n == 2 { mode * 2 } else { mode });
        for m in 0..n {
            let hit = Hit::SbMode(g as u8, m as u8);
            let bh = 2.0 * th / n as f32;
            let b = Rect::new(c.0 - td * 0.6, c.1 - th + m as f32 * bh, td * 0.6 + sw * S_LABEL_W, bh);
            if hot(app, hit) {
                p.rrect(Rect::new(c.0 + td * 0.5, b.y, b.right() - c.0 - td * 0.5, bh), 2.0, rgba(0, 0, 0, 30));
            }
            app.hits.push((b, hit));
        }
        let c = at(S_WATT[g]);
        let hit = Hit::SbSwitch(g as u8);
        toggle(app, p, c, if app.params.sb_half[g].value() { 2 } else { 0 });
        if hot(app, hit) {
            ring(p, c, td);
        }
        app.hits.push((Rect::new(c.0 - td * 0.6, c.1 - th, td * 0.6 + sw * S_LABEL_W, 2.0 * th), hit));
    }

    // SOLO: the footswitch's lamp, a click on it or its name
    let solo = app.params.sb_solo.value();
    let c = at(S_SOLO_LED);
    if solo {
        p.glow(Rect::centered(c.0, c.1, ld * 3.0, ld * 3.0), rgba(255, 50, 30, 120), rgba(255, 50, 30, 0), 0.2);
    }
    p.image(app.tex(if solo { "silverbird_led_on.png" } else { "silverbird_led_off.png" }), Rect::centered(c.0, c.1, ld, ld));
    if hot(app, Hit::SbSwitch(8)) {
        ring(p, c, ld * 1.1);
    }
    app.hits.push((Rect::new(c.0 - ld, c.1 - ld * 0.8, ld * 2.0 + sw * 0.024, ld * 1.6), Hit::SbSwitch(8)));

    // POWER, STANDBY (up = play) and the pilot lamp, lit while audio runs
    let on = app.audio.is_none() || app.audio_running();
    let c = at(S_POWER);
    toggle(app, p, c, if on { 0 } else { 2 });
    if app.audio.is_some() {
        if hot(app, Hit::Power) {
            ring(p, c, td);
        }
        app.hits.push((Rect::centered(c.0, c.1, td, td * 1.3), Hit::Power));
    }
    let c = at(S_STANDBY);
    toggle(app, p, c, if app.params.standby.value() { 2 } else { 0 });
    if hot(app, Hit::Standby) {
        ring(p, c, td);
    }
    app.hits.push((Rect::centered(c.0, c.1, td, td * 1.3), Hit::Standby));
    let c = at(S_LAMP);
    let d = sw * S_LAMP_D;
    if on {
        p.glow(Rect::centered(c.0, c.1, d * 2.6, d * 2.6), rgba(255, 40, 30, 110), rgba(255, 40, 30, 0), 0.2);
    }
    p.image(app.tex(if on { "silverbird_lamp_on.png" } else { "silverbird_lamp_off.png" }), Rect::centered(c.0, c.1, d, d));

    // the rear panel's switches, on a strip above the head
    let y = r.y + 78.0;
    let mut x = 33.0;
    p.text_in(Font::Bold, 7.5, "REAR PANEL", Rect::new(x, y, 70.0, 20.0), 0.0, 0.5, DIM);
    x += 84.0;
    for g in 0..3 {
        let on = app.params.sb_tube[g].value();
        x = rear_switch(app, p, x, y, ["CH1 RECTIFIER", "CH2 RECTIFIER", "CH3 RECTIFIER"][g], ["DIODE", "TUBE"], on, Hit::SbSwitch(3 + g as u8));
    }
    let on = app.params.sb_el34.value();
    x = rear_switch(app, p, x, y, "BIAS", ["6L6", "EL34"], on, Hit::SbSwitch(6));
    let on = app.params.sb_spongy.value();
    rear_switch(app, p, x, y, "MAINS", ["BOLD", "SPONGY"], on, Hit::SbSwitch(7));
}

// ---------------------------------------------------------------------- IBIS

// The IBIS: an ivory four-channel head based on the Bogner Ecstasy 104BV (dsp::amp_ibis), at the size of an Ecstasy 104BV and with its controls standing where
// that head's do. tools/cut_ibis.py builds its faceplate and sprites from concepts/ibis_E_9105.png and prints these positions as
// fractions of ibis_head.png.
/// The knobs (`spec::IBIS_KNOBS` order, but for the last, PRESENCE, which is on the rear panel).
const I_KNOB_X: [f32; 15] = [0.4863, 0.4352, 0.3831, 0.3326, 0.2816, 0.2305, 0.1795, 0.1220, 0.8700, 0.8119, 0.7517, 0.6996, 0.6475, 0.5965, 0.5443];
const I_KNOB_Y: f32 = 0.8075;
const I_NAME_Y: f32 = 0.7147;
const I_KNOB_TEX_D: f32 = 0.0460;
const I_KNOB_D: f32 = 0.0333;
/// Each channel's two lamps, under its VOLUME and its GAIN.
const I_LAMP_X: [[f32; 2]; 4] = [[0.2305, 0.4863], [0.1795, 0.4352], [0.5965, 0.8700], [0.5443, 0.8119]];
const I_LAMP_Y: f32 = 0.8850;
const I_LAMP_D: f32 = 0.0113;
const I_LAMP_ON: [&str; 4] = ["ibis_lamp1.png", "ibis_lamp2.png", "ibis_lamp3.png", "ibis_lamp4.png"];
const I_LAMP_OFF: [&str; 4] = ["ibis_lamp1_off.png", "ibis_lamp2_off.png", "ibis_lamp3_off.png", "ibis_lamp4_off.png"];
const I_LAMP_GLOW: [[u8; 3]; 4] = [[60, 235, 70], [50, 140, 255], [255, 50, 45], [160, 60, 255]];
/// The slide switches: SCOOP, DEPTH and SHIFT (`spec::IBIS_SWITCHES` index), PRE EQ and the BRIGHTs (`spec::IBIS_SELECTS` index).
const I_SLIDE_2: [(f32, usize); 3] = [(0.2569, spec::ibis::SCOOP), (0.6228, spec::ibis::DEPTH), (0.6733, spec::ibis::SHIFT)];
const I_SLIDE_3: [(f32, usize); 4] = [(0.4605, spec::ibis::PRE_EQ), (0.4084, spec::ibis::BRIGHT), (0.8404, spec::ibis::BRIGHT + 1), (0.7824, spec::ibis::BRIGHT + 2)];
const I_SLIDE_IMG: [&str; 3] = ["ibis_slide_0.png", "ibis_slide_1.png", "ibis_slide_2.png"];
const I_SLIDE_Y: f32 = 0.6925;
const I_SLIDE_D: f32 = 0.0183;
/// Channel 3's and 4's gain mode toggles, over their MODERNs.
const I_MODE_X: [f32; 2] = [0.8404, 0.7824];
const I_MODE_Y: f32 = 0.7825;
const I_MODERN_Y: f32 = 0.8809;
const I_MINI_D: f32 = 0.0244;
const I_TOGGLE_IMG: [&str; 3] = ["ibis_toggle_up.png", "ibis_toggle_mid.png", "ibis_toggle_down.png"];
const I_JEWEL: (f32, f32) = (0.0790, 0.7133);
const I_STANDBY: (f32, f32) = (0.0790, 0.8199);
const I_STANDBY_D: f32 = 0.0334;
/// The CHANNEL button (steps to the next channel) and BOOST's lamp button.
const I_BUTTON: (f32, f32) = (0.9156, 0.7105);
const I_BOOST: (f32, f32) = (0.9156, 0.7812);
/// The head's width in cabinet widths: 27 in on a 30 3/4 in 4x12.
const I_WIDTH: f32 = 0.878;

fn ibis_page(app: &mut App, p: &mut Painter, r: Rect) {
    let (iw0, ih0) = app.tex_size("ibis_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let cw = hw * AMP_CAB_W;
    let iw = cw * I_WIDTH;
    let head = Rect::new(r.x + (r.w - iw) / 2.0, r.y + 118.0, iw, iw * ih0 / iw0);
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "IBIS: a four-channel 100 W EL34 head based on the Bogner Ecstasy 104BV — click a lamp, a VOLUME or a GAIN name for its channel, drag knobs (Shift = fine, double-click = reset)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = iw / 1.6;
    let key = layout_key(r, 15);
    let (head_t, cab_t) = (app.tex("ibis_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    p.image(head_t, head);

    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(40, 34, 28, 150));
    for (i, &fx) in I_KNOB_X.iter().enumerate() {
        ibis_knob(app, p, i, at((fx, I_KNOB_Y)), iw * I_KNOB_D, rgba(40, 34, 28, 150));
    }

    // the channels: a click on either lamp, or the VOLUME or GAIN name over it, selects one
    let cur = app.params.channel.value() - spec::IBIS_CH1;
    let ld = iw * I_LAMP_D;
    for i in 0..4 {
        let on = cur == i as i32;
        let hit = Hit::Channel((spec::IBIS_CH1 + i as i32) as u8);
        for fx in I_LAMP_X[i] {
            let c = at((fx, I_LAMP_Y));
            if on {
                let [gr, gg, gb] = I_LAMP_GLOW[i];
                p.glow(Rect::centered(c.0, c.1, ld * 3.2, ld * 3.2), rgba(gr, gg, gb, 130), rgba(gr, gg, gb, 0), 0.2);
            }
            p.image(app.tex(if on { I_LAMP_ON[i] } else { I_LAMP_OFF[i] }), Rect::centered(c.0, c.1, ld, ld));
            if hot(app, hit) {
                ring(p, c, ld * 1.25);
            }
            app.hits.push((Rect::centered(c.0, c.1 + ld * 0.15, ld * 2.6, ld * 1.5), hit));
            let n = at((fx, I_NAME_Y));
            app.hits.push((Rect::centered(n.0, n.1, iw * 0.030, head.h * 0.028), hit));
        }
    }

    // the slides: a click moves one to its next position
    let sd = iw * I_SLIDE_D;
    let two = I_SLIDE_2.map(|(fx, i)| (fx, app.params.ibis_switches[i].value() as usize * 2, Hit::IbisSwitch(i as u8)));
    let three = I_SLIDE_3.map(|(fx, i)| {
        let v = app.params.ibis_selects[i].value().clamp(0, 2) as u8;
        (fx, v as usize, Hit::IbisSelect(i as u8, (v + 1) % 3))
    });
    for (fx, pos, hit) in two.into_iter().chain(three) {
        let c = at((fx, I_SLIDE_Y));
        p.image(app.tex(I_SLIDE_IMG[pos]), Rect::centered(c.0, c.1, sd, sd));
        let b = Rect::new(c.0 - sd * 0.52, c.1 - sd * 0.42, sd * 1.04, sd * 1.2);
        if hot(app, hit) {
            p.rrect_stroke(b, 2.0, 1.0, rgba(40, 34, 28, 130));
        }
        app.hits.push((b, hit));
    }

    // channel 3's and 4's stacks: a click on a gain mode's position or name throws the toggle there; MODERN is up for on
    let td = iw * I_MINI_D;
    for n in 0..2 {
        let c = at((I_MODE_X[n], I_MODE_Y));
        let k = spec::ibis::MODE + n;
        p.image(app.tex(I_TOGGLE_IMG[app.params.ibis_selects[k].value().clamp(0, 2) as usize]), Rect::centered(c.0, c.1, td, td));
        let th = td * 0.44;
        for m in 0..3 {
            let hit = Hit::IbisSelect(k as u8, m);
            let b = Rect::new(c.0 - sd * 0.52, c.1 + (m as f32 - 1.5) * th - td * 0.05, sd * 1.04, th);
            if hot(app, hit) {
                p.rrect_stroke(b, 2.0, 1.0, rgba(40, 34, 28, 130));
            }
            app.hits.push((b, hit));
        }
        let c = at((I_MODE_X[n], I_MODERN_Y));
        let k = spec::ibis::MODERN + n;
        let hit = Hit::IbisSwitch(k as u8);
        p.image(app.tex(I_TOGGLE_IMG[if app.params.ibis_switches[k].value() { 0 } else { 2 }]), Rect::centered(c.0, c.1, td, td));
        if hot(app, hit) {
            ring(p, c, td * 0.4);
        }
        app.hits.push((Rect::new(c.0 - sd * 0.52, c.1 - td * 0.64, sd * 1.04, td * 1.1), hit));
    }

    // CHANNEL steps through the four; BOOST lights while it is on
    let c = at(I_BUTTON);
    let bd = ld * 1.25;
    let next = Hit::Channel((spec::IBIS_CH1 + (cur + 1).rem_euclid(4)) as u8);
    p.image(app.tex("ibis_button.png"), Rect::centered(c.0, c.1, bd, bd));
    let area = |c: (f32, f32)| Rect::new(c.0 - iw * 0.016, c.1 - bd * 1.45, iw * 0.032, bd * 2.1);
    app.hits.push((area(c), next));
    let c = at(I_BOOST);
    let hit = Hit::IbisSwitch(spec::ibis::BOOST as u8);
    let boost = app.params.ibis_switches[spec::ibis::BOOST].value();
    if boost {
        p.glow(Rect::centered(c.0, c.1, bd * 3.0, bd * 3.0), rgba(255, 50, 45, 120), rgba(255, 50, 45, 0), 0.2);
    }
    p.image(app.tex(if boost { I_LAMP_ON[2] } else { I_LAMP_OFF[2] }), Rect::centered(c.0, c.1, bd, bd));
    if hot(app, hit) {
        ring(p, c, bd * 1.2);
    }
    app.hits.push((area(c), hit));

    // the jewel is the power switch, lit while audio runs; STANDBY's toggle is up for PLAY
    let on = app.audio.is_none() || app.audio_running();
    let c = at(I_JEWEL);
    let jd = ld * 1.75;
    if on {
        p.glow(Rect::centered(c.0, c.1, jd * 2.4, jd * 2.4), rgba(255, 50, 45, 110), rgba(255, 50, 45, 0), 0.2);
    }
    p.image(app.tex(if on { I_LAMP_ON[2] } else { I_LAMP_OFF[2] }), Rect::centered(c.0, c.1, jd, jd));
    if app.audio.is_some() {
        if hot(app, Hit::Power) {
            ring(p, c, jd * 1.12);
        }
        app.hits.push((Rect::centered(c.0, c.1, jd * 1.2, jd * 1.2), Hit::Power));
    }
    let c = at(I_STANDBY);
    let td = iw * I_STANDBY_D;
    p.image(app.tex(I_TOGGLE_IMG[if app.params.standby.value() { 2 } else { 0 }]), Rect::centered(c.0, c.1, td, td));
    if hot(app, Hit::Standby) {
        ring(p, c, td * 0.4);
    }
    app.hits.push((Rect::centered(c.0, c.1, iw * 0.034, td * 1.5), Hit::Standby));

    // the rear panel's PRESENCE, on a strip above the head
    let y = r.y + 78.0;
    p.text_in(Font::Bold, 7.5, "REAR PANEL", Rect::new(33.0, y, 70.0, 20.0), 0.0, 0.5, DIM);
    let name = spec::IBIS_KNOBS[spec::ibis::PRESENCE].name;
    let lw = text::measure(Font::Bold, 7.5, name) + 8.0;
    p.text_in(Font::Bold, 7.5, name, Rect::new(33.0 + 84.0, y, lw, 20.0), 0.0, 0.5, rgb(196, 200, 208));
    ibis_knob(app, p, spec::ibis::PRESENCE, (33.0 + 84.0 + lw + 17.0, y + 10.0), 32.0, rgba(235, 238, 245, 150));
}

/// One of the IBIS's knobs, `d` across, with a ring in `line` while the mouse is on it.
fn ibis_knob(app: &mut App, p: &mut Painter, i: usize, c: (f32, f32), d: f32, line: Color) {
    let k = Knob::Ibis(i);
    let v = app.params.knob(k).value();
    let t = d * I_KNOB_TEX_D / I_KNOB_D;
    let kr = Rect::centered(c.0, c.1, t, t);
    p.image(app.tex("ibis_knob.png"), kr);
    p.image_rotated(app.tex("ibis_pointer.png"), kr, (-150.0 + 300.0 * v).to_radians());
    if hot(app, Hit::Knob(k)) {
        p.ellipse_stroke(Rect::centered(c.0, c.1, d * 1.06, d * 1.06), 1.4, line);
    }
    app.hits.push((Rect::centered(c.0, c.1, d, d).inflate(4.0, 4.0), Hit::Knob(k)));
}

// -------------------------------------------------------------------- FALCON

// The FALCON: a black four-channel head based on the Diezel VH4 (dsp::amp_falcon), at the size of a VH4 and with its controls standing where
// that head's do. tools/cut_falcon.py cuts it and its sprites from the drawing in tools/falcon_panel.py, and prints these positions as
// fractions of falcon_head.png. The knobs are in the head's image; the page turns their pointers.
/// Channel 1's GAIN, the step to the next channel, and the step to the next knob (down and to the left).
const F_KNOB_0: (f32, f32) = (0.2735, 0.5811);
const F_KNOB_DX: f32 = 0.1056;
const F_KNOB_STEP: (f32, f32) = (-0.0289, 0.0756);
const F_KNOB_D: f32 = 0.0233;
/// The master section's: VOLUME, MIX, PRESENCE, DEEP.
const F_MASTER: [(f32, f32); 4] = [(0.7727, 0.5895), (0.7404, 0.6699), (0.7082, 0.7503), (0.6759, 0.8308)];
const F_MASTER_D: f32 = 0.0267;
const F_LAMP_Y: f32 = 0.5062;
const F_LAMP_D: f32 = 0.0178;
const F_TOGGLE_X: [f32; 2] = [0.3224, 0.4280];
const F_TOGGLE_D: f32 = 0.0300;
/// SEND 2, MUTE, STORE, INSERT.
const F_BUTTONS: [(f32, f32); 4] = [(0.8749, 0.7295), (0.9283, 0.7295), (0.8749, 0.8322), (0.9283, 0.8322)];
const F_STANDBY: (f32, f32) = (0.8752, 0.5596);
const F_POWER: (f32, f32) = (0.9286, 0.5596);
const F_ROCKER_D: f32 = 0.0534;
/// The head's width in cabinet widths: 29 in on a 30 3/4 in 4x12.
const F_WIDTH: f32 = 0.943;
/// The EFFECTS page, where INSERT goes.
const EFFECTS_PAGE: usize = 4;

/// Where a FALCON knob (`spec::FALCON_KNOBS` index) is, and how wide.
fn falcon_knob_at(i: usize) -> ((f32, f32), f32) {
    use spec::falcon::{MASTER, ROW};
    if i >= MASTER {
        return (F_MASTER[i - MASTER], F_MASTER_D);
    }
    let (c, k) = ((i / ROW) as f32, (i % ROW) as f32);
    ((F_KNOB_0.0 + c * F_KNOB_DX + k * F_KNOB_STEP.0, F_KNOB_0.1 + k * F_KNOB_STEP.1), F_KNOB_D)
}

fn falcon_page(app: &mut App, p: &mut Painter, r: Rect) {
    let (fw0, fh0) = app.tex_size("falcon_head.png");
    let (cw0, ch0) = app.tex_size("amp_cab.png");
    let hw = ((r.w - 100.0) / AMP_CAB_W).min(1400.0).max(600.0);
    let cw = hw * AMP_CAB_W;
    let fw = cw * F_WIDTH;
    let head = Rect::new(r.x + (r.w - fw) / 2.0, r.y + 96.0, fw, fw * fh0 / fw0);
    let cab = Rect::new(r.x + (r.w - cw) / 2.0, head.bottom() - head.h * 0.004, cw, cw * ch0 / cw0);
    let at = |f: (f32, f32)| (head.x + head.w * f.0, head.y + head.h * f.1);

    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "AMPLIFIER", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "FALCON: a four-channel 100 W head based on the Diezel VH4 — click a CH lamp for its channel, drag knobs (Shift = fine, double-click = reset). SEND 2 adds MIX as a solo boost, STORE saves a preset, INSERT opens the effects", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let u = fw / 1.6;
    let key = layout_key(r, 16);
    let (head_t, cab_t) = (app.tex("falcon_head.png"), app.tex("amp_cab.png"));
    p.shadow(
        2,
        key,
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| {
            op.image(cab_t, cab);
            op.image(head_t, head);
        },
        None,
    );
    p.image(cab_t, cab);
    // the valves behind the plate glow while the power is on, STANDBY or not (their heaters stay on), as the MYNA's do
    let glow = app.step_tubes();
    if glow < 1.0 {
        p.image(app.tex("falcon_head_off.png"), head);
    }
    if glow > 0.0 {
        p.image_tinted(head_t, head, [glow; 4]);
    }

    let ring = |p: &mut Painter, c: (f32, f32), d: f32| p.ellipse_stroke(Rect::centered(c.0, c.1, d, d), 1.4, rgba(30, 30, 34, 170));
    for i in 0..spec::FALCON_KNOBS.len() {
        let (f, d) = falcon_knob_at(i);
        let (c, d) = (at(f), fw * d);
        let k = Knob::Falcon(i);
        let v = app.params.knob(k).value();
        p.image_rotated(app.tex("falcon_pointer.png"), Rect::centered(c.0, c.1, d, d), (-150.0 + 300.0 * v).to_radians());
        if hot(app, Hit::Knob(k)) {
            ring(p, c, d * 1.16);
        }
        app.hits.push((Rect::centered(c.0, c.1, d, d).inflate(3.0, 3.0), Hit::Knob(k)));
    }

    // the buttons, lit while on: the channels', then SEND 2, MUTE, STORE (never lit) and INSERT (while a post effect is on)
    let cur = app.params.channel.value() - spec::FALCON_CH1;
    let ld = fw * F_LAMP_D;
    let sw = |i: usize| (app.params.falcon_switches[i].value(), Hit::FalconSwitch(i as u8));
    let inserted = app.params.post.iter().any(|f| f.on.value());
    let mut buttons: Vec<((f32, f32), bool, Hit, bool)> = (0..4).map(|i| ((F_KNOB_0.0 + i as f32 * F_KNOB_DX, F_LAMP_Y), cur == i, Hit::Channel((spec::FALCON_CH1 + i) as u8), true)).collect();
    for (f, (on, hit)) in F_BUTTONS.into_iter().zip([sw(spec::falcon::SEND_2), sw(spec::falcon::MUTE), (false, Hit::Save), (inserted, Hit::Tab(EFFECTS_PAGE))]) {
        buttons.push((f, on, hit, false));
    }
    for (f, on, hit, channel) in buttons {
        let c = at(f);
        if on {
            p.glow(Rect::centered(c.0, c.1, ld * 2.2, ld * 2.2), rgba(255, 40, 30, 100), rgba(255, 40, 30, 0), 0.2);
            p.image(app.tex("falcon_lamp.png"), Rect::centered(c.0, c.1, ld, ld));
        }
        if hot(app, hit) {
            ring(p, c, ld * 0.98);
        }
        // (with its name: beside a channel's, under the others)
        app.hits.push((if channel { Rect::new(c.0 - ld * 0.6, c.1 - ld * 0.6, ld * 2.3, ld * 1.2) } else { Rect::new(c.0 - ld * 0.9, c.1 - ld * 0.6, ld * 1.8, ld * 1.7) }, hit));
    }

    // the BRIGHTs, up for on
    let td = fw * F_TOGGLE_D;
    for (i, fx) in F_TOGGLE_X.into_iter().enumerate() {
        let c = at((fx, F_LAMP_Y));
        let (on, hit) = sw(spec::falcon::BRIGHT + i);
        if on {
            p.image(app.tex("falcon_toggle_up.png"), Rect::centered(c.0, c.1, td, td));
        }
        if hot(app, hit) {
            ring(p, c, td * 0.72);
        }
        app.hits.push((Rect::new(c.0 - td * 0.4, c.1 - td * 0.42, td * 1.5, td * 0.84), hit));
    }

    // the rockers: as the head's image has them while the amp plays; POWER only where the app owns the audio device
    let rd = fw * F_ROCKER_D;
    let off = !(app.audio.is_none() || app.audio_running());
    for (f, off, hit) in [(F_STANDBY, app.params.standby.value(), Hit::Standby), (F_POWER, off, Hit::Power)] {
        let c = at(f);
        if off {
            p.image(app.tex("falcon_rocker.png"), Rect::centered(c.0, c.1, rd, rd));
        }
        if hit == Hit::Power && app.audio.is_none() {
            continue;
        }
        let b = Rect::centered(c.0, c.1, rd * 0.5, rd * 0.88);
        if hot(app, hit) {
            p.rrect_stroke(b, 3.0, 1.4, rgba(30, 30, 34, 170));
        }
        app.hits.push((b, hit));
    }
}

// ===================================================================== cab page

/// One cabinet graphic per speaker model, all cut from the same 4x12 render (tools/cut_cab.py) so they share one
/// pixel scale: the miked speaker's centre is in cab_412.png pixels of that image.
struct CabArt {
    img: &'static str,
    spk: (f32, f32),
}
/// 4x12 V30, 2x12 Alnico, 1x12 Open, USER IR (shown as the 4x12). The miked speaker is the top right one where
/// there are two columns, as in the concept.
const CAB_ART: [CabArt; 4] = [
    CabArt { img: "cab_412.png", spk: (964.0, 391.0) },
    CabArt { img: "cab_212.png", spk: (964.0, 391.0) },
    CabArt { img: "cab_112.png", spk: (358.0, 391.0) },
    CabArt { img: "cab_412.png", spk: (964.0, 391.0) },
];
/// Cone radius in those pixels, and the 4x12's width (which sets the scale).
const CAB_SPK_R: f32 = 181.6;
const CAB_412_W: f32 = 1332.0;
// The mic's head centre and tail (where the stand clamps on) as fractions of cab_mic.png (measured by
// tools/cut_cab.py on concepts/cab412_A2mic_1_clone.png).
const MIC_HEAD: (f32, f32) = (0.19, 0.5);
const MIC_TAIL: (f32, f32) = (0.97, 0.55);
/// Mic width relative to the 4x12 at DISTANCE 0, as in the concept.
const MIC_W: f32 = 0.195;

struct CabLayout {
    /// Where the 4x12 would stand: it sets the scale, and the smaller cabs stand centred on the same floor in it.
    slot: Rect,
    bx: Rect,
    panel: Rect,
    spk: (f32, f32),
    spk_r: f32,
    img: &'static str,
}

fn cab_layout(app: &App, r: Rect) -> CabLayout {
    let (cw0, ch0) = app.tex_size("cab_412.png");
    let pw = 380.0;
    // room for the title above and the mic stand's feet and the mic readout below
    // and room between the cab and the panel for the mic stand
    let gap = 150.0;
    let h = (r.h - 170.0).min((r.w - pw - gap - 80.0) * ch0 / cw0).max(300.0);
    let w = h * cw0 / ch0;
    let total = w + gap + pw;
    let (x0, y0) = (r.x + (r.w - total) / 2.0, r.y + 96.0);
    let slot = Rect::new(x0, y0, w, h);
    let art = &CAB_ART[app.params.cab_model.value().clamp(0, 3) as usize];
    let k = w / CAB_412_W;
    let (aw, ah) = app.tex_size(art.img);
    let (bw, bh) = (aw * k, ah * k);
    let bx = Rect::new(slot.cx() - bw / 2.0, slot.bottom() - bh, bw, bh);
    CabLayout {
        slot,
        bx,
        panel: Rect::new(slot.right() + gap, y0, pw, h),
        spk: (bx.x + art.spk.0 * k, bx.y + art.spk.1 * k),
        spk_r: CAB_SPK_R * k,
        img: art.img,
    }
}

/// Mic position for a drag to `x`: the dust cap at the speaker's centre, the cone towards the middle of the cab.
pub fn mic_value(app: &App, x: f32) -> Option<f32> {
    let (w, h) = app.size();
    let l = cab_layout(app, Rect::new(0.0, HEADER, w, h - HEADER));
    Some(((l.spk.0 - x) / (l.spk_r * 0.92)).clamp(0.0, 1.0))
}

/// The mic image for the current MIC POS and DISTANCE: the head on the speaker, further mics drawn smaller.
fn mic_rect(app: &App, l: &CabLayout, pos: f32, dist: f32) -> Rect {
    let (mw0, mh0) = app.tex_size("cab_mic.png");
    let mw = l.slot.w * MIC_W * (1.0 - 0.22 * dist);
    let mh = mw * mh0 / mw0;
    let head = (l.spk.0 - pos * l.spk_r * 0.92, l.spk.1);
    Rect::new(head.0 - mw * MIC_HEAD.0, head.1 - mh * MIC_HEAD.1, mw, mh)
}

/// Boom from the mic's tail down to a knuckle right of the cab, then the pole and tripod on the floor.
fn mic_stand(op: &mut Painter, l: &CabLayout, mic: Rect, shadow: bool) {
    let tail = (mic.x + mic.w * MIC_TAIL.0, mic.y + mic.h * MIC_TAIL.1);
    let s = l.slot.w / 666.0;
    let floor = l.bx.bottom() + 6.0 * s;
    // on the shorter cabs the knuckle stays well above the floor
    let knuckle = (l.bx.right() + 56.0 * s, (l.spk.1 + 210.0 * s).min(floor - 90.0 * s));
    let pole = (knuckle.0, floor - 16.0 * s);
    let (dark, lit) = if shadow { ([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]) } else { (rgb(20, 20, 23), rgba(255, 255, 255, 34)) };
    let legs = [(-56.0, 14.0), (50.0, 18.0), (6.0, 8.0)];
    for (dx, dy) in legs {
        op.line(pole.0, pole.1, pole.0 + dx * s, floor + dy * s, 5.0 * s, dark);
    }
    op.line(knuckle.0, knuckle.1, pole.0, pole.1, 7.0 * s, dark);
    op.line(tail.0, tail.1, knuckle.0, knuckle.1, 6.0 * s, dark);
    if !shadow {
        op.line(knuckle.0 - 2.0 * s, knuckle.1, pole.0 - 2.0 * s, pole.1, 1.5 * s, lit);
        op.line(tail.0, tail.1 - 2.0 * s, knuckle.0, knuckle.1 - 2.0 * s, 1.5 * s, lit);
    }
    op.ellipse(Rect::centered(knuckle.0, knuckle.1, 16.0 * s, 16.0 * s), dark);
    op.ellipse(Rect::centered(tail.0, tail.1, 11.0 * s, 11.0 * s), dark);
    if !shadow {
        op.ellipse(Rect::centered(knuckle.0 - 2.0 * s, knuckle.1 - 2.0 * s, 6.0 * s, 6.0 * s), rgba(255, 255, 255, 40));
    }
}

fn cab_page(app: &mut App, p: &mut Painter, r: Rect) {
    let l = cab_layout(app, r);
    let (bx, panel) = (l.bx, l.panel);
    let model = app.params.cab_model.value().clamp(0, 3) as u64;
    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "CABINET", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "Speaker model, mic and room — drag the mic across the speaker (dust cap to cone), or load your own IR", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    // GPU soft shadows like the amp page: the cab on the slate, then the mic and its stand on the cab
    let u = l.slot.w / 1.6;
    let cab_t = app.tex(l.img);
    p.shadow(
        4,
        layout_key(r, 11 + (model << 4)),
        [
            ShadowTerm { dx: u * 0.012, dy: u * 0.006, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.07, dy: u * 0.035, blur: u * 0.05, strength: 0.5 },
            ShadowTerm { dx: u * 0.16, dy: u * 0.08, blur: u * 0.16, strength: 0.4 },
        ],
        |op| op.image(cab_t, bx),
        None,
    );
    p.image(cab_t, bx);

    // the mic: drag across the speaker from the dust cap (centre) to the cone
    let (pos, dist) = (app.params.cab[0].value(), app.params.cab[1].value());
    let mic = mic_rect(app, &l, pos, dist);
    let mic_t = app.tex("cab_mic.png");
    let md = mic.h;
    let mic_key = layout_key(r, 12 + (model << 4)) ^ ((pos * 4096.0) as u64) << 1 ^ ((dist * 4096.0) as u64) << 14;
    p.shadow(
        5,
        mic_key,
        [
            ShadowTerm { dx: md * 0.06, dy: md * 0.1, blur: md * 0.05, strength: 0.6 },
            ShadowTerm { dx: md * 0.2, dy: md * 0.3, blur: md * 0.16, strength: 0.45 },
            ShadowTerm { dx: md * 0.4, dy: md * 0.6, blur: md * 0.4, strength: 0.3 },
        ],
        |op| {
            mic_stand(op, &l, mic, true);
            op.image(mic_t, mic);
        },
        None,
    );
    mic_stand(p, &l, mic, false);
    p.image(mic_t, mic);
    if hot(app, Hit::Mic) || pressed(app, Hit::Mic) {
        let head = Rect::centered(mic.x + mic.w * MIC_HEAD.0, mic.y + mic.h * MIC_HEAD.1, mic.h * 1.05, mic.h * 1.05);
        p.ellipse_stroke(head, 2.0, with_alpha(ACCENT, 180));
    }
    let lbl = format!("MIC  {} · {}", (spec::CAB_KNOBS[0].fmt)(pos), (spec::CAB_KNOBS[1].fmt)(dist));
    p.text_in(Font::Bold, 8.5, &lbl, Rect::new(l.slot.x, bx.bottom() + 40.0, l.slot.w, 20.0), 0.5, 0.5, ACCENT);
    // grab the mic itself, or anywhere along the speaker's row
    app.hits.push((mic, Hit::Mic));
    app.hits.push((Rect::new(l.spk.0 - l.spk_r, l.spk.1 - mic.h / 2.0 - 10.0, l.spk_r * 1.3, mic.h + 20.0), Hit::Mic));

    // control panel
    box_shadow(p, panel, 12.0, 140, 6.0, 10.0);
    p.grad(panel, 12.0, rgba(33, 33, 36, 235), rgba(16, 16, 19, 235));
    p.rrect_stroke(panel, 12.0, 1.0, with_alpha(ACCENT, 90));
    p.text(Font::Bold, 14.0, "CABINET", panel.x + 18.0, panel.y + 20.0, ACCENT);
    if app.params.channel.value() == spec::ACOUSTIC {
        p.text(Font::Bold, 8.0, "SPEAKER MODEL — bypassed on the acoustic channel", panel.x + 22.0, panel.y + 64.0, DIM);
    } else {
        p.text(Font::Bold, 8.0, "SPEAKER MODEL", panel.x + 22.0, panel.y + 64.0, DIM);
    }
    p.text(Font::Bold, 8.0, "MICROPHONE — drag the mic across the speaker", panel.x + 22.0, panel.y + 226.0, DIM);
    let cab_on = app.params.cab_on.value();
    switch(app, p, Rect::new(panel.right() - 104.0, panel.y + 22.0, 84.0, 28.0), "CAB ON", Hit::CabOn, cab_on, rgb(80, 180, 255));
    let model = app.params.cab_model.value();
    for i in 0..4u8 {
        let br = Rect::new(panel.x + 20.0 + (i % 2) as f32 * 172.0, panel.y + 86.0 + (i / 2) as f32 * 40.0, 164.0, 32.0);
        button(app, p, br, spec::CAB_MODELS[i as usize], Hit::CabModel(i), model == i as i32, 8.5);
    }
    button(app, p, Rect::new(panel.x + 20.0, panel.y + 176.0, 120.0, 30.0), "LOAD IR…", Hit::LoadIr, false, 8.5);
    let ir_name = app
        .shared
        .user_ir
        .lock()
        .unwrap()
        .as_ref()
        .map(|u| std::path::Path::new(&u.path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
        .unwrap_or_else(|| "no IR loaded".into());
    p.text_fit(Font::Regular, 8.5, &ir_name, Rect::new(panel.x + 150.0, panel.y + 176.0, panel.w - 170.0, 30.0), 0.0, DIM);

    let (ks, gx) = (66.0, (panel.w - 40.0) / 2.0);
    let img = app.tex("knob.png");
    for i in 0..4 {
        let cx = panel.x + 20.0 + gx * (i % 2) as f32 + gx / 2.0;
        let mut cy = panel.y + 322.0 + (i / 2) as f32 * 124.0;
        if cy + ks / 2.0 > panel.bottom() - 30.0 {
            cy = panel.bottom() - 30.0 - ks / 2.0;
        }
        let kr = Rect::centered(cx, cy, ks, ks);
        knob(app, p, kr, Knob::Cab(i), img, KnobLook { pointer_to: 0.44, ticks: Some(with_alpha(ACCENT, 150)), baked_shadow: false });
        p.text_in(Font::ArialBold, 7.5, spec::CAB_KNOBS[i].name, Rect::new(kr.x - 30.0, kr.y - 26.0, kr.w + 60.0, 14.0), 0.5, 0.5, TEXT);
    }
}

// ===================================================================== graphic EQ page

/// The rack unit (eq_panel.png, cut from concepts/eq_AR_3_level.png by tools/cut_eq.py): width / height.
const EQ_ASPECT: f32 = 2.3309;
/// Inside the display's bezel, as fractions of the panel: x0, y0, x1, y1.
const EQ_GLASS: [f32; 4] = [0.0729, 0.1020, 0.9263, 0.4472];
/// The rows of values above the sliders and names below them, down the panel's height.
const EQ_VALUE_Y: f32 = 0.462;
const EQ_NAME_Y: f32 = 0.925;
/// Height of an EQ slider's thumb.
pub const FADER_THUMB_H: f32 = 20.0;
/// Height / width of eq_thumb.png.
const EQ_THUMB_ASPECT: f32 = 94.0 / 192.0;
/// The response display spans ±this many dB.
const EQ_VIEW_DB: f32 = 18.0;

fn eq_page(app: &mut App, p: &mut Painter, r: Rect) {
    const GLOW: Color = [225.0 / 255.0, 230.0 / 255.0, 242.0 / 255.0, 1.0];
    const CORE: Color = [255.0 / 255.0, 255.0 / 255.0, 255.0 / 255.0, 1.0];
    p.fill(r, SLATE);
    p.text(Font::Semibold, 15.0, "GRAPHIC EQ", 30.0, r.y + 20.0, rgb(240, 242, 245));
    p.text(Font::Regular, 9.0, "Nine octave bands after the cab, before the post effects — drag a slider (double-click = 0 dB, wheel = fine steps)", 33.0, r.y + 52.0, rgba(205, 210, 220, 150));

    let on = app.params.eq_on.value();
    let vals: Vec<f32> = app.params.eq.iter().map(|k| k.value()).collect();

    // the rack unit, as large as fits under the title
    let (top, bottom) = (r.y + 84.0, r.bottom() - 30.0);
    let mut uw = (r.w - 120.0).min(1300.0);
    if uw / EQ_ASPECT > bottom - top {
        uw = (bottom - top) * EQ_ASPECT;
    }
    let uh = uw / EQ_ASPECT;
    let unit = Rect::new(r.x + (r.w - uw) / 2.0, top + ((bottom - top - uh) / 2.0).max(0.0), uw, uh);
    let px = |f: f32| unit.x + f * uw;
    let py = |f: f32| unit.y + f * uh;
    let panel_t = app.tex("eq_panel.png");
    let thumb_t = app.tex("eq_thumb.png");
    let u = uw / 1.6;
    p.shadow(
        4,
        layout_key(r, 40),
        [
            ShadowTerm { dx: u * 0.008, dy: u * 0.012, blur: u * 0.01, strength: 0.6 },
            ShadowTerm { dx: u * 0.03, dy: u * 0.05, blur: u * 0.05, strength: 0.45 },
            ShadowTerm { dx: u * 0.06, dy: u * 0.1, blur: u * 0.14, strength: 0.35 },
        ],
        |op| op.image(panel_t, unit),
        None,
    );
    p.image(panel_t, unit);

    // EQ ON and FLAT, top right above the unit
    switch(app, p, Rect::new(unit.right() - 84.0, r.y + 22.0, 84.0, 28.0), "EQ ON", Hit::EqOn, on, rgb(236, 240, 248));
    button(app, p, Rect::new(unit.right() - 160.0, r.y + 22.0, 64.0, 28.0), "FLAT", Hit::EqFlat, false, 8.0);

    // response display on the glass: log frequency 20 Hz–20 kHz, ±18 dB
    let scr = Rect::new(px(EQ_GLASS[0]), py(EQ_GLASS[1]), (EQ_GLASS[2] - EQ_GLASS[0]) * uw, (EQ_GLASS[3] - EQ_GLASS[1]) * uh);
    let fx = |f: f64| scr.x + scr.w * ((f / 20.0).ln() / 1000f64.ln()) as f32;
    let dy = |d: f64| scr.cy() - (d as f32 / EQ_VIEW_DB) * (scr.h / 2.0 - 8.0);
    for d in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = dy(d);
        p.fill(Rect::new(scr.x + 4.0, y, scr.w - 8.0, 1.0), rgba(255, 255, 255, if d == 0.0 { 36 } else { 12 }));
        let lbl = if d == 0.0 { "0".to_string() } else { format!("{:+}", d) };
        p.text_in(Font::Regular, 6.5, &lbl, Rect::new(scr.x + 8.0, y - 10.0, 30.0, 10.0), 0.0, 1.0, rgba(255, 255, 255, 60));
    }
    for (i, f) in spec::EQ_FREQS.iter().enumerate() {
        let x = fx(*f);
        p.fill(Rect::new(x, scr.y + 4.0, 1.0, scr.h - 8.0), rgba(255, 255, 255, 10));
        p.text_in(Font::Regular, 6.5, spec::EQ_KNOBS[i].name, Rect::new(x - 20.0, scr.bottom() - 16.0, 40.0, 12.0), 0.5, 0.5, rgba(255, 255, 255, 60));
    }
    p.push_clip(scr.inflate(-3.0, -3.0));
    // at the running rate, so the top band's squeeze towards Nyquist shows as it sounds
    let fs = app.shared.sample_rate.load(Ordering::Relaxed) as f64;
    let fs = if fs > 0.0 { fs } else { 48000.0 };
    let n = 180;
    let resp = crate::dsp::eq::response(&vals, fs);
    let pts: Vec<(f32, f32)> = (0..=n)
        .map(|k| {
            let f = 20.0 * 1000f64.powf(k as f64 / n as f64);
            (fx(f), dy(resp(f.min(0.499 * fs)).clamp(-40.0, 40.0)))
        })
        .collect();
    // a soft white glow round a bright core, like the concept's display
    let passes: &[(f32, Color)] = if on { &[(14.0, with_alpha(GLOW, 18)), (6.0, with_alpha(GLOW, 60)), (2.2, CORE)] } else { &[(2.0, with_alpha(DIM, 150))] };
    for &(w, c) in passes {
        for s in pts.windows(2) {
            p.line(s[0].0, s[0].1, s[1].0, s[1].1, w, c);
        }
    }
    p.pop_clip();
    if !on {
        p.text_in(Font::Bold, 8.0, "BYPASSED", Rect::new(scr.right() - 110.0, scr.y + 8.0, 100.0, 14.0), 1.0, 0.5, DIM);
    }

    // sliders: nine bands, a gap, then LEVEL
    let (left, right) = (unit.x + 64.0, unit.right() - 22.0);
    let sw = (right - left) / (spec::EQ_KNOBS.len() as f32 + 0.6);
    // the thumb's centre travels from just under the values to just over the names
    let (vy, ny) = (py(EQ_VALUE_Y), py(EQ_NAME_Y));
    let (y0, y1) = (vy + 28.0, ny - 12.0);
    let ty = |v: f32| y1 - v * (y1 - y0);
    for d in [-12.0f32, -6.0, 0.0, 6.0, 12.0] {
        let y = ty(0.5 + d / (2.0 * spec::EQ_RANGE_DB as f32));
        let lbl = if d == 0.0 { "0 dB".to_string() } else { format!("{:+}", d) };
        p.text_in(Font::ArialBold, 6.5, &lbl, Rect::new(left - 46.0, y - 6.0, 38.0, 12.0), 1.0, 0.5, DIM);
    }
    let fader_hot = |app: &App, k: Knob| hot(app, Hit::Fader(k)) || pressed(app, Hit::Fader(k));
    let mut caps: Vec<(Rect, f32, bool)> = Vec::with_capacity(spec::EQ_KNOBS.len());
    for i in 0..spec::EQ_KNOBS.len() {
        let k = Knob::Eq(i);
        let level = i == spec::EQ_BANDS;
        let cx = left + sw * (i as f32 + 0.5 + if level { 0.6 } else { 0.0 });
        let v = vals[i];
        if level {
            let sx = cx - sw * 0.8;
            p.fill(Rect::new(sx, y0 - 8.0, 1.0, y1 - y0 + 16.0), rgba(255, 255, 255, 30));
        }
        // scale ticks
        for t in 0..=8 {
            let y = y0 + (y1 - y0) * t as f32 / 8.0;
            let half = if t == 4 { sw * 0.34 } else if t % 2 == 0 { sw * 0.26 } else { sw * 0.18 };
            p.fill(Rect::new(cx - half, y, half * 2.0, 1.0), rgba(255, 255, 255, if t == 4 { 70 } else { 26 }));
        }
        // the slot, lit from 0 dB to the thumb
        let slot = Rect::new(cx - 3.0, y0 - 4.0, 6.0, y1 - y0 + 8.0);
        p.rrect(slot, 3.0, rgb(4, 4, 4));
        p.rrect_stroke(slot, 3.0, 1.0, rgba(255, 255, 255, 22));
        let (ym, yt) = (ty(0.5), ty(v));
        if on && (yt - ym).abs() > 0.5 {
            p.rrect(Rect::new(cx - 2.0, ym.min(yt), 4.0, (yt - ym).abs()), 2.0, with_alpha(GLOW, 200));
        }
        // the thumb
        let tw = (sw * 0.6).clamp(26.0, 46.0);
        let th = FADER_THUMB_H;
        // chrome cap (eq_thumb.png, from concepts/fader_td_F_2.png): drawn after the loop, over its soft shadow
        let iw = tw + 4.0;
        caps.push((Rect::centered(cx, yt, iw, iw * EQ_THUMB_ASPECT), tw, fader_hot(app, k)));
        // value above the slot, name below
        let val = (spec::EQ_KNOBS[i].fmt)(v);
        p.text_in(Font::Bold, 7.5, &val, Rect::new(cx - sw / 2.0, vy, sw, 14.0), 0.5, 0.5, if fader_hot(app, k) { ACCENT } else { TEXT });
        let name = if level { "LEVEL".to_string() } else { format!("{} Hz", spec::EQ_KNOBS[i].name.replace('K', "k")) };
        p.text_in(Font::ArialBold, 7.0, &name, Rect::new(cx - sw / 2.0, ny, sw, 12.0), 0.5, 0.5, if level { ACCENT } else { DIM });
        app.hits.push((Rect::new(cx - sw / 2.0, y0 - th / 2.0 - 2.0, sw, y1 - y0 + th + 4.0), Hit::Fader(k)));
        app.fader_tracks.push((k, Rect::new(cx - 1.0, y0, 2.0, y1 - y0)));
    }

    // GPU soft shadows like the pedal pages (light from the upper left), re-rendered when a fader moves
    let cw = caps.first().map_or(40.0, |c| c.1);
    let key = caps.iter().fold(layout_key(r, 50), |h, c| h.rotate_left(7) ^ (c.0.y * 4.0) as u64);
    let occ = caps.iter().map(|c| c.0).collect::<Vec<_>>();
    p.shadow(
        6,
        key,
        [
            ShadowTerm { dx: cw * 0.05, dy: cw * 0.025, blur: cw * 0.04, strength: 0.75 },
            ShadowTerm { dx: cw * 0.2, dy: cw * 0.1, blur: cw * 0.12, strength: 0.6 },
            ShadowTerm { dx: cw * 0.4, dy: cw * 0.2, blur: cw * 0.3, strength: 0.4 },
        ],
        |op| {
            for c in &occ {
                op.image(thumb_t, *c);
            }
        },
        None,
    );
    let s = if on { 1.0 } else { 0.6 };
    for (cap, tw, is_hot) in caps {
        p.image_tinted(thumb_t, cap, [s, s, s, 1.0]);
        if is_hot {
            p.rrect(Rect::new(cap.cx() - tw / 2.0 + 6.0, cap.bottom() + 1.0, tw - 12.0, 2.0), 1.0, ACCENT);
        }
    }
}

// ===================================================================== tuner

const STRINGS: [(&str, f64); 6] = [("E2", 40.0), ("A2", 45.0), ("D3", 50.0), ("G3", 55.0), ("B3", 59.0), ("E4", 64.0)];

const LED_GREEN: Color = [80.0 / 255.0, 1.0, 130.0 / 255.0, 1.0];
const LED_AMBER: Color = [1.0, 170.0 / 255.0, 40.0 / 255.0, 1.0];
const LED_RED: Color = [1.0, 60.0 / 255.0, 50.0 / 255.0, 1.0];
const LED_WHITE: Color = [235.0 / 255.0, 235.0 / 255.0, 225.0 / 255.0, 1.0];
const LED_GHOST: Color = [1.0, 1.0, 1.0, 14.0 / 255.0];

/// Meter colour for a cents offset.
fn led_col(c: f64) -> Color {
    let a = c.abs();
    if a <= 5.0 {
        LED_GREEN
    } else if a <= 25.0 {
        LED_AMBER
    } else {
        LED_RED
    }
}

/// One LED dot, with a soft halo when lit.
fn led_dot(p: &mut Painter, cx: f32, cy: f32, d: f32, col: Color, glow: bool) {
    if glow {
        p.glow(Rect::centered(cx, cy, d * 3.2, d * 3.2), with_alpha(col, 70), with_alpha(col, 0), 0.0);
    }
    p.ellipse(Rect::centered(cx, cy, d, d), col);
}

/// Width of `s` as an LED dot matrix `rows` cells tall, in cells × `pitch`.
fn led_text_w(s: &str, rows: u32, pitch: f32) -> f32 {
    text::dot_mask(Font::ArialBold, s, rows).w as f32 * pitch
}

/// Draws `s` as an LED dot matrix with its left edge at `x` and its baseline at `baseline` (px).
/// `glow` adds a halo per lit dot.
#[allow(clippy::too_many_arguments)]
fn led_text(p: &mut Painter, s: &str, x: f32, baseline: f32, rows: u32, pitch: f32, col: Color, glow: bool, fine: bool) {
    let m = text::dot_mask(Font::ArialBold, s, rows);
    let top = baseline - m.baseline as f32 * pitch;
    let glow = glow && col[3] > 0.5;
    // the smallest dots are drawn a touch fuller so they don't fade out
    let d = pitch * if fine { 0.9 } else { 0.85 };
    for y in 0..m.h {
        for xx in 0..m.w {
            if m.on(xx, y) {
                led_dot(p, x + (xx as f32 + 0.5) * pitch, top + (y as f32 + 0.5) * pitch, d, col, glow);
            }
        }
    }
}

/// The tuner is laid out in a fixed design space (the cent meter spans x 0..900, the readout starts at y 0)
/// and drawn at a fixed size, centred in the page.
struct TunerLayout {
    ox: f32,
    oy: f32,
    s: f32,
}

impl TunerLayout {
    // the block: glass bezel to the CLOSE button, in design units
    const LEFT: f32 = -74.0;
    const TOP: f32 = 38.0;
    const W: f32 = 1048.0;
    const H: f32 = 508.0;

    fn new(r: Rect) -> TunerLayout {
        // keep clear of the TUNER title at the top left
        let (top_pad, side_pad, bottom_pad) = (70.0, 30.0, 20.0);
        // fixed size, shrinking only if the page is ever too small to hold it
        let s = ((r.w - 2.0 * side_pad) / Self::W).min((r.h - top_pad - bottom_pad) / Self::H).clamp(0.4, 1.0);
        let ox = r.x + (r.w - Self::W * s) / 2.0 - Self::LEFT * s;
        let oy = (r.y + (r.h - Self::H * s) / 2.0).max(r.y + top_pad) - Self::TOP * s;
        TunerLayout { ox, oy, s }
    }
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.s
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.s
    }
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(self.x(x), self.y(y), w * self.s, h * self.s)
    }
    /// Text in design units: `x`/`base` are the left edge and baseline, `pitch` the design dot spacing.
    #[allow(clippy::too_many_arguments)]
    fn led(&self, p: &mut Painter, s: &str, x: f32, base: f32, rows: u32, pitch: f32, col: Color) {
        led_text(p, s, self.x(x), self.y(base), rows, pitch * self.s, col, pitch >= 2.5, pitch < 2.5);
    }
    /// `led` centred on `cx`.
    #[allow(clippy::too_many_arguments)]
    fn led_c(&self, p: &mut Painter, s: &str, cx: f32, base: f32, rows: u32, pitch: f32, col: Color) {
        self.led(p, s, cx - led_text_w(s, rows, pitch) / 2.0, base, rows, pitch, col);
    }
}

fn tuner(app: &mut App, p: &mut Painter, r: Rect, dt: f64) {
    p.fill(r, rgb(9, 9, 9));
    p.text(Font::Bold, 15.0, "TUNER", 28.0, r.y + 18.0, with_alpha(ACCENT, 220));
    p.text(Font::Regular, 9.0, "Play a single string and let it ring.  T, Esc or a click on empty space closes the tuner.", 31.0, r.y + 48.0, rgba(230, 220, 200, 160));

    let l = TunerLayout::new(r);
    let s = l.s;
    let (mw, cx) = (900.0, 450.0);
    let (my, strobe_y) = (254.0, 346.0);

    // glossy glass screen behind the readout, meter and strobe
    let screen = l.r(-68.0, 44.0, 1036.0, 356.0);
    // a click on the empty space closes the tuner; the screen with its bezel and the row of controls don't count
    app.hits.push((r, Hit::TunerBack));
    app.hits.push((screen.inflate(6.0 * s, 6.0 * s), Hit::Block));
    app.hits.push((l.r(cx - 150.0, 460.0, 400.0, 32.0), Hit::Block));
    box_shadow(p, Rect::new(screen.x, screen.y + 8.0 * s, screen.w, screen.h), 16.0 * s, 120, 0.0, 6.0 * s);
    for (k, c) in [rgb(30, 30, 33), rgb(150, 150, 155), rgb(70, 70, 74), rgb(20, 20, 22)].into_iter().enumerate() {
        let i = k as f32 * 1.5 * s;
        p.rrect_stroke(screen.inflate(6.0 * s - i, 6.0 * s - i), 16.0 * s - i, 2.0 * s, c);
    }
    p.image_rounded(app.tex("tuner_glass.jpg"), screen, [0.0, 0.0, 1.0, 1.0], 12.0 * s);

    let sig = app.tuner.has_signal;
    let (note, oct, cents) = if sig { app.tuner.describe(app.tuner.frequency) } else { ("-", 0, 0.0) };
    let ac = cents.abs();
    let col = if !sig { rgb(120, 120, 120) } else if ac < 3.0 { LED_GREEN } else if ac < 15.0 { LED_AMBER } else { LED_RED };

    // note: big dot-matrix letter with the octave beside it
    let nw = led_text_w(note, 30, 3.0);
    let nx = cx - nw / 2.0;
    if sig {
        p.glow(l.r(cx - 130.0, 34.0, 260.0, 160.0), with_alpha(col, 34), with_alpha(col, 0), 0.0);
    }
    l.led(p, note, nx, 156.0, 30, 3.0, col);
    if sig {
        l.led(p, &oct.to_string(), nx + nw + 8.0, 156.0, 16, 2.5, col);
    }

    // frequency and cents
    if sig {
        let hz = format!("{:.2} HZ", app.tuner.frequency);
        let ct = format!("{}{:.1} ¢", if cents >= 0.0 { "+" } else { "" }, cents);
        let (w1, w2) = (led_text_w(&hz, 12, 1.875), led_text_w(&ct, 12, 1.875));
        let x0 = cx - (w1 + 30.0 + w2) / 2.0;
        l.led(p, &hz, x0, 198.0, 12, 1.875, LED_WHITE);
        l.led(p, &ct, x0 + w1 + 30.0, 198.0, 12, 1.875, col);
    } else {
        l.led_c(p, "WAITING FOR A NOTE", cx, 198.0, 12, 1.875, rgb(150, 150, 150));
    }

    // nearest standard-tuning string
    let midi = if sig { 69.0 + 12.0 * (app.tuner.frequency / app.tuner.reference_a).log2() } else { -100.0 };
    let mut nearest = None;
    let mut best = 1.5;
    for (i, (_, m)) in STRINGS.iter().enumerate() {
        if (midi - m).abs() < best {
            best = (midi - m).abs();
            nearest = Some(i);
        }
    }
    for (i, (name, _)) in STRINGS.iter().enumerate() {
        let bx = cx - 174.0 + i as f32 * 58.0 + 4.0;
        let b = l.r(bx, 208.0, 50.0, 24.0);
        let on = nearest == Some(i);
        if on {
            p.glow(b.inflate(10.0 * s, 10.0 * s), with_alpha(col, 40), with_alpha(col, 0), 0.4);
        }
        p.rrect_stroke(b, 5.0 * s, 2.0 * s, if on { with_alpha(col, 230) } else { rgba(255, 255, 255, 40) });
        l.led_c(p, name, bx + 25.0, 228.0, 11, 1.5, if on { col } else { rgb(150, 150, 150) });
    }

    // cent meter: 41 LED bars; the needle lights one bar and the trail back to centre glows faintly
    let target = if sig { cents.clamp(-50.0, 50.0) } else { 0.0 };
    app.needle += (target - app.needle) * (1.0 - (-dt * 12.0).exp());
    for k in 0..41 {
        let c = -50.0 + k as f64 * 2.5;
        let x = k as f32 * (mw / 40.0);
        let tall = if k % 10 == 0 { 44.0 } else if k == 20 { 36.0 } else { 30.0 };
        let bar = l.r(x - 7.0, my + 44.0 - tall, 14.0, tall);
        let n = app.needle;
        let lit = sig && (c - n).abs() <= 1.3;
        let trail = sig && ((c > 0.0 && c <= n) || (c < 0.0 && c >= n));
        let sc = led_col(c);
        if lit {
            p.glow(bar.inflate(14.0 * s, 14.0 * s), with_alpha(sc, 90), with_alpha(sc, 0), 0.3);
            p.rrect(bar, 3.0 * s, sc);
        } else if k == 20 {
            p.rrect(bar, 3.0 * s, with_alpha(LED_GREEN, 70));
        } else if trail {
            p.rrect(bar, 3.0 * s, with_alpha(sc, 85));
        } else {
            p.rrect(bar, 3.0 * s, rgba(255, 255, 255, 16));
        }
    }
    for (c, lab) in [(-50.0, "-50"), (-25.0, "-25"), (0.0, "0"), (25.0, "+25"), (50.0, "+50")] {
        l.led_c(p, lab, (c + 50.0) / 100.0 * mw, my + 68.0, 11, 1.5, rgb(170, 170, 165));
    }
    let grey = rgb(90, 90, 90);
    l.led_c(p, "b", -46.0, my + 40.0, 19, 1.875, if sig && cents < -3.0 { LED_AMBER } else { grey });
    l.led_c(p, "#", mw + 46.0, my + 40.0, 19, 1.875, if sig && cents > 3.0 { LED_AMBER } else { grey });

    // strobe: two rows of LED dots; blocks drift left when flat, right when sharp, stand still in tune
    if sig {
        app.strobe_phase += cents * 2.2 * dt;
    }
    let shift = (app.strobe_phase * 2.0).floor() as i64;
    for row in 0..2i64 {
        for k in 0..=90i64 {
            let on = sig && (k - shift + row * 3).rem_euclid(8) < 4;
            led_dot(p, l.x(k as f32 * 10.0), l.y(strobe_y + 4.0 + row as f32 * 14.0), 7.0 * s, if on { with_alpha(col, 230) } else { LED_GHOST }, on);
        }
    }

    // gloss: the glass sheen added back over the LEDs (tint alpha 0 = additive), so the light sits under the glass
    p.image_rounded_tinted(app.tex("tuner_sheen.jpg"), screen, 12.0 * s, [1.0, 1.0, 1.0, 0.0]);

    let by = 460.0;
    button(app, p, l.r(cx - 150.0, by, 34.0, 32.0), "◀", Hit::RefDown, false, 8.5 * s);
    let ra = format!("A4 = {:.0} Hz", app.tuner.reference_a);
    p.text_in(Font::Bold, 10.0 * s, &ra, l.r(cx - 110.0, by, 160.0, 32.0), 0.5, 0.5, TEXT);
    button(app, p, l.r(cx + 56.0, by, 34.0, 32.0), "▶", Hit::RefUp, false, 8.5 * s);
    let mute = app.shared.tuner.mute_output.load(Ordering::Relaxed);
    switch_scaled(app, p, l.r(cx + 110.0, by + 2.0, 140.0, 28.0), "MUTE OUTPUT", Hit::TunerMute, mute, rgb(255, 80, 60), s);
    button(app, p, l.r(cx - 60.0, by + 52.0, 120.0, 34.0), "CLOSE TUNER", Hit::TunerClose, false, 8.5 * s);
}

// ===================================================================== overlays

fn preset_menu(app: &mut App, p: &mut Painter) {
    let Some(mut menu) = app.menu.take() else { return };
    let (w, h) = app.size();
    let cx = (270.0 + w - 300.0) / 2.0 - 40.0;
    let row = 26.0;
    let is_user = presets::user_names().contains(&app.preset_name);
    let extra = if is_user { row + 6.0 } else { 0.0 };
    let fit = |space: f32| ((space / row) as usize).max(4);
    let max_rows = fit(h - 64.0 - extra);
    menu.scroll = menu.scroll.min(menu.rows.len().saturating_sub(max_rows));
    let shown = (menu.rows.len() - menu.scroll).min(max_rows);
    let panel = |app: &mut App, p: &mut Painter, r: Rect| {
        p.rrect(Rect::new(r.x + 4.0, r.y + 6.0, r.w, r.h), 8.0, rgba(0, 0, 0, 120));
        p.rrect(r, 8.0, rgb(27, 27, 30));
        p.rrect_stroke(r, 8.0, 1.0, rgb(71, 71, 74));
        app.hits.push((r, Hit::Block));
    };
    let item = |app: &mut App, p: &mut Painter, ir: Rect, name: &str, ticked: bool, lit: bool, hit: Hit| {
        if lit || hot(app, hit) {
            p.rrect(ir, 4.0, rgb(58, 58, 61));
        }
        if ticked {
            p.text_in(Font::Bold, 9.5, "✓", Rect::new(ir.x + 6.0, ir.y, 20.0, row), 0.0, 0.5, ACCENT);
        }
        p.text_in(Font::Regular, 9.5, name, Rect::new(ir.x + 28.0, ir.y, ir.w - 30.0, row), 0.0, 0.5, TEXT);
        app.hits.push((ir, hit));
    };
    let current = app.preset_name.clone();
    let r = Rect::new(cx - 152.0, 52.0, 304.0, shown as f32 * row + 8.0 + extra);
    panel(app, p, r);
    let mut y = r.y + 4.0;
    let mut open_y = None;
    for (i, m) in menu.rows.iter().enumerate().skip(menu.scroll).take(shown) {
        let ir = Rect::new(r.x + 4.0, y, r.w - 8.0, row);
        match m {
            MenuRow::Header(t) => {
                if i > menu.scroll {
                    p.fill(Rect::new(r.x + 8.0, y + 2.0, r.w - 16.0, 1.0), rgb(63, 63, 66));
                }
                p.text_in(Font::Bold, 8.0, t, Rect::new(r.x + 12.0, y, r.w, row), 0.0, 0.5, ACCENT);
            }
            MenuRow::Preset(name) => item(app, p, ir, name, *name == current, false, Hit::MenuItem(i)),
            MenuRow::Folder(name, names) => {
                let open = menu.open == Some(i);
                if open {
                    open_y = Some(y);
                }
                item(app, p, ir, name, names.contains(&current), open, Hit::MenuItem(i));
                p.text_in(Font::Regular, 7.0, "▶", Rect::new(ir.x, y, ir.w - 10.0, row), 1.0, 0.5, DIM);
            }
        }
        y += row;
    }
    if is_user {
        p.fill(Rect::new(r.x + 8.0, y + 3.0, r.w - 16.0, 1.0), rgb(63, 63, 66));
        let dr = Rect::new(r.x + 4.0, y + 6.0, r.w - 8.0, row);
        if hot(app, Hit::MenuDelete) {
            p.rrect(dr, 4.0, rgb(70, 40, 36));
        }
        let label = format!("Delete \"{}\"", app.preset_name);
        p.text_in(Font::Regular, 9.5, &label, Rect::new(dr.x + 28.0, dr.y, dr.w - 30.0, row), 0.0, 0.5, rgb(240, 140, 120));
        app.hits.push((dr, Hit::MenuDelete));
    }
    // the open folder's presets, beside its row
    if let (Some(oy), Some(MenuRow::Folder(_, names))) = (open_y, menu.open.and_then(|i| menu.rows.get(i))) {
        let max = fit(h - 64.0);
        menu.open_scroll = menu.open_scroll.min(names.len().saturating_sub(max));
        let n = (names.len() - menu.open_scroll).min(max);
        let fh = n as f32 * row + 8.0;
        let f = Rect::new(r.right() + 2.0, (oy - 4.0).min(h - fh - 8.0).max(52.0), 244.0, fh);
        panel(app, p, f);
        for (k, name) in names.iter().enumerate().skip(menu.open_scroll).take(n) {
            let ir = Rect::new(f.x + 4.0, f.y + 4.0 + (k - menu.open_scroll) as f32 * row, f.w - 8.0, row);
            item(app, p, ir, name, *name == current, false, Hit::MenuSub(k));
        }
    }
    app.menu = Some(menu);
}

fn dialog(app: &mut App, p: &mut Painter, w: f32, h: f32) {
    let Some(d) = &app.dialog else { return };
    let text = d.text.clone();
    let cursor = d.cursor.min(text.len());
    p.fill(Rect::new(0.0, 0.0, w, h), rgba(0, 0, 0, 140));
    app.hits.push((Rect::new(0.0, 0.0, w, h), Hit::Block));
    let r = Rect::centered(w / 2.0, h / 2.0, 420.0, 170.0);
    p.rrect(r, 10.0, rgb(24, 21, 19));
    p.rrect_stroke(r, 10.0, 1.0, with_alpha(ACCENT, 140));
    p.text(Font::Bold, 12.0, "Save Preset", r.x + 22.0, r.y + 18.0, ACCENT);
    let field = Rect::new(r.x + 22.0, r.y + 56.0, r.w - 44.0, 34.0);
    p.rrect(field, 5.0, rgb(37, 37, 40));
    p.rrect_stroke(field, 5.0, 1.0, rgb(79, 79, 82));
    p.text_in(Font::Regular, 10.5, &text, Rect::new(field.x + 10.0, field.y, field.w - 20.0, field.h), 0.0, 0.5, TEXT);
    let blink_on = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() % 1000 < 500).unwrap_or(true);
    if blink_on {
        let lm = text::line_metrics(Font::Regular, 10.5);
        let cx = field.x + 10.0 + text::measure(Font::Regular, 10.5, &text[..cursor]);
        let ch = lm.height();
        p.fill(Rect::new(cx.round(), field.y + (field.h - ch) / 2.0, 1.0, ch), TEXT);
    }
    button(app, p, Rect::new(r.right() - 22.0 - 110.0, r.bottom() - 52.0, 110.0, 32.0), "SAVE", Hit::DialogOk, true, 9.0);
    button(app, p, Rect::new(r.right() - 22.0 - 230.0, r.bottom() - 52.0, 110.0, 32.0), "CANCEL", Hit::DialogCancel, false, 9.0);
}

// ===================================================================== audio settings (standalone)

/// A "◀ value ▶" selector row.
fn selector(app: &mut App, p: &mut Painter, label: &str, value: &str, y: f32, r: Rect, f: Field) {
    p.text_in(Font::Bold, 8.0, label, Rect::new(r.x + 24.0, y, 150.0, 32.0), 0.0, 0.5, DIM);
    let x0 = r.x + 170.0;
    let w = r.right() - 24.0 - x0;
    button(app, p, Rect::new(x0, y, 32.0, 32.0), "◀", Hit::Cycle(f, -1), false, 8.5);
    let vr = Rect::new(x0 + 38.0, y, w - 76.0, 32.0);
    p.rrect(vr, 5.0, rgb(27, 27, 30));
    p.rrect_stroke(vr, 5.0, 1.0, rgb(73, 73, 76));
    p.text_fit(Font::Semibold, 9.5, value, vr.inflate(-10.0, 0.0), 0.5, TEXT);
    button(app, p, Rect::new(x0 + w - 32.0, y, 32.0, 32.0), "▶", Hit::Cycle(f, 1), false, 8.5);
}

fn audio_settings(app: &mut App, p: &mut Painter, w: f32, h: f32) {
    use crate::standalone::Driver;
    let Some(a) = &app.audio else { return };
    let Some(pend) = a.pending.clone() else { return };
    let (devices, asio_inputs, running, status) = (a.devices.clone(), a.asio_inputs.clone(), a.host.running(), a.error.clone().unwrap_or_else(|| a.host.status()));

    p.fill(Rect::new(0.0, 0.0, w, h), rgba(0, 0, 0, 150));
    app.hits.push((Rect::new(0.0, 0.0, w, h), Hit::Block));
    let r = Rect::centered(w / 2.0, h / 2.0, 600.0, 474.0);
    p.rrect(Rect::new(r.x + 6.0, r.y + 10.0, r.w, r.h), 12.0, rgba(0, 0, 0, 120));
    p.grad(r, 12.0, rgb(33, 33, 36), rgb(18, 18, 21));
    p.rrect_stroke(r, 12.0, 1.0, with_alpha(ACCENT, 140));
    p.text(Font::Bold, 14.0, "AUDIO SETTINGS", r.x + 24.0, r.y + 18.0, ACCENT);

    let mut y = r.y + 64.0;
    p.text_in(Font::Bold, 8.0, "DRIVER", Rect::new(r.x + 24.0, y, 150.0, 32.0), 0.0, 0.5, DIM);
    let drivers = Driver::AVAILABLE;
    let cur = drivers.iter().position(|d| *d == pend.driver);
    let n = drivers.len() as f32;
    let bw = (r.right() - 24.0 - (r.x + 170.0) - 8.0 * (n - 1.0)) / n;
    for (i, d) in drivers.iter().enumerate() {
        button(app, p, Rect::new(r.x + 170.0 + i as f32 * (bw + 8.0), y, bw, 32.0), d.label(), Hit::SetDriver(i as u8), cur == Some(i), 8.5);
    }
    y += 52.0;

    let hint;
    match pend.driver {
        Driver::Asio => {
            let drv = if devices.asio.is_empty() { "no ASIO drivers installed".to_string() } else { pend.asio_driver.clone() };
            selector(app, p, "ASIO DRIVER", &drv, y, r, Field::AsioDriver);
            y += 44.0;
            let ch = asio_inputs.get(pend.input_channel).cloned().unwrap_or_else(|| format!("Input {}", pend.input_channel + 1));
            selector(app, p, "INPUT CHANNEL", &ch, y, r, Field::AsioInput);
            y += 52.0;
            let can_panel = running && a_driver_is(app, Driver::Asio, &pend.asio_driver);
            let pr = Rect::new(r.x + 170.0, y, 200.0, 32.0);
            button(app, p, pr, "ASIO CONTROL PANEL…", if can_panel { Hit::AsioPanel } else { Hit::Block }, false, 8.5);
            if !can_panel {
                p.rrect(pr, 5.0, rgba(20, 18, 16, 170)); // disabled until this driver is running
            }
            hint = if can_panel {
                "Buffer size and sample rate are set in the driver's control panel; the rig restarts itself when they change."
            } else {
                "Apply to start this driver; its control panel (buffer size, sample rate) opens once it is running."
            };
        }
        Driver::Wasapi | Driver::CoreAudio | Driver::Alsa => {
            let inp = if pend.input_device.is_empty() { "Default input".to_string() } else { pend.input_device.clone() };
            selector(app, p, "INPUT DEVICE", &inp, y, r, Field::DeviceIn);
            y += 44.0;
            selector(app, p, "INPUT CHANNEL", &format!("Input {}", pend.input_channel + 1), y, r, Field::DeviceChannel);
            y += 44.0;
            let out = if pend.output_device.is_empty() { "Default output".to_string() } else { pend.output_device.clone() };
            selector(app, p, "OUTPUT DEVICE", &out, y, r, Field::DeviceOut);
            hint = match pend.driver {
                Driver::CoreAudio => "Set your interface's sample rate in Audio MIDI Setup: input and output must run at the same rate. Use the same interface for both for the lowest latency.",
                Driver::Alsa => "Pick your interface's own (hw) device for both for the lowest latency. JACK, or PipeWire's JACK support, shares the interface with other apps.",
                _ => "Windows shared mode: input and output must run at the same sample rate. ASIO gives much lower latency if your interface has a driver.",
            };
        }
        Driver::Jack => {
            selector(app, p, "INPUT CHANNEL", &format!("Input {}", pend.input_channel + 1), y, r, Field::DeviceChannel);
            hint = "Joins the JACK graph (PipeWire's JACK support works too) and connects to the system ports. Buffer size and sample rate come from the JACK server.";
        }
        Driver::DiFile => {
            p.text_in(Font::Bold, 8.0, "DI RECORDING", Rect::new(r.x + 24.0, y, 150.0, 32.0), 0.0, 0.5, DIM);
            button(app, p, Rect::new(r.x + 170.0, y, 110.0, 32.0), "CHOOSE…", Hit::ChooseDi, false, 8.5);
            let name = if pend.di_file.is_empty() {
                "no file chosen".to_string()
            } else {
                std::path::Path::new(&pend.di_file).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
            };
            p.text_fit(Font::Regular, 9.0, &name, Rect::new(r.x + 290.0, y, r.right() - 24.0 - (r.x + 290.0), 32.0), 0.0, TEXT);
            y += 44.0;
            let out = if pend.output_device.is_empty() { "Default output".to_string() } else { pend.output_device.clone() };
            selector(app, p, "OUTPUT DEVICE", &out, y, r, Field::DeviceOut);
            hint = "Plays a dry DI recording (.wav) through the rig in a loop: dial in tones without a guitar.";
        }
    }

    update_row(app, p, r, r.bottom() - 170.0);

    // hint, wrapped over two lines at a word boundary
    let hr = Rect::new(r.x + 24.0, r.bottom() - 122.0, r.w - 48.0, 34.0);
    let (a1, a2) = wrap2(hint, hr.w);
    p.text(Font::Regular, 8.5, &a1, hr.x, hr.y, DIM);
    p.text(Font::Regular, 8.5, &a2, hr.x, hr.y + 16.0, DIM);
    let col = if running { rgb(120, 220, 140) } else { rgb(230, 120, 90) };
    p.text_fit(Font::Semibold, 8.5, &status, Rect::new(r.x + 24.0, r.bottom() - 82.0, r.w - 48.0, 20.0), 0.0, col);
    button(app, p, Rect::new(r.right() - 24.0 - 150.0, r.bottom() - 52.0, 150.0, 34.0), "APPLY & START", Hit::ApplyAudio, true, 9.0);
    button(app, p, Rect::new(r.right() - 24.0 - 270.0, r.bottom() - 52.0, 110.0, 34.0), "CANCEL", Hit::CloseSettings, false, 9.0);
}

/// "UPDATES  [AUTO-UPDATE ON] [CHECK NOW]" on the settings page.
fn update_row(app: &mut App, p: &mut Painter, r: Rect, y: f32) {
    use crate::standalone::update::{Status, VERSION};
    let Some(a) = &app.audio else { return };
    let (on, status, progress) = (a.auto_update, a.updater.status(), a.updater.progress());
    let note = match &status {
        Status::Checking => "checking…".to_string(),
        Status::Available(rel) | Status::Downloading(rel) | Status::Ready(rel, ..) => format!("v{} available", rel.version),
        _ => a.update_note.clone(),
    };
    p.line(r.x + 24.0, y - 14.0, r.right() - 24.0, y - 14.0, 1.0, rgba(255, 255, 255, 18));
    p.text_in(Font::Bold, 8.0, "UPDATES", Rect::new(r.x + 24.0, y, 150.0, 18.0), 0.0, 0.5, DIM);
    let sub = if note.is_empty() { format!("this is v{VERSION}") } else { format!("v{VERSION} · {note}") };
    let col = if note == "check failed" { rgb(230, 120, 90) } else if note == "up to date" { rgb(120, 220, 140) } else { DIM };
    p.text_fit(Font::Regular, 8.0, &sub, Rect::new(r.x + 24.0, y + 16.0, 140.0, 16.0), 0.0, col);
    let x0 = r.x + 170.0;
    let bw = (r.right() - 24.0 - x0 - 8.0) / 2.0;
    button(app, p, Rect::new(x0, y, bw, 32.0), if on { "AUTO-UPDATE: ON" } else { "AUTO-UPDATE: OFF" }, Hit::ToggleAutoUpdate, on, 8.5);
    let (label, hit) = match &status {
        Status::Checking => ("CHECKING…".to_string(), Hit::Block),
        Status::Downloading(rel) => match progress {
            Some(f) => (format!("DOWNLOADING {:.0}%", f * 100.0), Hit::Block),
            None => (format!("DOWNLOADING v{}…", rel.version), Hit::Block),
        },
        Status::Ready(..) => ("INSTALLING…".to_string(), Hit::Block),
        Status::Available(rel) => (format!("INSTALL v{}", rel.version), Hit::InstallUpdate),
        _ => ("CHECK NOW".to_string(), Hit::CheckUpdate),
    };
    let br = Rect::new(x0 + bw + 8.0, y, bw, 32.0);
    button(app, p, br, &label, hit, matches!(status, Status::Available(_)), 8.5);
    if hit == Hit::Block {
        p.rrect(br, 5.0, rgba(20, 18, 16, 120)); // busy
    }
    if let (Status::Downloading(_), Some(f)) = (&status, progress) {
        let track = Rect::new(br.x + 6.0, br.bottom() - 6.0, br.w - 12.0, 3.0);
        p.rrect(track, 1.5, rgba(255, 255, 255, 28));
        if f > 0.0 {
            p.rrect(Rect::new(track.x, track.y, (track.w * f).max(3.0), track.h), 1.5, ACCENT);
        }
    }
}

/// "Jwala vX is available  [INSTALL] [SKIP] [LATER]" under the header (standalone only).
fn update_banner(app: &mut App, p: &mut Painter, w: f32) {
    use crate::standalone::update::Status;
    let Some(a) = &app.audio else { return };
    if a.pending.is_some() {
        return; // the settings page has its own update row
    }
    let progress = a.updater.progress();
    let (text, buttons, bar) = match a.updater.status() {
        Status::Available(rel) if rel.version != a.skipped_version && !a.update_dismissed => (format!("Jwala v{} is available", rel.version), true, None),
        Status::Downloading(rel) if !a.update_dismissed => match progress {
            Some(f) => (format!("Downloading Jwala v{}…  {:.0}%", rel.version, f * 100.0), false, Some(f)),
            None => (format!("Downloading Jwala v{}…", rel.version), false, Some(0.0)),
        },
        Status::Ready(rel, ..) => (format!("Installing Jwala v{}…", rel.version), false, None),
        _ => return,
    };
    let bw = if buttons { 3.0 * 76.0 + 2.0 * 6.0 + 12.0 } else { 0.0 };
    // sized for "100%" so the banner doesn't twitch as the number grows
    let widest = if bar.is_some() { format!("{text}100%") } else { text.clone() };
    let tw = text::measure(Font::Semibold, 9.5, &widest).max(260.0) + 36.0;
    let r = Rect::new(((w - tw - bw) / 2.0).round(), HEADER + 10.0, tw + bw, 40.0);
    p.rrect(Rect::new(r.x + 3.0, r.y + 5.0, r.w, r.h), 8.0, rgba(0, 0, 0, 110));
    p.rrect(r, 8.0, rgba(24, 24, 27, 245));
    p.rrect_stroke(r, 8.0, 1.0, with_alpha(ACCENT, 170));
    app.hits.push((r, Hit::Block));
    if let Some(f) = bar {
        p.text_in(Font::Semibold, 9.5, &text, Rect::new(r.x + 18.0, r.y, tw - 18.0, r.h - 8.0), 0.0, 0.5, TEXT);
        let track = Rect::new(r.x + 18.0, r.bottom() - 12.0, r.w - 36.0, 4.0);
        p.rrect(track, 2.0, rgba(255, 255, 255, 28));
        if f > 0.0 {
            p.rrect(Rect::new(track.x, track.y, (track.w * f).max(4.0), track.h), 2.0, ACCENT);
        }
    } else {
        p.text_in(Font::Semibold, 9.5, &text, Rect::new(r.x + 18.0, r.y, tw - 18.0, r.h), 0.0, 0.5, TEXT);
    }
    if buttons {
        let mut x = r.x + tw;
        for (label, hit, primary) in [("INSTALL", Hit::InstallUpdate, true), ("SKIP", Hit::SkipUpdate, false), ("LATER", Hit::LaterUpdate, false)] {
            button(app, p, Rect::new(x, r.y + 6.0, 76.0, 28.0), label, hit, primary, 8.0);
            x += 82.0;
        }
    }
}

fn a_driver_is(app: &App, d: crate::standalone::Driver, asio: &str) -> bool {
    app.audio.as_ref().is_some_and(|a| a.settings.driver == d && a.settings.asio_driver == asio)
}

fn wrap2(s: &str, width: f32) -> (String, String) {
    let mut first = String::new();
    let mut words = s.split(' ').peekable();
    while let Some(w) = words.peek() {
        let trial = if first.is_empty() { w.to_string() } else { format!("{first} {w}") };
        if text::measure(Font::Regular, 8.5, &trial) > width {
            break;
        }
        first = trial;
        words.next();
    }
    (first, words.collect::<Vec<_>>().join(" "))
}
