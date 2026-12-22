use eframe::egui;
use windows_reactor::{Brush, Color, EncodedImage};

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub(crate) is_dark: bool,
    pub(crate) window_bg: Color,
    pub(crate) chrome_bg: Color,
    pub(crate) nav_rail_bg: Color,
    pub(crate) nav_rail_hover: Color,
    pub(crate) nav_rail_selected: Color,
    pub(crate) nav_rail_icon: Color,
    pub(crate) nav_rail_icon_active: Color,
    pub(crate) nav_rail_divider: Color,
    pub(crate) sidebar_bg: Color,
    pub(crate) header_bg: Color,
    pub(crate) hover_bg: Color,
    pub(crate) selected: Color,
    pub(crate) input_bg: Color,
    pub(crate) border: Color,
    pub(crate) border_subtle: Color,
    pub(crate) text_primary: Color,
    pub(crate) text_secondary: Color,
    pub(crate) text_on_accent: Color,
    pub(crate) accent: Color,
    pub(crate) accent_hover: Color,
    pub(crate) accent_pressed: Color,
    pub(crate) accent_tonal_bg: Color,
    pub(crate) accent_tonal_text: Color,
    pub(crate) link: Color,
    pub(crate) bubble_in: Color,
    pub(crate) bubble_in_border: Color,
    pub(crate) bubble_out: Color,
    pub(crate) bubble_out_border: Color,
    pub(crate) bubble_outer_shadow: Color,
    pub(crate) bubble_out_text: Color,
    pub(crate) quote_bg: Color,
    pub(crate) quote_in_bg: Color,
    pub(crate) quote_out_bg: Color,
    pub(crate) date_pill_bg: Color,
    pub(crate) date_pill_text: Color,
    pub(crate) reaction_bg: Color,
    pub(crate) reaction_border: Color,
    pub(crate) danger: Color,
    pub(crate) danger_hover: Color,
    pub(crate) danger_tonal_bg: Color,
    pub(crate) danger_tonal_hover: Color,
    pub(crate) success: Color,
    pub(crate) badge: Color,
    pub(crate) badge_muted: Color,
    pub(crate) btn_neutral_bg: Color,
    pub(crate) btn_neutral_hover: Color,
    pub(crate) settings_bg: Color,
    pub(crate) settings_side: Color,
    pub(crate) settings_card: Color,
    pub(crate) settings_selected: Color,
    pub(crate) settings_card_border: Color,
}

