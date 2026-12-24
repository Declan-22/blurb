use super::color::{self, Palette, SpeakerAccent, TagColor};
use gpui::{BoxShadow, FontWeight, Point, px, rgba};

pub const FONT_UI: &str = "Geist";
pub const FONT_MONO: &str = "Paper Mono";
pub const FONT_SERIF: &str = "Libre Baskerville";

pub const WEIGHT_MEDIUM: FontWeight = FontWeight::MEDIUM;

pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 10.0;
pub const RADIUS_XL: f32 = 12.0;

pub fn with_alpha(color: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    (color & 0xFFFFFF00) | a
}

pub fn lerp_rgba(from: u32, to: u32, k: f32) -> u32 {
    let ch = |c: u32, shift: u32| ((c >> shift) & 0xFF) as f32;
    let mix = |shift: u32| (ch(from, shift) + (ch(to, shift) - ch(from, shift)) * k).round() as u32;
    (mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

pub fn lerp_rgb(from: u32, to: u32, k: f32) -> u32 {
    lerp_rgba(from, to, k)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg_sunken: u32,
    pub bg_canvas: u32,
    pub bg_elevated: u32,
    pub bg_hover: u32,
    pub bg_active: u32,
    pub bg_active_hover: u32,

    pub border_subtle: u32,
    pub border_color: u32,
    pub border_strong: u32,

    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_faint: u32,

    pub accent: u32,
    pub on_accent: u32,
    pub accent_bg: u32,
    pub accent_border: u32,
    pub accent_text: u32,
    pub accent_text_muted: u32,
    pub selection: u32,

    pub success: u32,
    pub warning: u32,
    pub error: u32,
    pub on_error: u32,
    pub calendar_today: u32,

    pub shadow: u32,
    pub shadow_subtle: u32,

    pub tag_colors: [TagColor; super::color::TAG_COLOR_COUNT],
    pub unknown_speaker: SpeakerAccent,
    pub speaker_accents: [SpeakerAccent; super::color::SPEAKER_ACCENT_COUNT],
}

impl Theme {
    const fn from_palette(p: Palette) -> Self {
        Self {
            bg_sunken: p.bg_sunken,
            bg_canvas: p.bg_canvas,
            bg_elevated: p.bg_elevated,
            bg_hover: p.bg_hover,
            bg_active: p.bg_active,
            bg_active_hover: p.bg_active_hover,

            border_subtle: p.border_subtle,
            border_color: p.border_color,
            border_strong: p.border_strong,

            text_primary: p.text_primary,
            text_secondary: p.text_secondary,
            text_muted: p.text_muted,
            text_faint: p.text_faint,

            accent: p.accent,
            on_accent: p.on_accent,
            accent_bg: p.accent_bg,
            accent_border: p.accent_border,
            accent_text: p.accent_text,
            accent_text_muted: p.accent_text_muted,
            selection: p.selection,

            success: p.success,
            warning: p.warning,
            error: p.error,
            on_error: p.on_error,
            calendar_today: p.calendar_today,

            shadow: p.shadow,
            shadow_subtle: p.shadow_subtle,

            tag_colors: p.tag_colors,
            unknown_speaker: p.unknown_speaker,
            speaker_accents: p.speaker_accents,
        }
    }

    /// Resolve a speaker color index (`0..5`) into the active theme's `SpeakerAccent`.
    pub fn speaker_accent(&self, idx: u32) -> SpeakerAccent {
        self.speaker_accents[(idx as usize) % super::color::SPEAKER_ACCENT_COUNT]
    }

    /// Resolve a stored Space/Folder color field (either index `0..10` or legacy hex)
    /// into the active theme's `(bg, border, fg)` `TagColor`.
    pub fn tag_color(&self, raw: u32) -> TagColor {
        let idx = color_index_from_stored(raw);
        self.tag_colors[idx]
    }

    pub fn is_dark(&self) -> bool {
        (self.bg_canvas >> 24) < 0x80
    }

    /// Hover background for items inside `bg_canvas` dropdowns/popovers.
    /// Keeps a clean visual step below `popup_item_active()` in both Light and Dark themes.
    pub fn popup_item_hover(&self) -> u32 {
        if self.is_dark() {
            self.bg_elevated
        } else {
            self.bg_hover
        }
    }

    /// Selected/active background for items inside `bg_canvas` dropdowns/popovers.
    /// Avoids dark mode's near-invisible `bg_active` (#2B2A27) on `bg_canvas` (#282724)
    /// without altering `bg_active` on `bg_sunken` surfaces like the sidebar.
    pub fn popup_item_active(&self) -> u32 {
        if self.is_dark() {
            self.bg_hover
        } else {
            self.bg_active
        }
    }

    /// Hover background for an inline action button nested inside an active `bg_canvas` menu item.
    pub fn popup_item_active_btn_hover(&self) -> u32 {
        if self.is_dark() {
            0x45433Eff
        } else {
            self.bg_active_hover
        }
    }

    pub fn shadow_sm(&self) -> BoxShadow {
        BoxShadow {
            color: rgba(self.shadow_subtle).into(),
            offset: Point {
                x: px(0.),
                y: px(1.),
            },
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }
    }

    pub fn shadow_md(&self) -> BoxShadow {
        BoxShadow {
            color: rgba(self.shadow).into(),
            offset: Point {
                x: px(0.),
                y: px(2.),
            },
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        }
    }

    pub fn shadow_lg(&self) -> BoxShadow {
        BoxShadow {
            color: rgba(self.shadow).into(),
            offset: Point {
                x: px(0.),
                y: px(6.),
            },
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        }
    }

    pub fn light() -> Self {
        Self::from_palette(color::LIGHT)
    }

    pub fn dark() -> Self {
        Self::from_palette(color::DARK)
    }
}

/// Maps either a modern `0..20` palette index or a legacy `0xRRGGBBAA` hex color to `0..20`.
pub fn color_index_from_stored(raw: u32) -> usize {
    if (raw as usize) < super::color::TAG_COLOR_COUNT {
        return raw as usize;
    }
    match raw {
        0x5d8758ff => 12, // Moss Sage
        0x8fa300ff => 9,  // Olive
        0xc87a28ff => 7,  // Tangerine
        0xb95954ff => 5,  // Coral Red
        0x5377a6ff => 15, // Cobalt Blue
        0x8661a8ff => 18, // Soft Lavender
        _ => 0,           // Adaptive Ink
    }
}
