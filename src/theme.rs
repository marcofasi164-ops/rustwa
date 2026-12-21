use std::sync::Arc;

use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

pub const BOLD_FAMILY: &str = "bold";

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub rail: Color32,
    pub panel: Color32,
    pub header: Color32,
    pub border: Color32,
    pub selected: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub heading: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub bubble_out: Color32,
    pub bubble_in: Color32,
    pub bubble_out_text: Color32,
    pub bubble_in_text: Color32,
    pub meta_out: Color32,
    pub meta_in: Color32,
    pub chat_bg: Color32,
    pub doodle: Color32,
    pub input_bg: Color32,
    pub chip_bg: Color32,
    pub badge: Color32,
    pub badge_text: Color32,
    pub danger: Color32,
    pub blue_tick: Color32,
    pub online: Color32,
    pub shadow: Color32,
    pub brand_deep: Color32,
}

pub const fn c(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

fn accent_palette(accent: u8, dark: bool) -> (Color32, Color32, Color32, Color32, Color32) {
    // (accent, accent_hover, accent_soft, badge, bubble_out)
    match (accent, dark) {
        (1, true) => (
            c(0x2F80ED),
            c(0x1C6DD0),
            c(0x0E2A47),
            c(0x2F80ED),
            c(0x1A4D8F),
        ),
        (1, false) => (
            c(0x2F80ED),
            c(0x1C6DD0),
            c(0xEAF2FE),
            c(0x2F80ED),
            c(0xDCEBFC),
        ),
        (2, true) => (
            c(0xEB5757),
            c(0xD63F3F),
            c(0x3A1515),
            c(0xEB5757),
            c(0x7A2525),
        ),
        (2, false) => (
            c(0xEB5757),
            c(0xD63F3F),
            c(0xFDECEA),
            c(0xEB5757),
            c(0xFAD4D4),
        ),
        (3, true) => (
            c(0x9B51E0),
            c(0x8637D0),
            c(0x2A1540),
            c(0x9B51E0),
            c(0x5A2A8A),
        ),
        (3, false) => (
            c(0x9B51E0),
            c(0x8637D0),
            c(0xF3EAFD),
            c(0x9B51E0),
            c(0xE8D6F9),
        ),
        (4, true) => (
            c(0xF2994A),
            c(0xE07B2A),
            c(0x3A2210),
            c(0xF2994A),
            c(0x8A4A1A),
        ),
        (4, false) => (
            c(0xF2994A),
            c(0xE07B2A),
            c(0xFDF1E6),
            c(0xF2994A),
            c(0xFCE3C8),
        ),
        (5, true) => (
            c(0xEC6FA8),
            c(0xD64E8E),
            c(0x3A152A),
            c(0xEC6FA8),
            c(0x8A2A5A),
        ),
        (5, false) => (
            c(0xEC6FA8),
            c(0xD64E8E),
            c(0xFDEAF2),
            c(0xEC6FA8),
            c(0xF9D4E3),
        ),
        (_, true) => (
            c(0x00A884),
            c(0x06CF9C),
            c(0x0C3B35),
            c(0x00A884),
            c(0x005C4B),
        ),
        (_, false) => (
            c(0x00A884),
            c(0x008F72),
            c(0xE6F7F2),
            c(0x25D366),
            c(0xD9FDD3),
        ),
    }
}

pub fn palette(dark: bool, accent: u8) -> Palette {
    let (accent_c, accent_hover_c, accent_soft_c, badge_c, bubble_out_c) =
        accent_palette(accent, dark);
    if dark {
        Palette {
            dark: true,
            bg: c(0x0B141A),
            rail: c(0x0E171D),
            panel: c(0x111B21),
            header: c(0x1F2C34),
            border: c(0x25343D),
            selected: c(0x2A3942),
            hover: c(0x1B2830),
            text: c(0xE9EDEF),
            heading: c(0xF4F6F7),
            muted: c(0x8C9CA6),
            faint: c(0x64757F),
            accent: accent_c,
            accent_hover: accent_hover_c,
            accent_soft: accent_soft_c,
            on_accent: c(0x04110E),
            bubble_out: bubble_out_c,
            bubble_in: c(0x202C33),
            bubble_out_text: c(0xE9EDEF),
            bubble_in_text: c(0xE9EDEF),
            meta_out: c(0x9AD6C6),
            meta_in: c(0x8696A0),
            chat_bg: c(0x0B141A),
            doodle: c(0x14222B),
            input_bg: c(0x2A3942),
            chip_bg: c(0x202C33),
            badge: badge_c,
            badge_text: c(0x0B141A),
            danger: c(0xF15C6D),
            blue_tick: c(0x53BDEB),
            online: c(0x25D366),
            shadow: Color32::from_black_alpha(90),
            brand_deep: c(0x0A2422),
        }
    } else {
        Palette {
            dark: false,
            bg: c(0xF0F2F5),
            rail: c(0xF7F8FA),
            panel: c(0xFFFFFF),
            header: c(0xFFFFFF),
            border: c(0xE6EAED),
            selected: c(0xEEF1F3),
            hover: c(0xF5F6F7),
            text: c(0x1F2B33),
            heading: c(0x111B21),
            muted: c(0x667781),
            faint: c(0x99A5AD),
            accent: accent_c,
            accent_hover: accent_hover_c,
            accent_soft: accent_soft_c,
            on_accent: c(0xFFFFFF),
            bubble_out: bubble_out_c,
            bubble_in: c(0xFFFFFF),
            bubble_out_text: c(0x111B21),
            bubble_in_text: c(0x111B21),
            meta_out: c(0x5F8F80),
            meta_in: c(0x8696A0),
            chat_bg: c(0xEFE9DF),
            doodle: c(0xE3DACE),
            input_bg: c(0xF0F2F5),
            chip_bg: c(0xF0F2F5),
            badge: badge_c,
            badge_text: c(0xFFFFFF),
            danger: c(0xD64545),
            blue_tick: c(0x53BDEB),
            online: c(0x25D366),
            shadow: Color32::from_black_alpha(28),
            brand_deep: c(0x063F38),
        }
    }
}

pub fn avatar_colors(index: u8) -> (Color32, Color32) {
    const COLORS: [(u32, u32); 8] = [
        (0x1FA2A6, 0x0D7377),
        (0x6C63FF, 0x4636C9),
        (0xE46A6A, 0xC13F52),
        (0xF2994A, 0xD96B1F),
        (0x4C9AFF, 0x2563EB),
        (0x9B6BDF, 0x6D3FBF),
        (0x2BB673, 0x158A52),
        (0xEC6FA8, 0xC2457D),
    ];
    let (a, b) = COLORS[(index as usize) % COLORS.len()];
    (c(a), c(b))
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(BOLD_FAMILY)))
}

