//! Palette, fonts and egui style: a warm, calm look (cream background,
//! sidebar, serif headings, terracotta accent, rounded cards and pills).

use egui::{
    Color32, CornerRadius, FontDefinitions, FontFamily, Margin, RichText, Shadow, Stroke, Visuals,
};

use crate::prefs::Theme;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub valley: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub green_bg: Color32,
    pub green_fg: Color32,
    pub yellow_bg: Color32,
    pub yellow_fg: Color32,
    pub red_bg: Color32,
    pub red_fg: Color32,
    pub grey_bg: Color32,
    pub grey_fg: Color32,
    /// Competency stages on the timeline: the first stage (Initial), the
    /// one-off stages after it (Semi-annual), and the repeating stage (Annual).
    pub stage_first: Color32,
    pub stage_interval: Color32,
    pub stage_recurring: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn palette(t: Theme) -> Palette {
    let mut p = match t.dark() {
        false => Palette {
            valley: false,
            bg: hex(0xFAF9F5),
            sidebar: hex(0xF0EEE6),
            card: hex(0xFFFFFF),
            border: hex(0xE4E1D7),
            text: hex(0x1F1E1D),
            muted: hex(0x696861),
            accent: hex(0xC96442),
            green_bg: hex(0xE3EFE0),
            green_fg: hex(0x2F6B3A),
            yellow_bg: hex(0xF6EBC8),
            yellow_fg: hex(0x7A5A0B),
            red_bg: hex(0xF6DEDA),
            red_fg: hex(0x9B2C1F),
            grey_bg: hex(0xEDEBE4),
            grey_fg: hex(0x696861),
            stage_first: hex(0x2E7D6B),
            stage_interval: hex(0x5457C2),
            stage_recurring: hex(0xB0731A),
        },
        true => Palette {
            valley: false,
            bg: hex(0x262624),
            sidebar: hex(0x1F1E1D),
            card: hex(0x30302E),
            border: hex(0x474640),
            text: hex(0xFAF9F5),
            muted: hex(0xB2AFA6),
            accent: hex(0xD97757),
            green_bg: hex(0x2C3B2D),
            green_fg: hex(0x9CCB9F),
            yellow_bg: hex(0x3F3622),
            yellow_fg: hex(0xE3C077),
            red_bg: hex(0x45292A),
            red_fg: hex(0xF0A69B),
            grey_bg: hex(0x3A3935),
            grey_fg: hex(0xB2AFA6),
            stage_first: hex(0x62BFA9),
            stage_interval: hex(0x9A9CF0),
            stage_recurring: hex(0xE2A84F),
        },
    };
    let colors = match t {
        Theme::Light | Theme::Dark => return p,
        Theme::StardewValley => [
            0xF6CB82, 0xEDB563, 0xFFE3A7, 0x9B5027, 0x482114, 0x774020, 0x9F351E,
        ],
        Theme::StardewValleyDark => [
            0x192342, 0x263451, 0x352938, 0xC88348, 0xFFE5AF, 0xE6BD91, 0xFFAC56,
        ],
        Theme::Catppuccin => [
            0xEFF1F5, 0xE6E9EF, 0xFFFFFF, 0xCCD0DA, 0x4C4F69, 0x5C5F77, 0x8839EF,
        ],
        Theme::CatppuccinDark => [
            0x1E1E2E, 0x181825, 0x313244, 0x45475A, 0xCDD6F4, 0xBAC2DE, 0xCBA6F7,
        ],
        Theme::Glass => [
            0xF2F2F7, 0xE6EBF3, 0xFFFFFF, 0xD1D5DB, 0x141417, 0x60636B, 0x0066D6,
        ],
        Theme::GlassDark => [
            0x090A0C, 0x121316, 0x1C1C1E, 0x38383A, 0xF5F5F7, 0xAEAEB2, 0x55AAFF,
        ],
        Theme::Gruvbox => [
            0xFBF1C7, 0xEBDBB2, 0xF9F5D7, 0xBDAE93, 0x3C3836, 0x665C54, 0xAF3A03,
        ],
        Theme::GruvboxDark => [
            0x282828, 0x1D2021, 0x3C3836, 0x665C54, 0xEBDBB2, 0xBDAE93, 0xFE8019,
        ],
    };
    [p.bg, p.sidebar, p.card, p.border, p.text, p.muted, p.accent] = colors.map(hex);
    match t {
        Theme::Glass | Theme::GlassDark => {
            p.card = p.card.gamma_multiply(if t.dark() { 0.78 } else { 0.71 });
            p.sidebar = p.sidebar.gamma_multiply(0.63);
            p.border = Color32::from_white_alpha(if t.dark() { 55 } else { 180 });
        }
        Theme::StardewValley | Theme::StardewValleyDark => {
            p.valley = true;
            if t.dark() {
                p.green_bg = hex(0x294439);
                p.green_fg = hex(0xC4F383);
                p.yellow_bg = hex(0x604028);
                p.yellow_fg = hex(0xFFE391);
                p.red_bg = hex(0x59283A);
                p.red_fg = hex(0xFFB9A8);
            } else {
                p.green_bg = hex(0xD6DF85);
                p.green_fg = hex(0x314C16);
                p.yellow_bg = hex(0xFFD258);
                p.yellow_fg = hex(0x673416);
                p.red_bg = hex(0xFFB38C);
                p.red_fg = hex(0x7E231D);
            }
        }
        Theme::CatppuccinDark => {
            p.green_fg = hex(0xA6E3A1);
            p.red_fg = hex(0xF38BA8);
            p.yellow_fg = hex(0xF9E2AF);
            p.stage_first = hex(0x94E2D5);
            p.stage_interval = hex(0xB4BEFE);
            p.stage_recurring = hex(0xFAB387);
        }
        Theme::GruvboxDark => {
            p.green_fg = hex(0xB8BB26);
            p.red_fg = hex(0xFB4934);
            p.yellow_fg = hex(0xFABD2F);
            p.stage_first = hex(0x8EC07C);
            p.stage_interval = hex(0x83A598);
            p.stage_recurring = hex(0xFABD2F);
        }
        _ => {}
    }
    p.grey_bg = p.sidebar;
    p.grey_fg = p.muted;
    p
}