impl Palette {
    pub(crate) fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                is_dark: true,
                window_bg: Color::rgb(22, 25, 29),
                chrome_bg: Color::rgb(18, 20, 22),
                nav_rail_bg: Color::rgb(18, 20, 22),
                nav_rail_hover: Color::argb(26, 255, 255, 255),
                nav_rail_selected: Color::argb(22, 255, 255, 255),
                nav_rail_icon: Color::rgb(223, 226, 231),
                nav_rail_icon_active: Color::rgb(102, 166, 255),
                nav_rail_divider: Color::argb(24, 255, 255, 255),
                sidebar_bg: Color::rgb(34, 38, 43),
                header_bg: Color::rgb(34, 38, 43),
                hover_bg: Color::argb(22, 255, 255, 255),
                selected: Color::rgb(31, 52, 77),
                input_bg: Color::rgb(22, 25, 29),
                border: Color::argb(28, 255, 255, 255),
                border_subtle: Color::argb(16, 255, 255, 255),
                text_primary: Color::rgb(223, 226, 231),
                text_secondary: Color::rgb(159, 172, 188),
                text_on_accent: Color::rgb(255, 255, 255),
                accent: Color::rgb(0, 90, 224),
                accent_hover: Color::rgb(51, 132, 255),
                accent_pressed: Color::rgb(0, 69, 173),
                accent_tonal_bg: Color::rgb(0, 55, 138),
                accent_tonal_text: Color::rgb(143, 191, 255),
                link: Color::rgb(102, 166, 255),
                bubble_in: Color::rgb(40, 45, 51),
                bubble_in_border: Color::rgb(52, 58, 66),
                bubble_out: Color::rgb(31, 52, 77),
                bubble_out_border: Color::rgb(44, 65, 90),
                bubble_outer_shadow: Color::argb(145, 3, 4, 4),
                bubble_out_text: Color::rgb(223, 226, 231),
                quote_bg: Color::rgb(29, 32, 37),
                quote_in_bg: Color::rgb(34, 38, 43),
                quote_out_bg: Color::argb(76, 0, 0, 0),
                date_pill_bg: Color::argb(22, 255, 255, 255),
                date_pill_text: Color::rgb(223, 226, 231),
                reaction_bg: Color::rgb(29, 32, 37),
                reaction_border: Color::rgb(46, 52, 60),
                danger: Color::rgb(233, 73, 73),
                danger_hover: Color::rgb(195, 24, 24),
                danger_tonal_bg: Color::rgb(95, 12, 12),
                danger_tonal_hover: Color::rgb(123, 15, 15),
                success: Color::rgb(106, 205, 139),
                badge: Color::rgb(195, 24, 24),
                badge_muted: Color::rgb(89, 100, 115),
                btn_neutral_bg: Color::rgb(44, 50, 58),
                btn_neutral_hover: Color::rgb(56, 64, 74),
                settings_bg: Color::rgb(22, 25, 29),
                settings_side: Color::rgb(34, 38, 43),
                settings_card: Color::rgb(34, 38, 43),
                settings_selected: Color::rgb(31, 52, 77),
                settings_card_border: Color::argb(20, 255, 255, 255),
            }
        } else {
            Self {
                is_dark: false,
                window_bg: Color::rgb(235, 236, 240),
                chrome_bg: Color::rgb(255, 255, 255),
                nav_rail_bg: Color::rgb(0, 90, 224),
                nav_rail_hover: Color::argb(38, 0, 0, 0),
                nav_rail_selected: Color::argb(64, 0, 0, 0),
                nav_rail_icon: Color::rgb(255, 255, 255),
                nav_rail_icon_active: Color::rgb(255, 255, 255),
                nav_rail_divider: Color::argb(60, 255, 255, 255),
                sidebar_bg: Color::rgb(255, 255, 255),
                header_bg: Color::rgb(255, 255, 255),
                hover_bg: Color::rgb(241, 242, 244),
                selected: Color::rgb(229, 241, 255),
                input_bg: Color::rgb(241, 242, 244),
                border: Color::argb(30, 8, 27, 58),
                border_subtle: Color::argb(18, 8, 27, 58),
                text_primary: Color::rgb(8, 27, 58),
                text_secondary: Color::rgb(90, 105, 129),
                text_on_accent: Color::rgb(255, 255, 255),
                accent: Color::rgb(0, 104, 255),
                accent_hover: Color::rgb(0, 69, 173),
                accent_pressed: Color::rgb(0, 55, 138),
                accent_tonal_bg: Color::rgb(229, 241, 255),
                accent_tonal_text: Color::rgb(0, 69, 173),
                link: Color::rgb(0, 104, 255),
                bubble_in: Color::rgb(255, 255, 255),
                bubble_in_border: Color::argb(56, 21, 39, 71),
                bubble_out: Color::rgb(229, 241, 255),
                bubble_out_border: Color::argb(56, 0, 90, 224),
                bubble_outer_shadow: Color::argb(42, 21, 39, 71),
                bubble_out_text: Color::rgb(8, 27, 58),
                quote_bg: Color::rgb(241, 242, 244),
                quote_in_bg: Color::rgb(235, 236, 240),
                quote_out_bg: Color::rgb(199, 224, 255),
                date_pill_bg: Color::argb(54, 0, 0, 0),
                date_pill_text: Color::rgb(255, 255, 255),
                reaction_bg: Color::rgb(255, 255, 255),
                reaction_border: Color::argb(46, 21, 39, 71),
                danger: Color::rgb(195, 24, 24),
                danger_hover: Color::rgb(154, 19, 19),
                danger_tonal_bg: Color::rgb(251, 228, 228),
                danger_tonal_hover: Color::rgb(249, 205, 205),
                success: Color::rgb(55, 179, 97),
                badge: Color::rgb(195, 24, 24),
                badge_muted: Color::rgb(139, 150, 167),
                btn_neutral_bg: Color::rgb(229, 231, 235),
                btn_neutral_hover: Color::rgb(209, 213, 219),
                settings_bg: Color::rgb(235, 236, 240),
                settings_side: Color::rgb(255, 255, 255),
                settings_card: Color::rgb(255, 255, 255),
                settings_selected: Color::rgb(229, 241, 255),
                settings_card_border: Color::argb(24, 8, 27, 58),
            }
        }
    }

    pub(crate) fn for_mode_with_settings(dark: bool, settings: &crate::gui::AppSettings) -> Self {
        let mut p = Self::for_mode(dark);
        if let Some((r, g, b, _)) = settings
            .custom_primary_color
            .as_deref()
            .and_then(crate::gui::winui_bridge::parse_hex_color)
        {
            p.accent = Color::rgb(r, g, b);
            p.accent_hover = Color::rgb(
                r.saturating_add(24),
                g.saturating_add(24),
                b.saturating_add(24),
            );
            p.accent_pressed = Color::rgb(
                r.saturating_sub(24),
                g.saturating_sub(24),
                b.saturating_sub(24),
            );
            p.link = p.accent;
            if !dark {
                p.nav_rail_bg = p.accent;
            }
        }
        if let Some((r, g, b, _)) = settings
            .custom_accent_color
            .as_deref()
            .and_then(crate::gui::winui_bridge::parse_hex_color)
        {
            p.accent_tonal_bg = Color::argb(if dark { 90 } else { 48 }, r, g, b);
            p.accent_tonal_text = Color::rgb(r, g, b);
            p.link = Color::rgb(r, g, b);
        }
        if let Some((r, g, b, _)) = settings
            .custom_bubble_out_bg
            .as_deref()
            .and_then(crate::gui::winui_bridge::parse_hex_color)
        {
            p.bubble_out = Color::rgb(r, g, b);
        }
        if let Some((r, g, b, _)) = settings
            .custom_bubble_in_bg
            .as_deref()
            .and_then(crate::gui::winui_bridge::parse_hex_color)
        {
            p.bubble_in = Color::rgb(r, g, b);
        }
        p
    }

    pub(crate) fn bg(self) -> Brush {
        Brush::Solid(self.window_bg)
    }

    pub(crate) fn sidebar(self) -> Brush {
        Brush::Solid(self.sidebar_bg)
    }

    pub(crate) fn header(self) -> Brush {
        Brush::Solid(self.header_bg)
    }

    pub(crate) fn border_brush(self) -> Brush {
        Brush::Solid(self.border)
    }

    pub(crate) fn border_subtle_brush(self) -> Brush {
        Brush::Solid(self.border_subtle)
    }

    pub(crate) fn reaction_border_brush(self) -> Brush {
        Brush::Solid(self.reaction_border)
    }

    pub(crate) fn primary(self) -> Brush {
        Brush::Solid(self.text_primary)
    }

    pub(crate) fn secondary(self) -> Brush {
        Brush::Solid(self.text_secondary)
    }

    pub(crate) fn accent_brush(self) -> Brush {
        Brush::Solid(self.accent)
    }

    pub(crate) fn danger_brush(self) -> Brush {
        Brush::Solid(self.danger)
    }
}