/// Load a clean system UI font when one is available, then install app styles.
/// Falls back to the bundled egui fonts on systems where the files are missing.
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let regular_candidates: &[&str] = &[
        "C:/Windows/Fonts/segoeui.ttf",
        "C:/Windows/Fonts/seguisym.ttf",
        "C:/Windows/Fonts/cambria.ttc",
        "C:/Windows/Fonts/arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ];
    let bold_candidates: &[&str] = &[
        "C:/Windows/Fonts/seguisb.ttf",
        "C:/Windows/Fonts/segoeuib.ttf",
        "C:/Windows/Fonts/seguisym.ttf",
        "C:/Windows/Fonts/cambriab.ttf",
        "C:/Windows/Fonts/arialbd.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf",
        "/usr/share/fonts/google-noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    ];

    // Install every available fallback font so names and messages in other
    // scripts or math symbols do not turn into empty boxes.
    let mut regular_list = default_prop.clone();
    let mut regular_names: Vec<String> = Vec::new();
    for (index, path) in regular_candidates.iter().enumerate() {
        if let Some(bytes) = load_font(path) {
            let name = format!("ui-regular-{index}");
            fonts
                .font_data
                .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            regular_names.push(name);
        }
    }
    for name in regular_names.iter().rev() {
        regular_list.insert(0, name.clone());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, regular_list);

    let mut bold_list = default_prop.clone();
    let mut bold_names: Vec<String> = Vec::new();
    for (index, path) in bold_candidates.iter().enumerate() {
        if let Some(bytes) = load_font(path) {
            let name = format!("ui-bold-{index}");
            fonts
                .font_data
                .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            bold_names.push(name);
        }
    }
    if bold_names.is_empty() {
        bold_list = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or(default_prop);
    } else {
        for name in bold_names.iter().rev() {
            bold_list.insert(0, name.clone());
        }
    }
    fonts
        .families
        .insert(FontFamily::Name(Arc::from(BOLD_FAMILY)), bold_list);

    // Bundle a complete monochrome emoji font so modern emoji do not become tofu boxes.
    fonts.font_data.insert(
        "noto-emoji-app".to_string(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/NotoEmoji.ttf"
        ))),
    );
    for family in [
        FontFamily::Proportional,
        FontFamily::Name(Arc::from(BOLD_FAMILY)),
    ] {
        if let Some(list) = fonts.families.get_mut(&family) {
            if !list.iter().any(|name| name == "noto-emoji-app") {
                let pos = list
                    .iter()
                    .position(|name| name == "NotoEmoji-Regular")
                    .unwrap_or(list.len());
                list.insert(pos, "noto-emoji-app".to_string());
            }
        }
    }

    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.text_styles.insert(TextStyle::Body, regular(15.5));
        style.text_styles.insert(TextStyle::Button, bold(14.5));
        style.text_styles.insert(TextStyle::Small, regular(12.5));
        style.text_styles.insert(TextStyle::Heading, bold(22.0));
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
    });
}

fn load_font(path: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 1024 {
        Some(bytes)
    } else {
        None
    }
}

pub fn alpha(color: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