/// The serif family used for page titles and headings.
pub fn serif() -> FontFamily {
    FontFamily::Name("serif".into())
}

/// The medium-weight family used for emphasis (Inter Medium).
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Text cut for names and short labels at smaller sizes.
pub fn text_serif() -> FontFamily {
    FontFamily::Name("serif-text".into())
}

pub fn history_font() -> FontFamily {
    FontFamily::Name("history-text".into())
}

pub fn subheading(text: &str) -> RichText {
    RichText::new(text).family(serif()).size(19.)
}

/// The optional personal-use archive stays beside the executable. Never
/// bundle it in a build. Trial faces lack accents and most punctuation.
fn add_tiempos(fonts: &mut FontDefinitions, path: &std::path::Path) -> Option<()> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut zip = zip::ZipArchive::new(file).ok()?;
    for (prefix, family) in [
        ("TestTiemposHeadline-Medium-", serif()),
        ("TestTiemposText-Medium-", text_serif()),
    ] {
        let name = zip
            .file_names()
            .flatten()
            .find(|n| n.starts_with(prefix) && n.ends_with(".otf"))?
            .into_owned();
        let mut bytes = Vec::new();
        zip.by_name(&name)
            .ok()?
            .take(2 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .ok()?;
        let face = ttf_parser::Face::parse(&bytes, 0).ok()?;
        face.glyph_bounding_box(face.glyph_index('A')?)?;
        fonts.font_data.insert(
            name.clone(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts.families.get_mut(&family)?.insert(0, name);
    }
    Some(())
}

#[cfg(test)]
pub fn install_fonts(ctx: &egui::Context) {
    install_theme_fonts(ctx, Theme::Light);
}

pub fn install_theme_fonts(ctx: &egui::Context, theme: Theme) {
    let mut fonts = FontDefinitions::default();
    add_text_fonts(&mut fonts);
    if let Ok(exe) = std::env::current_exe() {
        let archive = exe.with_file_name("tiempos-font-family.zip");
        #[cfg(debug_assertions)]
        let archive = if archive.exists() {
            archive
        } else {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tiempos-font-family.zip")
        };
        let _ = add_tiempos(&mut fonts, &archive);
    }
    // Keep event prose in Tiempos Text even in themes with sans-serif headings.
    let history = fonts.families[&text_serif()].clone();
    fonts.families.insert(history_font(), history);
    match theme {
        Theme::StardewValley | Theme::StardewValleyDark => {
            let pixel = "Jersey10";
            fonts.font_data.insert(
                pixel.into(),
                std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                    "../../assets/fonts/Jersey10-Regular.ttf"
                ))),
            );
            fonts
                .families
                .get_mut(&serif())
                .unwrap()
                .insert(0, pixel.into());
            let sans = fonts.families[&medium()].clone();
            fonts.families.insert(text_serif(), sans);
        }
        Theme::Glass | Theme::GlassDark | Theme::Catppuccin | Theme::CatppuccinDark => {
            let sans = fonts.families[&medium()].clone();
            fonts.families.insert(serif(), sans.clone());
            fonts.families.insert(text_serif(), sans);
        }
        Theme::Gruvbox | Theme::GruvboxDark => {
            for family in [serif(), text_serif()] {
                fonts
                    .families
                    .get_mut(&family)
                    .unwrap()
                    .retain(|n| !n.starts_with("TestTiempos"));
            }
        }
        _ => {}
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

/// Embeds the text fonts. egui's defaults stay after ours as fallback for
/// glyphs the embedded fonts lack. Monospace is left alone.
fn add_text_fonts(fonts: &mut FontDefinitions) {
    let faces: [(&str, &[u8]); 4] = [
        (
            "Inter-Regular",
            include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
        ),
        (
            "Inter-Medium",
            include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
        ),
        (
            "SourceSerif4-Regular",
            include_bytes!("../../assets/fonts/SourceSerif4-Regular.ttf"),
        ),
        (
            "SourceSerif4-Semibold",
            include_bytes!("../../assets/fonts/SourceSerif4-Semibold.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(bytes)),
        );
    }
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let with_fallback = |first: &str| {
        let mut list = vec![first.to_owned()];
        list.extend(fallback.iter().cloned());
        list
    };
    fonts
        .families
        .insert(FontFamily::Proportional, with_fallback("Inter-Regular"));
    fonts
        .families
        .insert(medium(), with_fallback("Inter-Medium"));
    fonts
        .families
        .insert(serif(), with_fallback("SourceSerif4-Semibold"));
    fonts.families.insert(
        FontFamily::Name("report-serif".into()),
        with_fallback("SourceSerif4-Semibold"),
    );
    fonts
        .families
        .insert(text_serif(), with_fallback("SourceSerif4-Regular"));
}
/// Applies the palette and shapes for `t` and makes it the active theme.
pub fn apply(ctx: &egui::Context, t: Theme) {
    let pal = palette(t);
    let (egui_theme, mut v) = match t.dark() {
        false => (egui::Theme::Light, Visuals::light()),
        true => (egui::Theme::Dark, Visuals::dark()),
    };
    let radius = CornerRadius::same(match t {
        Theme::Glass | Theme::GlassDark => 15,
        Theme::StardewValley | Theme::StardewValleyDark => 2,
        Theme::Gruvbox | Theme::GruvboxDark => 4,
        _ => 10,
    });
    let border = Stroke::new(if pal.valley { 2. } else { 1. }, pal.border);
    let shadow_alpha = if t.dark() { 82 } else { 19 };

    v.panel_fill = pal.bg;
    v.window_fill = if glass(t) {
        if t.dark() {
            hex(0x192339)
        } else {
            hex(0xF6FAFF)
        }
    } else {
        pal.card
    };
    v.window_stroke = border;
    v.window_corner_radius = radius;
    v.menu_corner_radius = if matches!(t, Theme::Light | Theme::Dark) {
        CornerRadius::same(13)
    } else {
        radius
    };
    v.window_shadow = Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 5],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.extreme_bg_color = pal.card;
    v.faint_bg_color = pal.sidebar;
    v.code_bg_color = pal.sidebar;
    v.hyperlink_color = pal.accent;
    v.error_fg_color = pal.red_fg;
    v.warn_fg_color = pal.yellow_fg;
    v.selection.bg_fill = pal.accent.gamma_multiply(0.25);
    v.selection.stroke = Stroke::new(1.0, pal.accent);

    let claude = matches!(t, Theme::Light | Theme::Dark);
    let hover_fill = if claude {
        if t.dark() {
            hex(0x393936)
        } else {
            hex(0xF5F4F0)
        }
    } else {
        pal.card.lerp_to_gamma(pal.border, 0.48)
    };
    let pressed = pal.card.lerp_to_gamma(pal.border, 0.75);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = pal.card;
    w.noninteractive.weak_bg_fill = pal.card;
    w.noninteractive.bg_stroke = border;
    w.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    w.inactive.bg_fill = pal.card;
    w.inactive.weak_bg_fill = pal.card;
    w.inactive.bg_stroke = border;
    w.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    w.hovered.bg_fill = hover_fill;
    w.hovered.weak_bg_fill = hover_fill;
    w.hovered.bg_stroke = Stroke::new(1.0, pal.border.lerp_to_gamma(pal.muted, 0.28));
    w.hovered.fg_stroke = Stroke::new(1.0, pal.text);
    w.active.bg_fill = pressed;
    w.active.weak_bg_fill = pressed;
    w.active.bg_stroke = Stroke::new(1.0, pal.accent);
    w.active.fg_stroke = Stroke::new(1.0, pal.text);
    w.open.bg_fill = pal.card;
    w.open.weak_bg_fill = pal.card;
    w.open.bg_stroke = border;
    w.open.fg_stroke = Stroke::new(1.0, pal.text);
    for wv in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        if pal.valley {
            wv.bg_stroke.width = 2.;
            wv.bg_stroke.color = pal.border;
        }
        wv.corner_radius = radius;
        wv.expansion = 0.0;
    }

    if pal.valley {
        w.hovered.weak_bg_fill = pal.sidebar;
        w.hovered.bg_stroke.color = pal.accent;
        w.active.weak_bg_fill = pal.border.gamma_multiply(0.42);
    }
    ctx.style_mut_of(egui_theme, |s| {
        s.visuals = v;
        for key in [egui::TextStyle::Button, egui::TextStyle::Body] {
            let font = if !claude {
                egui::Style::default().text_styles[&key].clone()
            } else if key == egui::TextStyle::Button {
                egui::FontId::new(13., medium())
            } else {
                egui::FontId::proportional(13.5)
            };
            s.text_styles.insert(key, font);
        }
        s.text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::new(23., serif()));
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.window_margin = Margin::same(12);
        s.spacing.menu_margin = Margin::same(8);
        s.spacing.interact_size.y = 30.0;
    });
    ctx.set_theme(egui_theme);
}

