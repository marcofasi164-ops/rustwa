use super::*;
use crate::model::{format_list_time, initials};
use crate::theme::{self, Palette, alpha, avatar_colors, bold, c, regular};

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Label, Layout, Margin, Modal,
    Order, Painter, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Spinner, Stroke, TextEdit, Ui,
    UiBuilder, Vec2, vec2,
};

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Search,
    Plus,
    Close,
    Back,
    Send,
    Chats,
    Unread,
    Archived,
    Settings,
    Theme,
    Pin,
    Emoji,
    Check,
    DoubleCheck,
    Clock,
    Lock,
    Exclamation,
    Play,
    Stop,
    Download,
    Attach,
    Sticker,
    Document,
    Phone,
    VideoCall,
    PhoneMissed,
}

pub(crate) fn draw_icon(
    painter: &Painter,
    icon: Icon,
    center: Pos2,
    size: f32,
    color: Color32,
    width: f32,
) {
    let r = size * 0.5;
    let stroke = Stroke::new(width, color);
    let pt = |x: f32, y: f32| Pos2::new(center.x + x * r, center.y + y * r);
    match icon {
        Icon::Search => {
            painter.circle_stroke(pt(-0.12, -0.12), r * 0.60, stroke);
            painter.line_segment([pt(0.34, 0.34), pt(0.86, 0.86)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([pt(-0.62, 0.0), pt(0.62, 0.0)], stroke);
            painter.line_segment([pt(0.0, -0.62), pt(0.0, 0.62)], stroke);
        }
        Icon::Close => {
            painter.line_segment([pt(-0.58, -0.58), pt(0.58, 0.58)], stroke);
            painter.line_segment([pt(0.58, -0.58), pt(-0.58, 0.58)], stroke);
        }
        Icon::Back => {
            painter.add(Shape::line(
                vec![pt(0.30, -0.62), pt(-0.34, 0.0), pt(0.30, 0.62)],
                stroke,
            ));
        }
        Icon::Send => {
            painter.add(Shape::convex_polygon(
                vec![
                    pt(0.88, 0.0),
                    pt(-0.72, -0.68),
                    pt(-0.34, 0.0),
                    pt(-0.72, 0.68),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Chats => {
            let bubble = Rect::from_min_max(pt(-0.82, -0.68), pt(0.82, 0.34));
            painter.rect_stroke(
                bubble,
                CornerRadius::same(5),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.add(Shape::line(
                vec![pt(-0.42, 0.34), pt(-0.58, 0.72), pt(-0.06, 0.34)],
                stroke,
            ));
            for dx in [-0.36, 0.0, 0.36] {
                painter.circle_filled(pt(dx, -0.17), width * 0.85, color);
            }
        }
        Icon::Unread => {
            painter.circle_stroke(center, r * 0.62, stroke);
            painter.circle_filled(center, r * 0.24, color);
        }
        Icon::Archived => {
            let box_rect = Rect::from_min_max(pt(-0.52, -0.22), pt(0.52, 0.58));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.72, -0.36), pt(0.72, -0.36)], stroke);
            painter.line_segment([pt(-0.28, -0.05), pt(0.28, -0.05)], stroke);
            painter.line_segment([pt(-0.72, -0.36), pt(-0.52, -0.22)], stroke);
            painter.line_segment([pt(0.72, -0.36), pt(0.52, -0.22)], stroke);
        }
        Icon::Settings => {
            for (y, knob_x) in [(-0.46, -0.22), (0.0, 0.26), (0.46, -0.06)] {
                painter.line_segment([pt(-0.68, y), pt(0.68, y)], stroke);
                painter.circle_filled(pt(knob_x, y), r * 0.22, color);
            }
        }
        Icon::Theme => {
            painter.circle_stroke(center, r * 0.62, stroke);
            let mut pts = Vec::new();
            for i in 0..=14 {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 14.0;
                pts.push(Pos2::new(
                    center.x + a.cos() * r * 0.40,
                    center.y + a.sin() * r * 0.40,
                ));
            }
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pin => {
            painter.circle_stroke(pt(0.0, -0.28), r * 0.42, stroke);
            painter.circle_filled(pt(0.0, -0.28), r * 0.16, color);
            painter.add(Shape::line(
                vec![pt(-0.26, 0.02), pt(0.0, 0.72), pt(0.26, 0.02)],
                stroke,
            ));
        }
        Icon::Emoji => {
            painter.circle_stroke(center, r * 0.74, stroke);
            painter.circle_filled(pt(-0.28, -0.16), width * 0.95, color);
            painter.circle_filled(pt(0.28, -0.16), width * 0.95, color);
            let mut arc = Vec::new();
            for i in 0..=10 {
                let a = 0.18 * std::f32::consts::PI + 0.64 * std::f32::consts::PI * i as f32 / 10.0;
                arc.push(pt(a.cos() * 0.40, a.sin() * 0.40 + 0.02));
            }
            painter.add(Shape::line(arc, stroke));
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![pt(-0.58, 0.02), pt(-0.18, 0.42), pt(0.64, -0.42)],
                stroke,
            ));
        }
        Icon::DoubleCheck => {
            painter.add(Shape::line(
                vec![pt(-0.86, 0.02), pt(-0.48, 0.40), pt(0.26, -0.36)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(-0.26, 0.02), pt(0.12, 0.40), pt(0.86, -0.36)],
                stroke,
            ));
        }
        Icon::Clock => {
            painter.circle_stroke(center, r * 0.68, stroke);
            painter.add(Shape::line(
                vec![pt(0.0, -0.38), pt(0.0, 0.02), pt(0.30, 0.22)],
                stroke,
            ));
        }
        Icon::Lock => {
            let body = Rect::from_min_max(pt(-0.46, -0.06), pt(0.46, 0.62));
            painter.rect_filled(body, CornerRadius::same(3), color);
            let mut arc = Vec::new();
            for i in 0..=12 {
                let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 12.0;
                arc.push(pt(a.cos() * 0.30, -0.10 + a.sin() * 0.32));
            }
            painter.add(Shape::line(arc, stroke));
        }
        Icon::Phone => {
            // Handset: rounded body drawn as a thick diagonal bar with two ends.
            painter.add(Shape::line(
                vec![
                    pt(-0.56, -0.60),
                    pt(-0.34, -0.34),
                    pt(-0.10, -0.10),
                    pt(0.24, 0.24),
                    pt(0.58, 0.52),
                ],
                Stroke::new(width * 2.1, color),
            ));
            painter.circle_filled(pt(-0.50, -0.58), r * 0.30, color);
            painter.circle_filled(pt(0.52, 0.50), r * 0.30, color);
        }
        Icon::VideoCall => {
            let body = Rect::from_min_max(pt(-0.82, -0.44), pt(0.26, 0.44));
            painter.rect_filled(body, CornerRadius::same(4), color);
            painter.add(Shape::convex_polygon(
                vec![pt(0.32, 0.0), pt(0.84, -0.42), pt(0.84, 0.42)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::PhoneMissed => {
            painter.add(Shape::line(
                vec![
                    pt(-0.56, -0.60),
                    pt(-0.34, -0.34),
                    pt(-0.10, -0.10),
                    pt(0.24, 0.24),
                    pt(0.58, 0.52),
                ],
                Stroke::new(width * 2.1, color),
            ));
            painter.circle_filled(pt(-0.50, -0.58), r * 0.30, color);
            painter.circle_filled(pt(0.52, 0.50), r * 0.30, color);
            painter.add(Shape::line(
                vec![pt(0.20, -0.72), pt(0.62, -0.72), pt(0.62, -0.30)],
                stroke,
            ));
        }
        Icon::Exclamation => {
            painter.circle_stroke(center, r * 0.74, stroke);
            painter.line_segment([pt(0.0, -0.38), pt(0.0, 0.10)], stroke);
            painter.circle_filled(pt(0.0, 0.38), width * 0.8, color);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![pt(-0.36, -0.62), pt(0.64, 0.0), pt(-0.36, 0.62)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Download => {
            painter.line_segment([pt(0.0, -0.62), pt(0.0, 0.22)], stroke);
            painter.add(Shape::line(
                vec![pt(-0.40, -0.12), pt(0.0, 0.26), pt(0.40, -0.12)],
                stroke,
            ));
            painter.line_segment([pt(-0.58, 0.62), pt(0.58, 0.62)], stroke);
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(r * 0.95)),
                CornerRadius::same(2),
                color,
            );
        }
        Icon::Attach => {
            painter.add(Shape::line(
                vec![
                    pt(-0.12, 0.56),
                    pt(0.48, -0.10),
                    pt(0.12, -0.54),
                    pt(-0.48, 0.10),
                    pt(-0.18, 0.48),
                    pt(0.22, 0.12),
                ],
                stroke,
            ));
        }
        Icon::Sticker => {
            let square = Rect::from_min_max(pt(-0.62, -0.62), pt(0.62, 0.62));
            painter.rect_stroke(
                square,
                CornerRadius::same(4),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.add(Shape::line(
                vec![
                    pt(0.18, 0.62),
                    pt(0.62, 0.18),
                    pt(0.18, 0.18),
                    pt(0.18, 0.62),
                ],
                stroke,
            ));
        }
        Icon::Document => {
            let page = Rect::from_min_max(pt(-0.48, -0.68), pt(0.42, 0.68));
            painter.rect_stroke(
                page,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.add(Shape::line(
                vec![
                    pt(0.16, -0.68),
                    pt(0.42, -0.42),
                    pt(0.16, -0.42),
                    pt(0.16, -0.68),
                ],
                stroke,
            ));
            painter.line_segment([pt(-0.28, -0.16), pt(0.18, -0.16)], stroke);
            painter.line_segment([pt(-0.28, 0.08), pt(0.18, 0.08)], stroke);
            painter.line_segment([pt(-0.28, 0.32), pt(0.04, 0.32)], stroke);
        }
    }
}

pub(crate) fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    diameter: f32,
    active: bool,
    p: &Palette,
    tip: &str,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::click());
    let response = if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tip)
    };
    let painter = ui.painter();
    if active || response.hovered() {
        let bg = if active {
            p.accent_soft
        } else if p.dark {
            p.chip_bg
        } else {
            p.chip_bg
        };
        painter.rect_filled(
            rect,
            CornerRadius::same((diameter * 0.5).min(254.0) as u8),
            bg,
        );
    }
    let color = if active {
        p.accent
    } else if response.hovered() {
        p.heading
    } else {
        p.muted
    };
    draw_icon(painter, icon, rect.center(), diameter * 0.50, color, 1.7);
    response.clicked()
}

pub(crate) fn pill_button(
    ui: &mut Ui,
    label: &str,
    primary: bool,
    danger: bool,
    p: &Palette,
    width: f32,
) -> bool {
    let bg = if danger {
        p.danger
    } else if primary {
        p.accent
    } else {
        p.chip_bg
    };
    let fg = if danger {
        Color32::WHITE
    } else if primary {
        p.on_accent
    } else {
        p.heading
    };
    let button = egui::Button::new(RichText::new(label).font(bold(14.5)).color(fg))
        .fill(bg)
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(vec2(width, 40.0));
    ui.add(button).clicked()
}

pub(crate) fn draw_avatar(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    name: &str,
    color_index: u8,
    ring: Option<Color32>,
) {
    let (base, dark) = avatar_colors(color_index);
    if let Some(ring_color) = ring {
        painter.circle_filled(center, radius + 2.5, ring_color);
    }
    painter.circle_filled(center, radius, base);
    painter.circle_filled(
        center + vec2(radius * 0.18, radius * 0.24),
        radius * 0.82,
        dark,
    );
    painter.circle_filled(center, radius * 0.88, base);
    painter.circle_stroke(center, radius, Stroke::new(1.0, alpha(Color32::WHITE, 35)));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        initials(name),
        bold(radius * 0.72),
        Color32::WHITE,
    );
}

/// Decode a JPEG/PNG profile picture into a 128 px round avatar texture.
pub(crate) fn decode_avatar(bytes: &[u8]) -> Option<egui::ColorImage> {
    const SIZE: u32 = 128;
    let image = image::load_from_memory(bytes).ok()?;
    let mut rgba = image
        .resize_to_fill(SIZE, SIZE, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let coverage = (radius - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let pixel = rgba.get_pixel_mut(x, y);
            pixel[3] = ((pixel[3] as f32) * coverage) as u8;
        }
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [SIZE as usize, SIZE as usize],
        rgba.as_raw(),
    ))
}

/// Decode a photo or sticker and scale it down for on-screen display.
pub(crate) fn decode_media_image(bytes: &[u8], kind: MediaKind) -> Option<egui::ColorImage> {
    let image = image::load_from_memory(bytes).ok()?;
    let max = if kind == MediaKind::Sticker {
        192u32
    } else {
        420u32
    };
    let (w, h) = (image.width(), image.height());
    let resized = if w > max || h > max {
        let scale = (max as f32 / w as f32).min(max as f32 / h as f32);
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        image.resize_exact(nw, nh, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgba = resized.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

/// Decode all frames of an animated WebP sticker into egui images.
pub(crate) fn decode_animated_sticker(bytes: &[u8]) -> Option<(Vec<egui::ColorImage>, Vec<u32>)> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    if !decoder.is_animated() {
        return None;
    }
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let max = 192u32;
    let scale = (max as f32 / w as f32).min(max as f32 / h as f32).min(1.0);
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    let out_size = decoder.output_buffer_size()?;
    let mut buf = vec![0u8; out_size];
    let has_alpha = decoder.has_alpha();
    let mut frames = Vec::new();
    let mut durations = Vec::new();
    while frames.len() < 60 {
        let duration = match decoder.read_frame(&mut buf) {
            Ok(duration) => duration,
            Err(_) => break,
        };
        let rgba: Vec<u8> = if has_alpha {
            buf.clone()
        } else {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for pixel in buf.chunks_exact(3) {
                out.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
            out
        };
        let image = image::RgbaImage::from_raw(w, h, rgba)?;
        let resized = if nw != w || nh != h {
            image::imageops::resize(&image, nw, nh, image::imageops::FilterType::Triangle)
        } else {
            image
        };
        frames.push(egui::ColorImage::from_rgba_unmultiplied(
            [nw as usize, nh as usize],
            resized.as_raw(),
        ));
        durations.push(duration.max(20));
    }
    if frames.is_empty() {
        None
    } else {
        Some((frames, durations))
    }
}

/// Open an http/https link in the system browser.
pub(crate) fn open_url(url: &str) {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(url)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

/// Open a downloaded media file with the operating system default player.
pub(crate) fn open_media_file(path: &std::path::Path) {
    if !path.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

/// Draw a cached profile picture in place of the initials avatar.
pub(crate) fn draw_avatar_image(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    texture: &egui::TextureHandle,
    ring: Option<Color32>,
) {
    if let Some(ring_color) = ring {
        painter.circle_filled(center, radius + 2.5, ring_color);
    }
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.circle_stroke(center, radius, Stroke::new(1.0, alpha(Color32::WHITE, 35)));
}

pub(crate) fn draw_brand_logo(painter: &Painter, center: Pos2, size: f32, accent: Color32) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    painter.rect_filled(
        rect,
        CornerRadius::same((size * 0.28).min(254.0) as u8),
        accent,
    );
    let bubble_center = center + vec2(0.0, -size * 0.04);
    let bubble = Rect::from_center_size(bubble_center, vec2(size * 0.50, size * 0.38));
    painter.rect_filled(bubble, CornerRadius::same(6), Color32::WHITE);
    let tail = vec![
        bubble.left_bottom() + vec2(size * 0.10, -1.0),
        bubble.left_bottom() + vec2(size * 0.02, size * 0.11),
        bubble.left_bottom() + vec2(size * 0.24, -1.0),
    ];
    painter.add(Shape::convex_polygon(tail, Color32::WHITE, Stroke::NONE));
    painter.add(Shape::line(
        vec![
            bubble_center + vec2(-size * 0.115, 0.0),
            bubble_center + vec2(-size * 0.025, size * 0.085),
            bubble_center + vec2(size * 0.13, -size * 0.085),
        ],
        Stroke::new((size * 0.055).max(1.5), accent),
    ));
}

pub(crate) fn draw_check_mark(
    painter: &Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    double: bool,
    stroke_width: f32,
) {
    let s = size;
    let stroke = Stroke::new(stroke_width, color);
    if double {
        painter.add(Shape::line(
            vec![
                center + vec2(-s * 0.72, 0.0),
                center + vec2(-s * 0.40, s * 0.34),
                center + vec2(s * 0.22, -s * 0.32),
            ],
            stroke,
        ));
        painter.add(Shape::line(
            vec![
                center + vec2(-s * 0.22, 0.0),
                center + vec2(s * 0.10, s * 0.34),
                center + vec2(s * 0.72, -s * 0.32),
            ],
            stroke,
        ));
    } else {
        painter.add(Shape::line(
            vec![
                center + vec2(-s * 0.42, 0.0),
                center + vec2(-s * 0.12, s * 0.32),
                center + vec2(s * 0.46, -s * 0.34),
            ],
            stroke,
        ));
    }
}

pub(crate) fn draw_qr_code(painter: &Painter, code: &str, area: Rect) -> bool {
    painter.rect_filled(area, CornerRadius::same(20), Color32::WHITE);
    let Ok(qr) = qrcode::QrCode::new(code.as_bytes()) else {
        return false;
    };
    let width = qr.width();
    let colors = qr.to_colors();
    let pad = 26.0;
    let avail = (area.width() - pad * 2.0).max(40.0);
    let module = (avail / width as f32).floor().max(1.0);
    let total = module * width as f32;
    let origin = area.center() - vec2(total * 0.5, total * 0.5);
    let dark = c(0x0B141A);
    for y in 0..width {
        let mut x = 0;
        while x < width {
            if colors[y * width + x] == qrcode::Color::Dark {
                let start = x;
                while x < width && colors[y * width + x] == qrcode::Color::Dark {
                    x += 1;
                }
                let rect = Rect::from_min_size(
                    Pos2::new(
                        origin.x + start as f32 * module,
                        origin.y + y as f32 * module,
                    ),
                    vec2((x - start) as f32 * module, module),
                );
                painter.rect_filled(rect, 0.0, dark);
            } else {
                x += 1;
            }
        }
    }
    true
}

pub(crate) fn centered_pill(
    ui: &mut Ui,
    text: &str,
    icon: Option<Icon>,
    bg: Color32,
    fg: Color32,
    font: egui::FontId,
    height: f32,
    shadow: Option<Color32>,
) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let icon_w = if icon.is_some() { 19.0 } else { 0.0 };
    let width = (galley.size().x + icon_w + 24.0).min((ui.available_width() - 16.0).max(40.0));
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let pill = Rect::from_center_size(row.center(), vec2(width, height));
    let painter = ui.painter();
    if let Some(shadow) = shadow {
        painter.rect_filled(
            pill.translate(vec2(0.0, 1.0)),
            CornerRadius::same(8),
            shadow,
        );
    }
    painter.rect_filled(pill, CornerRadius::same(8), bg);
    let mut x = pill.left() + 12.0;
    if let Some(icon) = icon {
        draw_icon(
            painter,
            icon,
            Pos2::new(x + 6.5, pill.center().y),
            13.0,
            fg,
            1.5,
        );
        x += icon_w;
    }
    painter.galley(
        Pos2::new(x, pill.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
}

pub(crate) fn paint_soft_pattern(painter: &Painter, rect: Rect, color: Color32) {
    // A light geometric pattern keeps the chat area from looking flat.
    let step = 68.0;
    let mut y = rect.top() + 26.0;
    let mut row = 0;
    while y < rect.bottom() {
        let mut x = rect.left() + 30.0 + if row % 2 == 0 { 0.0 } else { step * 0.5 };
        while x < rect.right() {
            let center = Pos2::new(x, y);
            match (row + (x / step) as i32) % 4 {
                0 => {
                    painter.circle_stroke(center, 8.0, Stroke::new(1.3, color));
                }
                1 => {
                    painter.line_segment(
                        [center + vec2(-7.0, 0.0), center + vec2(7.0, 0.0)],
                        Stroke::new(1.3, color),
                    );
                    painter.line_segment(
                        [center + vec2(0.0, -7.0), center + vec2(0.0, 7.0)],
                        Stroke::new(1.3, color),
                    );
                }
                2 => {
                    painter.rect_stroke(
                        Rect::from_center_size(center, vec2(13.0, 13.0)),
                        CornerRadius::same(3),
                        Stroke::new(1.3, color),
                        egui::StrokeKind::Middle,
                    );
                }
                _ => {
                    painter.add(Shape::line(
                        vec![
                            center + vec2(-6.0, 4.0),
                            center + vec2(0.0, -4.0),
                            center + vec2(6.0, 4.0),
                        ],
                        Stroke::new(1.3, color),
                    ));
                }
            }
            x += step;
        }
        y += 58.0;
        row += 1;
    }
}

impl RustwaApp {
    pub(crate) fn pal(&self) -> Palette {
        theme::palette(self.dark, self.accent)
    }

    // ----- onboarding ----------------------------------------------------------

    pub(crate) fn render_onboarding(&mut self, root: &mut Ui) {
        let p = self.pal();
        let lang = self.lang;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.bg))
            .show(root, |ui| {
                let rect = ui.max_rect();
                let brand_width = (rect.width() * 0.43).clamp(340.0, 560.0).min(rect.width() - 420.0);
                let left = Rect::from_min_size(rect.min, vec2(brand_width, rect.height()));
                let right = Rect::from_min_max(Pos2::new(left.right(), rect.top()), rect.max);

                let painter = ui.painter().with_clip_rect(left);
                painter.rect_filled(left, 0.0, p.brand_deep);
                painter.circle_filled(Pos2::new(left.right() - 40.0, left.top() + 90.0), 230.0, alpha(p.accent, 30));
                painter.circle_filled(Pos2::new(left.left() + 60.0, left.bottom() - 120.0), 190.0, alpha(c(0x1FA2A6), 35));
                painter.circle_filled(Pos2::new(left.right() - 120.0, left.bottom() - 60.0), 90.0, alpha(Color32::WHITE, 12));

                let content = left.shrink2(vec2(44.0, 42.0));
                ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
                    ui.set_width(content.width());
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.horizontal(|ui| {
                            let (logo_rect, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
                            draw_brand_logo(ui.painter(), logo_rect.center(), 44.0, p.accent);
                            ui.add_space(4.0);
                            ui.label(RichText::new("RustWA").font(bold(30.0)).color(Color32::WHITE));
                        });
                        ui.add_space(38.0);
                        ui.label(
                            RichText::new(i18n::t(lang, "welcome_title"))
                                .font(bold(34.0))
                                .color(Color32::WHITE),
                        );
                        ui.add_space(14.0);
                        ui.add(
                            Label::new(
                                RichText::new(i18n::t(lang, "welcome_body"))
                                    .font(regular(15.5))
                                    .color(alpha(Color32::WHITE, 210)),
                            )
                            .wrap(),
                        );
                        ui.add_space(34.0);
                        onboarding_feature(
                            ui,
                            Icon::Lock,
                            i18n::t(lang, "feat_e2e_title"),
                            i18n::t(lang, "feat_e2e_detail"),
                            p,
                            false,
                        );
                        onboarding_feature(
                            ui,
                            Icon::Send,
                            i18n::t(lang, "feat_speed_title"),
                            i18n::t(lang, "feat_speed_detail"),
                            p,
                            false,
                        );
                        onboarding_feature(
                            ui,
                            Icon::Chats,
                            i18n::t(lang, "feat_local_title"),
                            i18n::t(lang, "feat_local_detail"),
                            p,
                            false,
                        );
                    });
                });
                painter.text(
                    Pos2::new(left.left() + 44.0, left.bottom() - 28.0),
                    Align2::LEFT_CENTER,
                    i18n::t(lang, "welcome_footer"),
                    regular(11.5),
                    alpha(Color32::WHITE, 150),
                );

                let card_width = (right.width() - 96.0).clamp(360.0, 470.0);
                let card_rect = Rect::from_center_size(right.center(), vec2(card_width, 590.0));
                ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
                    let painter = ui.painter();
                    painter.rect_filled(card_rect, CornerRadius::same(24), p.panel);
                    painter.rect_stroke(
                        card_rect,
                        CornerRadius::same(24),
                        Stroke::new(1.0, p.border),
                        egui::StrokeKind::Inside,
                    );
                });
                let inner = Rect::from_center_size(card_rect.center(), vec2(card_width - 64.0, 500.0));
                ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                    ui.set_width(inner.width());
                    ui.with_layout(Layout::top_down(Align::Center), |ui| {
                        let (badge_rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                        ui.painter().circle_filled(badge_rect.center(), 32.0, p.accent_soft);
                        draw_brand_logo(ui.painter(), badge_rect.center(), 40.0, p.accent);
                        ui.add_space(18.0);
                        ui.label(
                            RichText::new(i18n::t(lang, "welcome_link_title"))
                                .font(bold(23.0))
                                .color(p.heading),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(i18n::t(lang, "welcome_link_sub"))
                                .font(regular(14.0))
                                .color(p.muted),
                        );
                        ui.add_space(22.0);
                        let steps = [
                            ("Open WhatsApp on your phone", "Make sure your phone has an internet connection."),
                            ("Go to Linked devices", "You can find it in the WhatsApp settings menu."),
                            ("Tap Link a device", "Then point your camera at the QR code in RustWA."),
                        ];
                        for (index, (title, detail)) in steps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let (num_rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                                ui.painter().circle_filled(num_rect.center(), 13.0, p.accent_soft);
                                ui.painter().text(
                                    num_rect.center(),
                                    Align2::CENTER_CENTER,
                                    format!("{}", index + 1),
                                    bold(13.0),
                                    p.accent,
                                );
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(*title).font(bold(14.5)).color(p.heading));
                                    ui.label(RichText::new(*detail).font(regular(12.5)).color(p.muted));
                                });
                            });
                            ui.add_space(8.0);
                        }
                        ui.add_space(10.0);
                        if pill_button(
                            ui,
                            i18n::t(lang, "link_device"),
                            true,
                            false,
                            &p,
                            inner.width(),
                        ) {
                            self.link_device();
                        }
                        ui.add_space(4.0);
                        let demo_label = i18n::t(lang, "explore_demo");
                        if pill_button(ui, demo_label, false, false, &p, inner.width()) {
                            self.open_demo();
                        }
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(i18n::t(lang, "demo_note_onboarding"))
                                .font(regular(12.0))
                                .color(p.faint),
                        );
                    });
                });
            });
    }

    // ----- dialogs -------------------------------------------------------------

    pub(crate) fn render_dialogs(&mut self, ctx: &Context) {
        if self.locked_prompt_open {
            self.render_locked_prompt(ctx);
        }
        if self.settings_open {
            self.render_settings(ctx);
        }
        if self.profile_open.is_some() {
            self.render_profile(ctx);
        }
        if self.paste_preview.is_some() {
            self.render_paste_preview(ctx);
        }
        if self.new_chat_open {
            self.render_new_chat(ctx);
        }
        if self.group_dialog_open {
            self.render_new_group(ctx);
        }
        if self.sticker_picker_open {
            self.render_stickers(ctx);
        }
        if self.confirm_unlink {
            self.render_unlink_confirm(ctx);
        }
        if self.incoming_call.is_some() {
            self.render_incoming_call(ctx);
        }
        if self.active_call.is_some() {
            self.render_active_call(ctx);
        }
    }

    fn render_incoming_call(&mut self, ctx: &Context) {
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(20));
        let mut accept = false;
        let mut reject = false;
        if let Some(call) = self.incoming_call.clone() {
            let (call_id, from, from_name, is_video) = call;
            let name = self.resolve_call_name(&from, &from_name);
            let lang = self.lang;
            Modal::new(Id::unique("rustwa_incoming_call"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.set_width(320.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 15.0, p.accent_soft);
                        draw_icon(
                            ui.painter(),
                            if is_video { Icon::VideoCall } else { Icon::Phone },
                            r.center(),
                            17.0,
                            p.accent,
                            1.7,
                        );
                        ui.label(
                            RichText::new(i18n::t(lang, "incoming_call"))
                                .font(bold(18.0))
                                .color(p.heading),
                        );
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new(name).font(bold(15.0)).color(p.text));
                    ui.label(
                        RichText::new(if is_video {
                            i18n::t(lang, "video_call")
                        } else {
                            i18n::t(lang, "voice_call")
                        })
                        .font(regular(13.0))
                        .color(p.muted),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if pill_button(ui, i18n::t(lang, "accept"), true, false, &p, 120.0) {
                            accept = true;
                        }
                        if pill_button(ui, i18n::t(lang, "reject"), false, false, &p, 120.0) {
                            reject = true;
                        }
                    });
                });
            if accept {
                if let Some(backend) = &self.backend {
                    backend.send(crate::model::BackendCommand::AcceptCall {
                        call_id: call_id.clone(),
                    });
                }
                self.active_call = Some(call_id.clone());
                self.incoming_call = None;
            }
            if reject {
                if let Some(backend) = &self.backend {
                    backend.send(crate::model::BackendCommand::RejectCall {
                        call_id: call_id.clone(),
                    });
                }
                self.incoming_call = None;
            }
        }
    }

    fn render_active_call(&mut self, ctx: &Context) {
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(12)
            .inner_margin(Margin::same(12));
        let mut hangup = false;
        if let Some(call_id) = self.active_call.clone() {
            // update remote video texture
            if let Some(shared) = &self.remote_video {
                if let Some((w, h, rgba)) = shared.lock().unwrap().clone() {
                    let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    self.remote_video_texture =
                        Some(ctx.load_texture("remote_video", image, egui::TextureOptions::LINEAR));
                }
            }
            Modal::new(Id::unique("rustwa_active_call"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.set_width(320.0);
                    let lang = self.lang;
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 14.0, p.accent_soft);
                        draw_icon(
                            ui.painter(),
                            if self.remote_video_texture.is_some() {
                                Icon::VideoCall
                            } else {
                                Icon::Phone
                            },
                            r.center(),
                            16.0,
                            p.accent,
                            1.7,
                        );
                        ui.label(
                            RichText::new(i18n::t(lang, "call_in_progress"))
                                .font(bold(15.0))
                                .color(p.heading),
                        );
                    });
                    ui.add_space(8.0);
                    if let Some(tex) = &self.remote_video_texture {
                        let size = tex.size_vec2();
                        let scale = 240.0 / size.x.max(1.0);
                        ui.image((tex.id(), size * scale));
                        ui.add_space(8.0);
                    } else {
                        ui.label(
                            RichText::new(i18n::t(lang, "no_remote_video"))
                                .font(regular(12.0))
                                .color(p.muted),
                        );
                        ui.add_space(8.0);
                    }
                    if pill_button(ui, i18n::t(lang, "hang_up"), true, false, &p, 120.0) {
                        hangup = true;
                    }
                });
            if hangup {
                if let Some(backend) = &self.backend {
                    backend.send(crate::model::BackendCommand::HangupCall {
                        call_id: call_id.clone(),
                    });
                }
                self.active_call = None;
            }
        }
    }

    pub(crate) fn render_lock_screen(&mut self, root: &mut Ui) {
        let p = self.pal();
        let lang = self.lang;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.bg))
            .show(root, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(170.0);
                    let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 36.0, p.accent_soft);
                    draw_icon(ui.painter(), Icon::Lock, r.center(), 34.0, p.accent, 2.2);
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(i18n::t(lang, "locked_title"))
                            .font(bold(24.0))
                            .color(p.heading),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(i18n::t(lang, "locked_hint"))
                            .font(regular(14.0))
                            .color(p.muted),
                    );
                    ui.add_space(18.0);
                    let resp = ui.add(
                        TextEdit::singleline(&mut self.lock_input)
                            .password(true)
                            .hint_text(i18n::t(lang, "password"))
                            .font(regular(15.0))
                            .desired_width(280.0),
                    );
                    let submit =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if let Some(err) = &self.lock_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).font(regular(13.0)).color(p.danger));
                    }
                    ui.add_space(12.0);
                    let clicked =
                        pill_button(ui, i18n::t(lang, "unlock"), true, false, &p, 200.0);
                    if clicked || submit {
                        let input = std::mem::take(&mut self.lock_input);
                        if self.verify_password(&input) {
                            self.locked_now = false;
                            self.lock_error = None;
                        } else {
                            self.lock_error =
                                Some(i18n::t(lang, "wrong_password").to_string());
                        }
                    }
                    if !resp.has_focus() {
                        resp.request_focus();
                    }
                });
            });
    }

    fn render_locked_prompt(&mut self, ctx: &Context) {
        let p = self.pal();
        let lang = self.lang;
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24));
        let mut close = false;
        let resp = Modal::new(Id::unique("rustwa_locked_prompt"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n::t(lang, "locked_chats"))
                            .font(bold(20.0))
                            .color(p.heading),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 30.0, false, &p, i18n::t(lang, "close")) {
                            close = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(i18n::t(lang, "locked_chats_hint"))
                        .font(regular(13.0))
                        .color(p.muted),
                );
                ui.add_space(10.0);
                let edit = ui.add(
                    TextEdit::singleline(&mut self.locked_prompt_input)
                        .password(true)
                        .hint_text(i18n::t(lang, "password"))
                        .font(regular(14.5))
                        .desired_width(f32::INFINITY),
                );
                let submit = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if let Some(err) = &self.locked_prompt_error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(err).font(regular(13.0)).color(p.danger));
                }
                ui.add_space(12.0);
                if pill_button(ui, i18n::t(lang, "unlock_chats"), true, false, &p, 200.0) || submit {
                    let input = std::mem::take(&mut self.locked_prompt_input);
                    if self.verify_password(&input) {
                        self.show_locked = true;
                        self.locked_prompt_open = false;
                        self.locked_prompt_error = None;
                    } else {
                        self.locked_prompt_error =
                            Some(i18n::t(lang, "wrong_password").to_string());
                    }
                }
            });
        if resp.should_close() || close {
            self.locked_prompt_open = false;
            self.locked_prompt_input.clear();
            self.locked_prompt_error = None;
        }
    }

    pub(crate) fn render_update_banner(&mut self, ui: &mut Ui, p: &Palette) {
        let lang = self.lang;
        let announce = self.update_announce.clone();
        let available =
            matches!(self.update_status, UpdateStatus::Available) && self.update_info.is_some();
        let downloading = self.update_status == UpdateStatus::Downloading;
        let ready = self.update_status == UpdateStatus::Ready;
        let checking = self.update_status == UpdateStatus::Checking;
        let show = announce.is_some()
            || ((available || downloading || ready) && !self.update_banner_dismissed);
        if !show {
            return;
        }
        egui::Panel::top("rustwa_update_banner")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::NONE
                    .fill(p.accent_soft)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    draw_icon(
                        ui.painter(),
                        if ready { Icon::Download } else { Icon::Exclamation },
                        r.center(),
                        16.0,
                        p.accent,
                        1.7,
                    );
                    if let Some(version) = announce {
                        ui.label(
                            RichText::new(i18n::tf(
                                lang,
                                "updated_to",
                                &[("version", &version)],
                            ))
                            .font(bold(13.5))
                            .color(p.heading),
                        );
                        if pill_button(ui, i18n::t(lang, "dismiss"), false, false, p, 96.0) {
                            self.update_announce = None;
                        }
                    } else if ready {
                        let note = self
                            .update_note
                            .clone()
                            .unwrap_or_else(|| i18n::t(lang, "update_ready").to_string());
                        ui.add(
                            Label::new(RichText::new(note).font(regular(13.0)).color(p.heading))
                                .wrap(),
                        );
                        if update::supports_self_replace()
                            && pill_button(
                                ui,
                                i18n::t(lang, "update_restart"),
                                true,
                                false,
                                p,
                                170.0,
                            )
                        {
                            self.install_downloaded_update();
                        }
                        if pill_button(ui, i18n::t(lang, "dismiss"), false, false, p, 96.0) {
                            self.update_banner_dismissed = true;
                        }
                    } else if downloading {
                        ui.add(Spinner::new().size(15.0).color(p.accent));
                        ui.label(
                            RichText::new(i18n::t(lang, "update_downloading"))
                                .font(regular(13.0))
                                .color(p.heading),
                        );
                    } else {
                        let version = self
                            .update_info
                            .as_ref()
                            .map(|i| i.version.clone())
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(i18n::tf(
                                lang,
                                "update_available",
                                &[("version", &version)],
                            ))
                            .font(bold(13.5))
                            .color(p.heading),
                        );
                        if pill_button(
                            ui,
                            i18n::t(lang, "update_download"),
                            true,
                            false,
                            p,
                            170.0,
                        ) {
                            self.start_update_download();
                        }
                        if pill_button(ui, i18n::t(lang, "dismiss"), false, false, p, 96.0) {
                            self.update_banner_dismissed = true;
                        }
                    }
                    if checking {
                        ui.add(Spinner::new().size(14.0).color(p.accent));
                    }
                });
            });
    }

    fn render_settings(&mut self, ctx: &Context) {
        let p = self.pal();
        let lang = self.lang;
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let resp = Modal::new(Id::unique("rustwa_settings")).frame(frame).show(ctx, |ui| {
            ui.set_width(470.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n::t(lang, "settings"))
                        .font(bold(21.0))
                        .color(p.heading),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, 32.0, false, &p, i18n::t(lang, "close")) {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            ScrollArea::vertical()
                .id_salt("rustwa_settings_scroll")
                .max_height(560.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // Appearance
                    settings_section(ui, i18n::t(lang, "appearance"), &p);
                    ui.horizontal(|ui| {
                        let light =
                            pill_button(ui, i18n::t(lang, "light"), !self.dark, false, &p, 110.0);
                        let dark =
                            pill_button(ui, i18n::t(lang, "dark"), self.dark, false, &p, 110.0);
                        if light && self.dark {
                            self.toggle_theme();
                        }
                        if dark && !self.dark {
                            self.toggle_theme();
                        }
                        ui.label(
                            RichText::new(if self.dark {
                                i18n::t(lang, "dark_on")
                            } else {
                                i18n::t(lang, "light_on")
                            })
                            .font(regular(13.0))
                            .color(p.muted),
                        );
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(i18n::t(lang, "accent_color"))
                            .font(bold(13.0))
                            .color(p.heading),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let names = ["Green", "Blue", "Red", "Purple", "Orange", "Pink"];
                        let swatches =
                            [0x00A884u32, 0x2F80ED, 0xEB5757, 0x9B51E0, 0xF2994A, 0xEC6FA8];
                        for (i, name) in names.iter().enumerate() {
                            let selected = self.accent == i as u8;
                            let color = Color32::from_rgb(
                                ((swatches[i] >> 16) & 0xFF) as u8,
                                ((swatches[i] >> 8) & 0xFF) as u8,
                                (swatches[i] & 0xFF) as u8,
                            );
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                            ui.painter().circle_filled(rect.center(), 11.0, color);
                            if selected {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    13.0,
                                    egui::Stroke::new(2.0, p.heading),
                                );
                            }
                            if resp.clicked() {
                                self.set_accent(i as u8);
                            }
                            resp.on_hover_text(*name);
                        }
                    });
                    ui.add_space(14.0);
                    // Language
                    settings_section(ui, i18n::t(lang, "language"), &p);
                    ui.horizontal_wrapped(|ui| {
                        for option in Lang::ALL {
                            let selected = self.lang == option;
                            if pill_button(ui, option.native_name(), selected, false, &p, 104.0)
                                && !selected
                            {
                                self.set_lang(option);
                            }
                        }
                    });
                    ui.add_space(14.0);
                    // Account
                    settings_section(ui, i18n::t(lang, "account"), &p);
                    let (dot, status_text) = match self.mode {
                        Mode::Live => {
                            let color = match self.connection {
                                ConnectionState::Connected => p.online,
                                ConnectionState::Failed | ConnectionState::Disconnected => p.danger,
                                _ => c(0xF2B33D),
                            };
                            (
                                color,
                                format!("WhatsApp · {}", self.connection.label()),
                            )
                        }
                        Mode::Demo => (p.accent, i18n::t(lang, "demo_mode").to_string()),
                        Mode::Onboarding => (p.muted, i18n::t(lang, "not_linked").to_string()),
                    };
                    ui.horizontal(|ui| {
                        let (dot_rect, _) =
                            ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 5.0, dot);
                        ui.label(RichText::new(status_text).font(bold(14.0)).color(p.heading));
                    });
                    if self.mode == Mode::Live {
                        let who = self
                            .self_jid
                            .as_deref()
                            .map(phone_from_jid)
                            .filter(|phone| !phone.is_empty())
                            .unwrap_or_else(|| i18n::t(lang, "paired_device").to_string());
                        ui.label(
                            RichText::new(i18n::tf(lang, "linked_number", &[("number", &who)]))
                                .font(regular(13.0))
                                .color(p.muted),
                        );
                    } else {
                        ui.label(
                            RichText::new(i18n::t(lang, "demo_note"))
                                .font(regular(13.0))
                                .color(p.muted),
                        );
                    }
                    ui.add_space(14.0);
                    // App lock
                    settings_section(ui, i18n::t(lang, "app_lock"), &p);
                    ui.add(
                        Label::new(
                            RichText::new(i18n::t(lang, "app_lock_note"))
                                .font(regular(12.5))
                                .color(p.muted),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    let mut save_password: Option<String> = None;
                    let mut remove_password = false;
                    if !self.password_is_set() {
                        password_input(ui, i18n::t(lang, "new_password"), &mut self.pw_new, &p);
                        ui.add_space(4.0);
                        password_input(
                            ui,
                            i18n::t(lang, "confirm_password"),
                            &mut self.pw_confirm,
                            &p,
                        );
                        if let Some(err) = &self.pw_error {
                            ui.add_space(4.0);
                            ui.label(RichText::new(err).font(regular(12.5)).color(p.danger));
                        }
                        ui.add_space(6.0);
                        if pill_button(ui, i18n::t(lang, "set_password"), true, false, &p, 170.0) {
                            let new = self.pw_new.trim().to_string();
                            if new.chars().count() < 4 {
                                self.pw_error = Some(i18n::t(lang, "password_short").to_string());
                            } else if new != self.pw_confirm.trim() {
                                self.pw_error =
                                    Some(i18n::t(lang, "password_mismatch").to_string());
                            } else {
                                save_password = Some(new);
                            }
                        }
                    } else {
                        password_input(
                            ui,
                            i18n::t(lang, "current_password"),
                            &mut self.pw_current,
                            &p,
                        );
                        ui.add_space(4.0);
                        password_input(ui, i18n::t(lang, "new_password"), &mut self.pw_new, &p);
                        ui.add_space(4.0);
                        password_input(
                            ui,
                            i18n::t(lang, "confirm_password"),
                            &mut self.pw_confirm,
                            &p,
                        );
                        if let Some(err) = &self.pw_error {
                            ui.add_space(4.0);
                            ui.label(RichText::new(err).font(regular(12.5)).color(p.danger));
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if pill_button(
                                ui,
                                i18n::t(lang, "change_password"),
                                true,
                                false,
                                &p,
                                180.0,
                            ) {
                                let current = self.pw_current.clone();
                                let new = self.pw_new.trim().to_string();
                                if !self.verify_password(current.trim()) {
                                    self.pw_error =
                                        Some(i18n::t(lang, "wrong_password").to_string());
                                } else if new.chars().count() < 4 {
                                    self.pw_error =
                                        Some(i18n::t(lang, "password_short").to_string());
                                } else if new != self.pw_confirm.trim() {
                                    self.pw_error =
                                        Some(i18n::t(lang, "password_mismatch").to_string());
                                } else {
                                    save_password = Some(new);
                                }
                            }
                            if pill_button(
                                ui,
                                i18n::t(lang, "remove_password"),
                                false,
                                true,
                                &p,
                                180.0,
                            ) {
                                let current = self.pw_current.clone();
                                if self.verify_password(current.trim()) {
                                    remove_password = true;
                                } else {
                                    self.pw_error =
                                        Some(i18n::t(lang, "wrong_password").to_string());
                                }
                            }
                        });
                    }
                    if let Some(new) = save_password {
                        self.set_app_password(&new);
                    }
                    if remove_password {
                        self.remove_app_password();
                    }
                    ui.add_space(14.0);
                    // Notification sound
                    settings_section(ui, i18n::t(lang, "notification_sound"), &p);
                    let current = self
                        .config_store
                        .get_setting("notification_sound")
                        .ok()
                        .flatten()
                        .unwrap_or_default();
                    let label = if current.trim().is_empty() {
                        i18n::t(lang, "system_beep").to_string()
                    } else {
                        std::path::Path::new(&current)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&current)
                            .to_string()
                    };
                    ui.label(RichText::new(label).font(regular(13.0)).color(p.muted));
                    ui.horizontal(|ui| {
                        if pill_button(ui, i18n::t(lang, "choose_sound"), false, false, &p, 170.0)
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Audio", &["wav", "mp3", "ogg", "oga"])
                                .pick_file()
                            {
                                let _ = self
                                    .config_store
                                    .set_setting("notification_sound", &path.display().to_string());
                            }
                        }
                        if pill_button(ui, i18n::t(lang, "reset_default"), false, false, &p, 150.0)
                        {
                            let _ = self
                                .config_store
                                .set_setting("notification_sound", &String::new());
                        }
                    });
                    ui.add_space(14.0);
                    // Updates
                    settings_section(ui, i18n::t(lang, "auto_update"), &p);
                    ui.label(
                        RichText::new(i18n::t(lang, "auto_update_note"))
                            .font(regular(12.5))
                            .color(p.muted),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let on = pill_button(ui, "ON", self.auto_update, false, &p, 70.0);
                        let off = pill_button(ui, "OFF", !self.auto_update, false, &p, 70.0);
                        if on && !self.auto_update {
                            self.auto_update = true;
                            let _ = self.config_store.set_setting("auto_update", "1");
                            self.start_update_check();
                        }
                        if off && self.auto_update {
                            self.auto_update = false;
                            let _ = self.config_store.set_setting("auto_update", "0");
                        }
                        if pill_button(ui, i18n::t(lang, "check_updates"), false, false, &p, 180.0)
                        {
                            self.start_update_check();
                        }
                    });
                    if let Some(info) = &self.update_info {
                        if matches!(
                            self.update_status,
                            UpdateStatus::Available | UpdateStatus::Ready
                        ) {
                            ui.label(
                                RichText::new(i18n::tf(
                                    lang,
                                    "update_available",
                                    &[("version", &info.version)],
                                ))
                                .font(regular(12.5))
                                .color(p.accent),
                            );
                        }
                    }
                    if let Some(err) = &self.update_error {
                        ui.label(RichText::new(err).font(regular(12.5)).color(p.danger));
                    }
                    if let Some(note) = &self.update_note {
                        ui.add(
                            Label::new(
                                RichText::new(note).font(regular(12.0)).color(p.muted),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(14.0);
                    // Storage
                    settings_section(ui, i18n::t(lang, "storage"), &p);
                    let path_text = self
                        .store
                        .as_ref()
                        .map(|store| store.path().display().to_string())
                        .unwrap_or_else(|| self.data_dir.display().to_string());
                    Frame::new()
                        .fill(p.chip_bg)
                        .corner_radius(9)
                        .inner_margin(Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                Label::new(
                                    RichText::new(path_text).font(regular(12.0)).color(p.muted),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(14.0);
                    // About
                    settings_section(ui, i18n::t(lang, "about"), &p);
                    ui.label(
                        RichText::new(i18n::tf(
                            lang,
                            "about_version",
                            &[("version", update::CURRENT_VERSION)],
                        ))
                        .font(regular(13.0))
                        .color(p.muted),
                    );
                    ui.label(
                        RichText::new(i18n::t(lang, "unofficial"))
                            .font(regular(12.0))
                            .color(p.faint),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if self.mode == Mode::Demo {
                            if pill_button(
                                ui,
                                i18n::t(lang, "back_welcome"),
                                false,
                                false,
                                &p,
                                170.0,
                            ) {
                                self.go_welcome();
                            }
                        } else if self.mode == Mode::Live {
                            if pill_button(
                                ui,
                                i18n::t(lang, "unlink_device"),
                                false,
                                true,
                                &p,
                                170.0,
                            ) {
                                self.settings_open = false;
                                self.confirm_unlink = true;
                            }
                        }
                    });
                });
        });
        if resp.should_close() || close {
            self.settings_open = false;
        }
    }

    fn render_profile(&mut self, ctx: &Context) {
        let Some(chat_id) = self.profile_open.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id).cloned() else {
            self.profile_open = None;
            return;
        };
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let resp = Modal::new(Id::unique("rustwa_profile"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(400.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Profile").font(bold(21.0)).color(p.heading));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 32.0, false, &p, "Close") {
                            close = true;
                        }
                    });
                });
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                    if let Some(texture) = self.avatars.get(&chat.id) {
                        draw_avatar_image(ui.painter(), r.center(), 44.0, texture, None);
                    } else {
                        draw_avatar(ui.painter(), r.center(), 44.0, &chat.name, chat.color, None);
                    }
                    ui.add_space(8.0);
                    let name = if chat.name.is_empty() {
                        name_from_jid(&chat.id)
                    } else {
                        chat.name.clone()
                    };
                    ui.label(RichText::new(name).font(bold(19.0)).color(p.heading));
                    let phone = if chat.phone.is_empty() {
                        phone_from_jid(&chat.id)
                    } else {
                        chat.phone.clone()
                    };
                    if !phone.is_empty() {
                        ui.label(RichText::new(phone).font(regular(13.5)).color(p.muted));
                    }
                    if chat.is_group {
                        ui.label(RichText::new("Group").font(regular(12.5)).color(p.muted));
                    } else {
                        let online = self.presence.get(&chat.id).copied().unwrap_or(false);
                        let status_line = if online {
                            "online".to_string()
                        } else {
                            "offline".to_string()
                        };
                        let color = if online { p.online } else { p.muted };
                        ui.label(RichText::new(status_line).font(regular(12.5)).color(color));
                    }
                });
                ui.add_space(12.0);
                if let Some(about) = self.contact_about.get(&chat.id) {
                    settings_section(ui, "About", &p);
                    ui.label(
                        RichText::new(about.clone())
                            .font(regular(13.5))
                            .color(p.text),
                    );
                    ui.add_space(10.0);
                }
                settings_section(ui, "Actions", &p);
                let blocked = self.is_chat_blocked(&chat.id);
                ui.horizontal(|ui| {
                    let label = if chat.muted { "Unmute" } else { "Mute" };
                    if pill_button(ui, label, false, false, &p, 120.0) {
                        self.toggle_mute_chat(&chat.id);
                    }
                    if !chat.is_group {
                        let block_label = if blocked {
                            "Unblock contact"
                        } else {
                            "Block contact"
                        };
                        if pill_button(ui, block_label, false, false, &p, 160.0) {
                            self.toggle_block_chat(&chat.id);
                        }
                    }
                });
                ui.add_space(6.0);
                if blocked {
                    ui.label(
                        RichText::new("This contact is blocked.")
                            .font(regular(12.0))
                            .color(p.danger),
                    );
                } else if chat.is_group {
                    ui.label(
                        RichText::new("Blocking is available for contacts only.")
                            .font(regular(11.5))
                            .color(p.faint),
                    );
                }
            });
        if resp.should_close() || close {
            self.profile_open = None;
        }
    }

    fn render_paste_preview(&mut self, ctx: &Context) {
        let p = self.pal();
        // Load texture before mutable borrow of preview for rendering.
        if let Some(preview) = self.paste_preview.as_mut() {
            if preview.texture.is_none() {
                if let Ok(bytes) = std::fs::read(&preview.path) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let ci = egui::ColorImage::from_rgba_unmultiplied(size, &rgba.into_raw());
                        preview.texture = Some(ctx.load_texture(
                            "paste_preview",
                            ci,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }
        let Some(preview) = self.paste_preview.as_mut() else {
            return;
        };
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let mut send = false;
        let resp = Modal::new(Id::unique("rustwa_paste_preview"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(
                    RichText::new("Send photo")
                        .font(bold(21.0))
                        .color(p.heading),
                );
                ui.add_space(8.0);
                if let Some(tex) = &preview.texture {
                    let size = tex.size_vec2();
                    let max_w = 360.0;
                    let scale = (max_w / size.x).min(1.0);
                    ui.image((tex.id(), size * scale));
                } else {
                    ui.label(
                        RichText::new("Loading preview...")
                            .font(regular(13.0))
                            .color(p.muted),
                    );
                }
                ui.add_space(10.0);
                ui.label(RichText::new("Caption").font(bold(13.0)).color(p.heading));
                ui.add(
                    TextEdit::multiline(&mut preview.caption)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .font(regular(14.0)),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "Cancel", false, false, &p, 110.0) {
                        close = true;
                    }
                    if pill_button(ui, "Send", true, false, &p, 110.0) {
                        send = true;
                    }
                });
            });
        if send {
            let path = self.paste_preview.as_ref().map(|pr| pr.path.clone());
            let caption = self
                .paste_preview
                .as_ref()
                .map(|pr| pr.caption.clone())
                .unwrap_or_default();
            if let Some(path) = path {
                self.send_photo(path, Some(caption));
            }
            self.paste_preview = None;
        } else if resp.should_close() || close {
            self.paste_preview = None;
        }
    }

    fn render_new_chat(&mut self, ctx: &Context) {
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let mut submit = false;
        let resp = Modal::new(Id::unique("rustwa_new_chat"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("New chat").font(bold(21.0)).color(p.heading));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 32.0, false, &p, "Close") {
                            close = true;
                        }
                    });
                });
                ui.label(
                    RichText::new(match self.mode {
                        Mode::Live => "Start a one-to-one chat with a phone number on WhatsApp.",
                        Mode::Demo => {
                            "Create a local demo chat. The reply is generated on this computer."
                        }
                        Mode::Onboarding => "",
                    })
                    .font(regular(13.5))
                    .color(p.muted),
                );
                ui.add_space(14.0);
                labeled_input(ui, "Name", &mut self.new_chat_name, "e.g. Jordan Lee", &p);
                ui.add_space(8.0);
                labeled_input(
                    ui,
                    "Phone number",
                    &mut self.new_chat_phone,
                    "e.g. +1 415 555 0132",
                    &p,
                );
                if let Some(error) = &self.new_chat_error {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        draw_icon(
                            ui.painter(),
                            Icon::Exclamation,
                            r.center(),
                            15.0,
                            p.danger,
                            1.6,
                        );
                        ui.label(RichText::new(error).font(regular(13.0)).color(p.danger));
                    });
                }
                ui.add_space(18.0);
                ui.add_space(8.0);
                if self.mode != Mode::Onboarding
                    && pill_button(ui, "Create a group instead", false, false, &p, 210.0)
                {
                    self.new_chat_open = false;
                    self.new_chat_error = None;
                    self.group_dialog_open = true;
                    self.new_group_error = None;
                    close = true;
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "Cancel", false, false, &p, 120.0) {
                        close = true;
                    }
                    if pill_button(ui, "Start chat", true, false, &p, 150.0) {
                        submit = true;
                    }
                });
            });
        if submit {
            self.create_new_chat();
        } else if resp.should_close() || close {
            self.new_chat_open = false;
            self.new_chat_error = None;
        }
    }

    fn render_new_group(&mut self, ctx: &Context) {
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let mut submit = false;
        let resp = Modal::new(Id::unique("rustwa_new_group"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("New group").font(bold(21.0)).color(p.heading));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 32.0, false, &p, "Close") {
                            close = true;
                        }
                    });
                });
                ui.label(
                    RichText::new(match self.mode {
                        Mode::Live => "Create a WhatsApp group and add members by phone number.",
                        Mode::Demo => "Create a local demo group on this computer.",
                        Mode::Onboarding => "",
                    })
                    .font(regular(13.5))
                    .color(p.muted),
                );
                ui.add_space(14.0);
                labeled_input(
                    ui,
                    "Group name",
                    &mut self.new_group_name,
                    "e.g. Weekend trip",
                    &p,
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Members (phone numbers, one per line or comma separated)")
                        .font(bold(13.0))
                        .color(p.muted),
                );
                ui.add_space(3.0);
                Frame::new()
                    .fill(p.input_bg)
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            TextEdit::multiline(&mut self.new_group_phones)
                                .frame(Frame::NONE)
                                .font(regular(14.0))
                                .text_color(p.heading)
                                .hint_text("+39 333 1234567\n+39 347 7654321")
                                .desired_rows(4)
                                .desired_width(f32::INFINITY),
                        );
                    });
                if let Some(error) = &self.new_group_error {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        draw_icon(
                            ui.painter(),
                            Icon::Exclamation,
                            r.center(),
                            15.0,
                            p.danger,
                            1.6,
                        );
                        ui.label(RichText::new(error).font(regular(13.0)).color(p.danger));
                    });
                }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "Cancel", false, false, &p, 120.0) {
                        close = true;
                    }
                    if self.creating_group {
                        ui.add(Spinner::new().size(16.0).color(p.accent));
                        ui.label(
                            RichText::new("Creating group…")
                                .font(regular(13.0))
                                .color(p.muted),
                        );
                    } else if pill_button(ui, "Create group", true, false, &p, 160.0) {
                        submit = true;
                    }
                });
            });
        if submit {
            self.create_group();
        } else if resp.should_close() || close {
            self.group_dialog_open = false;
            self.new_group_error = None;
        }
    }

    fn render_stickers(&mut self, ctx: &Context) {
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(20))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let mut send_hash: Option<String> = None;
        let mut retry = false;
        let resp = Modal::new(Id::unique("rustwa_stickers"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Stickers").font(bold(21.0)).color(p.heading));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 32.0, false, &p, "Close") {
                            close = true;
                        }
                    });
                });
                ui.label(
                    RichText::new("Saved stickers from your phone")
                        .font(regular(13.0))
                        .color(p.muted),
                );
                ui.add_space(10.0);
                if self.favorite_stickers.is_empty() {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No saved stickers yet")
                                .font(bold(16.0))
                                .color(p.heading),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("Link your phone and sync stickers.")
                                .font(regular(13.0))
                                .color(p.muted),
                        );
                    });
                    ui.add_space(24.0);
                } else {
                    ScrollArea::vertical()
                        .id_salt("rustwa_sticker_modal")
                        .max_height(360.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                                for sticker in self.favorite_stickers.clone() {
                                    let has_texture =
                                        self.sticker_textures.contains_key(&sticker.filehash);
                                    let downloading = self
                                        .media_requested
                                        .contains(&format!("sticker:{}", sticker.filehash));
                                    let (rect, resp) =
                                        ui.allocate_exact_size(vec2(84.0, 84.0), Sense::click());
                                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                    if resp.hovered() {
                                        ui.painter().rect_stroke(
                                            rect,
                                            CornerRadius::same(10),
                                            Stroke::new(1.5, p.accent),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    if has_texture {
                                        if let Some(texture) =
                                            self.sticker_textures.get(&sticker.filehash)
                                        {
                                            ui.painter().image(
                                                texture.id(),
                                                rect,
                                                Rect::from_min_max(
                                                    Pos2::new(0.0, 0.0),
                                                    Pos2::new(1.0, 1.0),
                                                ),
                                                Color32::WHITE,
                                            );
                                        }
                                    } else {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(10),
                                            p.chip_bg,
                                        );
                                        if downloading {
                                            let spinner_rect = Rect::from_center_size(
                                                rect.center(),
                                                vec2(24.0, 24.0),
                                            );
                                            ui.put(
                                                spinner_rect,
                                                Spinner::new().size(22.0).color(p.accent),
                                            );
                                        } else {
                                            draw_icon(
                                                ui.painter(),
                                                Icon::Download,
                                                rect.center(),
                                                22.0,
                                                p.muted,
                                                1.6,
                                            );
                                        }
                                    }
                                    if resp.clicked() {
                                        if has_texture {
                                            send_hash = Some(sticker.filehash.clone());
                                        } else {
                                            retry = true;
                                        }
                                    }
                                }
                            });
                        });
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} saved stickers", self.favorite_stickers.len()))
                        .font(regular(12.0))
                        .color(p.muted),
                );
            });
        if retry {
            self.retry_missing_stickers();
        }
        if let Some(hash) = send_hash {
            self.send_sticker(&hash);
            self.sticker_picker_open = false;
        } else if resp.should_close() || close {
            self.sticker_picker_open = false;
        }
    }

    fn render_unlink_confirm(&mut self, ctx: &Context) {
        let p = self.pal();
        let frame = Frame::new()
            .fill(p.panel)
            .corner_radius(18)
            .inner_margin(Margin::same(24))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 32,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let mut close = false;
        let mut confirm = false;
        let resp = Modal::new(Id::unique("rustwa_unlink")).frame(frame).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 17.0, alpha(p.danger, 30));
                draw_icon(ui.painter(), Icon::Exclamation, r.center(), 20.0, p.danger, 1.8);
                ui.label(RichText::new("Unlink this device?").font(bold(20.0)).color(p.heading));
            });
            ui.add_space(8.0);
            ui.add(
                Label::new(
                    RichText::new(
                        "You will need to scan the QR code again to use WhatsApp on this computer. Your locally stored chat history stays on this device.",
                    )
                    .font(regular(14.0))
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                if pill_button(ui, "Cancel", false, false, &p, 120.0) {
                    close = true;
                }
                if pill_button(ui, "Unlink device", false, true, &p, 160.0) {
                    confirm = true;
                }
            });
        });
        if confirm {
            self.request_unlink();
        } else if resp.should_close() || close {
            self.confirm_unlink = false;
        }
    }

    // ----- toast ---------------------------------------------------------------

    pub(crate) fn render_toast(&mut self, ctx: &Context) {
        let Some(toast) = &self.toast else {
            return;
        };
        let p = self.pal();
        let elapsed = toast.created.elapsed().as_secs_f32();
        let fade = ((4.6 - elapsed) / 0.35).clamp(0.0, 1.0);
        let a = (fade * 255.0) as u8;
        let bg = if toast.error {
            theme::alpha(p.danger, a)
        } else if p.dark {
            theme::alpha(c(0xE9EDEF), a)
        } else {
            theme::alpha(c(0x1F2B33), a)
        };
        let fg = if toast.error {
            theme::alpha(Color32::WHITE, a)
        } else if p.dark {
            theme::alpha(c(0x111B21), a)
        } else {
            theme::alpha(Color32::WHITE, a)
        };
        egui::Area::new(Id::unique("rustwa_toast"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -24.0])
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(bg)
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(16, 10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(60),
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(&toast.text).font(bold(13.5)).color(fg));
                    });
            });
    }
}