pub(crate) fn avatar_color_for(name: &str) -> Color {
    const COLORS: [Color; 8] = [
        Color::rgb(0, 104, 255),
        Color::rgb(0, 134, 179),
        Color::rgb(47, 133, 90),
        Color::rgb(217, 119, 6),
        Color::rgb(197, 48, 48),
        Color::rgb(107, 70, 193),
        Color::rgb(184, 50, 128),
        Color::rgb(59, 110, 165),
    ];
    let mut hash: u32 = 2_166_136_261;
    for byte in name.trim().to_lowercase().bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    COLORS[(hash as usize) % COLORS.len()]
}

pub(crate) fn color_image_to_png(image: &egui::ColorImage) -> Option<EncodedImage> {
    let width = u32::try_from(image.size[0]).ok()?;
    let height = u32::try_from(image.size[1]).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let mut rgba = Vec::with_capacity(image.pixels.len().saturating_mul(4));
    for pixel in &image.pixels {
        rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), pixel.a()]);
    }
    let buffer = image::RgbaImage::from_raw(width, height, rgba)?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .ok()?;
    Some(EncodedImage::new(cursor.into_inner()))
}

/// Returns whether a WinUI image cache key represents a user or group avatar texture.
pub(crate) fn is_avatar_image_key(key: &str) -> bool {
    key.starts_with("avt_") || key.starts_with("ava_")
}

/// Center-crops `image` into a square and encodes it as a PNG with a symmetric anti-aliased
/// circular alpha mask so WinUI never relies on `Border.CornerRadius` child clipping.
pub(crate) fn color_image_to_circular_avatar_png(image: &egui::ColorImage) -> Option<EncodedImage> {
    let width = u32::try_from(image.size[0]).ok()?;
    let height = u32::try_from(image.size[1]).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let side = width.min(height);
    let x0 = (width - side) / 2;
    let y0 = (height - side) / 2;
    let center = (side as f32 - 1.0) * 0.5;
    let outer_r = (side as f32) * 0.5;
    let feather = 1.25_f32.min(outer_r.max(0.5));
    let inner_r = (outer_r - feather).max(0.0);
    let side_usize = side as usize;
    let width_usize = width as usize;
    let mut rgba = Vec::with_capacity(side_usize.saturating_mul(side_usize).saturating_mul(4));
    for sy in 0..side {
        let dy = sy as f32 - center;
        let src_y = (y0 + sy) as usize;
        for sx in 0..side {
            let dx = sx as f32 - center;
            let src_x = (x0 + sx) as usize;
            let pixel = image.pixels.get(src_y * width_usize + src_x).copied()?;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist >= outer_r {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else if dist <= inner_r {
                rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), pixel.a()]);
            } else {
                let cov = ((outer_r - dist) / feather).clamp(0.0, 1.0);
                let alpha = (f32::from(pixel.a()) * cov).round() as u8;
                if alpha == 0 {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), alpha]);
                }
            }
        }
    }
    let buffer = image::RgbaImage::from_raw(side, side, rgba)?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .ok()?;
    Some(EncodedImage::new(cursor.into_inner()))
}

pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        if ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn format_duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    let secs = seconds % 60;
    format!("{minutes}:{secs:02}")
}

pub(crate) fn initial_for(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string())
}

pub(crate) fn now_unix() -> i64 {
    crate::login::unix_now() as i64
}