/// A page title: serif, 26 pt.
pub fn heading(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).family(serif()).size(26.0))
}

#[cfg(test)]
#[test]
fn local_serifs_keep_source_serif_as_fallback() {
    let mut fonts = FontDefinitions::default();
    add_text_fonts(&mut fonts);
    assert_eq!(fonts.families[&serif()][0], "SourceSerif4-Semibold");
    assert_eq!(fonts.families[&text_serif()][0], "SourceSerif4-Regular");
    let archive = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tiempos-font-family.zip");
    if archive.is_file() {
        add_tiempos(&mut fonts, &archive).expect("read Tiempos faces");
        for (family, prefix) in [
            (serif(), "TestTiemposHeadline"),
            (text_serif(), "TestTiemposText"),
        ] {
            let faces = &fonts.families[&family];
            assert!(faces[0].starts_with(prefix));
            assert!(faces[1].starts_with("SourceSerif4"));
        }
    }
}

pub fn glass(t: Theme) -> bool {
    matches!(t, Theme::Glass | Theme::GlassDark)
}

/// Blur the underlying coloured layers once per mode. Using a small
/// texture keeps this identical on the software and GPU renderers.
pub fn glass_backdrop(ui: &egui::Ui, dark: bool) {
    const W: usize = 160;
    const H: usize = 100;
    let key = egui::Id::new(("glass_backdrop", dark));
    let cached = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key));
    let texture = cached.unwrap_or_else(|| {
        let colors = if dark {
            [0x121C36, 0x155986, 0x472E74, 0x174957, 0x242C5D]
        } else {
            [0xD9E7FE, 0x8AD6F2, 0xCBACFF, 0x9FE9DF, 0xACC4FF]
        };
        let mut pixels = vec![hex(colors[0]); W * H];
        for (cx, cy, r, c) in [
            (7, 20, 31, 1),
            (134, 12, 40, 2),
            (102, 90, 35, 3),
            (54, 65, 27, 4),
        ] {
            for (i, p) in pixels.iter_mut().enumerate() {
                if ((i % W) as i32 - cx).pow(2) + ((i / W) as i32 - cy).pow(2) < r * r {
                    *p = hex(colors[c]);
                }
            }
        }
        let mut out = pixels.clone();
        for stride in [1, W, 1, W, 1, W] {
            for (i, p) in out.iter_mut().enumerate() {
                let mut rgb = [0u32; 3];
                let pos = if stride == 1 { i % W } else { i / W };
                let limit = if stride == 1 { W } else { H };
                for k in -11isize..=11 {
                    let j = pos.saturating_add_signed(k).min(limit - 1);
                    let src = pixels[i - pos * stride + j * stride];
                    for ch in 0..3 {
                        rgb[ch] += u32::from(src[ch]);
                    }
                }
                *p = Color32::from_rgb(
                    (rgb[0] / 23) as u8,
                    (rgb[1] / 23) as u8,
                    (rgb[2] / 23) as u8,
                );
            }
            std::mem::swap(&mut out, &mut pixels);
        }
        let tex = ui.ctx().load_texture(
            "glass",
            egui::ColorImage::new([W, H], pixels),
            egui::TextureOptions::LINEAR,
        );
        ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    ui.painter().image(
        texture.id(),
        ui.max_rect(),
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        Color32::WHITE,
    );
}

pub fn panel_frame(pal: &Palette, radius: u8) -> egui::Frame {
    let frame = egui::Frame::new().fill(pal.card);
    if pal.valley {
        frame
            .corner_radius(3)
            .stroke(Stroke::new(3., pal.border))
            .shadow(Shadow {
                offset: [0, 3],
                blur: 0,
                spread: 0,
                color: hex(0x582820),
            })
    } else {
        frame
            .corner_radius(radius)
            .stroke(Stroke::new(1., pal.border))
    }
}