fn onboarding_feature(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    detail: &str,
    p: Palette,
    dark_bg: bool,
) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
        let bg = if dark_bg {
            p.accent_soft
        } else {
            alpha(Color32::WHITE, 24)
        };
        let fg = if dark_bg { p.accent } else { Color32::WHITE };
        ui.painter().circle_filled(r.center(), 18.0, bg);
        draw_icon(ui.painter(), icon, r.center(), 19.0, fg, 1.7);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).font(bold(14.5)).color(Color32::WHITE));
            ui.label(
                RichText::new(detail)
                    .font(regular(12.5))
                    .color(alpha(Color32::WHITE, 190)),
            );
        });
    });
    ui.add_space(14.0);
}

fn settings_section(ui: &mut Ui, title: &str, p: &Palette) {
    ui.label(
        RichText::new(title.to_uppercase())
            .font(bold(11.0))
            .color(p.faint),
    );
    ui.add_space(5.0);
}

pub(crate) fn labeled_input(ui: &mut Ui, label: &str, value: &mut String, hint: &str, p: &Palette) {
    ui.label(RichText::new(label).font(bold(13.0)).color(p.muted));
    ui.add_space(3.0);
    Frame::new()
        .fill(p.input_bg)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                TextEdit::singleline(value)
                    .frame(Frame::NONE)
                    .font(regular(15.0))
                    .text_color(p.heading)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            );
        });
}

pub(crate) fn password_input(ui: &mut Ui, label: &str, value: &mut String, p: &Palette) {
    ui.label(RichText::new(label).font(bold(12.5)).color(p.muted));
    ui.add_space(2.0);
    Frame::new()
        .fill(p.input_bg)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                TextEdit::singleline(value)
                    .frame(Frame::NONE)
                    .password(true)
                    .font(regular(14.5))
                    .text_color(p.heading)
                    .desired_width(f32::INFINITY),
            );
        });
}

pub(crate) fn list_time(ts: i64, now: i64) -> String {
    format_list_time(ts, now)
}
