// OKLCH warm-paper color system (light + dark), lifted from Peeklet.
// Stored as 0xRRGGBBAA u32 values; convert at the use site with `gpui::rgba(...)`.

pub const TAG_COLOR_COUNT: usize = 20;
pub const SPEAKER_ACCENT_COUNT: usize = 11;

/// Theme-aware accent color group for speaker speech bubbles, badges, and pills.
#[derive(Clone, Copy, Debug)]
pub struct SpeakerAccent {
    pub name: &'static str,
    pub bg: u32,
    pub border: u32,
    pub text: u32,
    pub text_muted: u32,
}

/// Theme-aware color triple for Space/Folder icons & badges.
#[derive(Clone, Copy, Debug)]
pub struct TagColor {
    pub bg: u32,
    pub border: u32,
    pub fg: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    // Surfaces
    pub bg_sunken: u32,
    pub bg_canvas: u32,
    pub bg_elevated: u32,
    pub bg_hover: u32,
    pub bg_active: u32,
    pub bg_active_hover: u32,

    // Borders
    pub border_subtle: u32,
    pub border_color: u32,
    pub border_strong: u32,

    // Text
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_faint: u32,

    // Accent & selection
    pub accent: u32,
    pub on_accent: u32,
    pub accent_bg: u32,
    pub accent_border: u32,
    pub accent_text: u32,
    pub accent_text_muted: u32,
    pub selection: u32,

    // Status
    pub success: u32,
    pub warning: u32,
    pub error: u32,
    pub on_error: u32,
    pub calendar_today: u32,

    // Shadows (semi-transparent black)
    pub shadow: u32,
    pub shadow_subtle: u32,

    // 20 Space/Folder tag colors (2 rows of 10: bg, border, text/icon fg)
    pub tag_colors: [TagColor; TAG_COLOR_COUNT],

    // Dedicated neutral speech bubble color for Unknown speaker
    pub unknown_speaker: SpeakerAccent,

    // 11 Speaker Accent groups for speech bubbles, badges, and pills
    pub speaker_accents: [SpeakerAccent; SPEAKER_ACCENT_COUNT],
}

// ========================================
// LIGHT — "Warm Ivory Paper" (Pure White Elevated + #F8F7F2 Canvas + Cerulean #2F6FA8)
// ========================================
pub const LIGHT: Palette = {
    const N1: u32 = 0xF3F2ECff; // sunken (sidebar & inset surfaces)
    const N2: u32 = 0xF8F7F2ff; // canvas (warm off-white paper)
    const N3: u32 = 0xFFFFFFff; // elevated (pure white cards, modals, bubbles)
    const N4: u32 = 0xF1EFE7ff; // hover (gentle step on canvas)
    const N5: u32 = 0xEBE9E0ff; // active (sidebar hover/active & active states)
    const N6: u32 = 0xEAE8DFff; // border_subtle (decorative dividers only)
    const N7: u32 = 0x848278ff; // border_color (>= 3.0:1 on core surfaces)
    const N8: u32 = 0x727067ff; // border_strong (>= 3.0:1 on core surfaces & off-toggle track)
    const N9: u32 = 0x6A6860ff; // text_faint (>= 4.5:1 on core surfaces)
    const N10: u32 = 0x605E56ff; // text_muted (>= 4.5:1 on core surfaces)
    const N11: u32 = 0x525049ff; // text_secondary (>= 4.5:1 on core surfaces)
    const N12: u32 = 0x1E1D19ff; // text_primary

    Palette {
        bg_sunken: N1,
        bg_canvas: N2,
        bg_elevated: N3,
        bg_hover: N4,
        bg_active: N5,
        bg_active_hover: 0xE2E0D6ff, // clean step below N5

        border_subtle: N6,
        border_color: N7,
        border_strong: N8,

        text_primary: N12,
        text_secondary: N11,
        text_muted: N10,
        text_faint: N9,

        accent: 0x2F6FA8ff,            // #2F6FA8 Cerulean app-wide accent (5.30:1 with #FFFFFF)
        on_accent: 0xFFFFFFff,         // crisp white ink on solid accent fills
        accent_bg: 0xD5E6F6ff,         // soft cerulean fill (Mic bubbles, active pills)
        accent_border: 0x5384B2ff,     // crisp cerulean border (>= 3.0:1 on surfaces & accent_bg)
        accent_text: 0x1F466Eff,       // deep navy-cerulean ink on accent_bg
        accent_text_muted: 0x30679Eff, // muted cerulean text on canvas & accent_bg (>= 4.5:1)
        selection: 0x2F6FA870,         // cerulean selection highlight (~44% opacity)

        success: 0x505A42ff,           // Deep Olive
        warning: 0x8A5E14ff,           // Warm Ochre (>= 4.68:1 across surfaces)
        error: 0xA34843ff,             // Earthy Terracotta Red (5.89:1 with #FFFFFF)
        on_error: 0xFFFFFFff,          // crisp white ink on solid error fills
        calendar_today: 0xCC191Fff,    // high-contrast crimson for today highlight (>= 4.63:1)

        shadow: 0x241E1418,
        shadow_subtle: 0x241E140c,

        tag_colors: [
            // Row 1 (0..10): Neutrals & Warm
            // 0: Adaptive Ink (text_secondary)
            TagColor { bg: 0xeae9e5ff, border: 0xdeddd8ff, fg: 0x686764ff },
            // 1: Brown (#53443D)
            TagColor { bg: 0xede7e4ff, border: 0xe0d6d1ff, fg: 0x53443dff },
            // 2: Cream (warm khaki ink)
            TagColor { bg: 0xf2f0e6ff, border: 0xe5e1d1ff, fg: 0x726c55ff },
            // 3: Berry (#700B30)
            TagColor { bg: 0xf5e2e9ff, border: 0xe8cdd7ff, fg: 0x700b30ff },
            // 4: Wine (#930400)
            TagColor { bg: 0xf7e3e2ff, border: 0xebceccff, fg: 0x930400ff },
            // 5: Coral Red
            TagColor { bg: 0xfbe7e8ff, border: 0xf2d3d5ff, fg: 0xbe3847ff },
            // 6: Peach / Terracotta
            TagColor { bg: 0xfceee8ff, border: 0xf3ddd4ff, fg: 0xa05941ff },
            // 7: Tangerine
            TagColor { bg: 0xfcece0ff, border: 0xf4dbc8ff, fg: 0xac5100ff },
            // 8: Yellow / Ochre
            TagColor { bg: 0xfdf5ddff, border: 0xf3e6beff, fg: 0x886900ff },
            // 9: Olive
            TagColor { bg: 0xf3f5e4ff, border: 0xe4e8ccff, fg: 0x69731bff },
            // Row 2 (10..20): Greens, Blues & Purples
            // 10: Pistachio
            TagColor { bg: 0xf0f6e8ff, border: 0xdfebd2ff, fg: 0x5e743fff },
            // 11: Leaf Green
            TagColor { bg: 0xebf4e4ff, border: 0xd8e8ccff, fg: 0x4a791bff },
            // 12: Moss Sage
            TagColor { bg: 0xe6f1edff, border: 0xd1e3ddff, fg: 0x437463ff },
            // 13: Teal
            TagColor { bg: 0xe3f0f3ff, border: 0xcde2e7ff, fg: 0x297383ff },
            // 14: Light Blue
            TagColor { bg: 0xeaf3f9ff, border: 0xd6e6f2ff, fg: 0x48728cff },
            // 15: Cobalt Blue
            TagColor { bg: 0xe5eef8ff, border: 0xd0e0f1ff, fg: 0x3d6ca6ff },
            // 16: Navy (#4D6080)
            TagColor { bg: 0xe7ebf2ff, border: 0xd4dbe6ff, fg: 0x4d6080ff },
            // 17: Cornflower
            TagColor { bg: 0xecedf5ff, border: 0xdcddeaff, fg: 0x5e6a8bff },
            // 18: Soft Lavender
            TagColor { bg: 0xf1ebf7ff, border: 0xe2d8ecff, fg: 0x7e5c9bff },
            // 19: Pink
            TagColor { bg: 0xf9ebf4ff, border: 0xefd7e6ff, fg: 0x9f4f86ff },
        ],

        unknown_speaker: SpeakerAccent {
            name: "Unknown speaker",
            bg: 0xEFEDE6ff,
            border: 0x88867Fff,
            text: 0x41403Cff,
            text_muted: 0x6C6A66ff,
        },

        // 11 Airy Pastel + Calibrated Border + High-Contrast Header Speaker Bubble Color Groups
        speaker_accents: [
            // 0: Olive Green
            SpeakerAccent {
                name: "Olive Green",
                bg: 0xE4E7D1ff,
                border: 0x7E845Eff,
                text: 0x626847ff,
                text_muted: 0x5C6C00ff,
            },
            // 1: Lavender
            SpeakerAccent {
                name: "Lavender",
                bg: 0xE8E1F0ff,
                border: 0x877B95ff,
                text: 0x6E5D84ff,
                text_muted: 0x7753A4ff,
            },
            // 2: Terracotta
            SpeakerAccent {
                name: "Terracotta",
                bg: 0xF0E0DAff,
                border: 0x947A70ff,
                text: 0x845A4Eff,
                text_muted: 0xAA4422ff,
            },
            // 3: Slate Blue
            SpeakerAccent {
                name: "Slate Blue",
                bg: 0xDCE7F0ff,
                border: 0x708395ff,
                text: 0x4E6880ff,
                text_muted: 0x27699Fff,
            },
            // 4: Shine Ochre
            SpeakerAccent {
                name: "Shine Ochre",
                bg: 0xF2EBD3ff,
                border: 0x91845Bff,
                text: 0x7A663Dff,
                text_muted: 0x896200ff,
            },
            // 5: Dusty Rose
            SpeakerAccent {
                name: "Dusty Rose",
                bg: 0xF0DFE6ff,
                border: 0x947884ff,
                text: 0x855668ff,
                text_muted: 0xAB3B67ff,
            },
            // 6: Eucalyptus
            SpeakerAccent {
                name: "Eucalyptus",
                bg: 0xDAEBE4ff,
                border: 0x6B887Dff,
                text: 0x466E5Fff,
                text_muted: 0x007554ff,
            },
            // 7: Apricot
            SpeakerAccent {
                name: "Apricot",
                bg: 0xF2E5D7ff,
                border: 0x957E67ff,
                text: 0x825F43ff,
                text_muted: 0x9E5200ff,
            },
            // 8: Seafoam
            SpeakerAccent {
                name: "Seafoam",
                bg: 0xDAEAEDff,
                border: 0x6B878Cff,
                text: 0x466C74ff,
                text_muted: 0x007183ff,
            },
            // 9: Plum Orchid
            SpeakerAccent {
                name: "Plum Orchid",
                bg: 0xEDE0ECff,
                border: 0x90788Fff,
                text: 0x7D577Cff,
                text_muted: 0x984396ff,
            },
            // 10: Moss Sage
            SpeakerAccent {
                name: "Moss Sage",
                bg: 0xE0EAD8ff,
                border: 0x748866ff,
                text: 0x536E43ff,
                text_muted: 0x397402ff,
            },
        ],
    }
};

// ========================================
// DARK — "Warm Paper Dark" (Cerulean #68A8E4 + Deep Editorial Tones)
// ========================================
pub const DARK: Palette = {
    const N1: u32 = 0x201F1Dff; // sunken
    const N2: u32 = 0x282724ff; // canvas
    const N3: u32 = 0x302F2Bff; // elevated
    const N4: u32 = 0x393733ff; // hover
    const N5: u32 = 0x2B2A27ff; // active
    const N6: u32 = 0x3D3B37ff; // border_subtle (decorative dividers only)
    const N7: u32 = 0x848179ff; // border_color (>= 3.0:1 on core surfaces)
    const N8: u32 = 0x949188ff; // border_strong (>= 3.0:1 on core surfaces & off-toggle track)
    const N9: u32 = 0xA4A097ff; // text_faint (>= 4.5:1 on core surfaces)
    const N10: u32 = 0xB0ACA3ff; // text_muted (>= 4.5:1 on core surfaces)
    const N11: u32 = 0xC4BFB5ff; // text_secondary (>= 4.5:1 on core surfaces)
    const N12: u32 = 0xE8E3D9ff; // text_primary (warm cream ink)

    Palette {
        bg_sunken: N1,
        bg_canvas: N2,
        bg_elevated: N3,
        bg_hover: N4,
        bg_active: N5,
        bg_active_hover: 0x3A3834ff,

        border_subtle: N6,
        border_color: N7,
        border_strong: N8,

        text_primary: N12,
        text_secondary: N11,
        text_muted: N10,
        text_faint: N9,

        accent: 0x68A8E4ff,            // #68A8E4 Luminous Cerulean accent (6.99:1 with #14191F)
        on_accent: 0x14191Fff,         // deep slate ink on solid accent fills & toggle knobs
        accent_bg: 0x22384Eff,         // deep rich cerulean bubble/pill bg
        accent_border: 0x5886B4ff,     // crisp cerulean border (>= 3.0:1 on surfaces & accent_bg)
        accent_text: 0xD6E8FAff,       // luminous pale cerulean text on accent_bg
        accent_text_muted: 0x7EB4E6ff, // muted cerulean text on canvas (timestamps, "Me" header)
        selection: 0x68A8E480,         // cerulean selection highlight (~50% opacity)

        success: 0x93A77Bff,
        warning: 0xD9AF5Bff,
        error: 0xE38B85ff,             // #E38B85 Luminous Terracotta Red (7.14:1 with #241110)
        on_error: 0x241110ff,          // deep espresso ink on solid error fills
        calendar_today: 0xF87171ff,    // #F87171 luminous coral-red (4.84:1 on bg_elevated)

        shadow: 0x00000048,
        shadow_subtle: 0x00000028,

        tag_colors: [
            // Row 1 (0..10): Neutrals & Warm
            // 0: Adaptive Ink (light off-white in dark mode)
            TagColor { bg: 0x30302eff, border: 0x3d3d3aff, fg: 0xd4d3cfff },
            // 1: Brown (warmer cocoa in dark mode)
            TagColor { bg: 0x332a26ff, border: 0x423732ff, fg: 0xb89a8bff },
            // 2: Cream (#EBEFE0)
            TagColor { bg: 0x34352eff, border: 0x43443bff, fg: 0xebefe0ff },
            // 3: Berry
            TagColor { bg: 0x361e28ff, border: 0x472835ff, fg: 0xe47399ff },
            // 4: Wine
            TagColor { bg: 0x381f1eff, border: 0x4a2a28ff, fg: 0xf07068ff },
            // 5: Coral Red
            TagColor { bg: 0x3a2124ff, border: 0x4c2c30ff, fg: 0xf07b84ff },
            // 6: Peach / Terracotta
            TagColor { bg: 0x3a2922ff, border: 0x4c362dff, fg: 0xf0ad96ff },
            // 7: Tangerine
            TagColor { bg: 0x3a271aff, border: 0x4c3422ff, fg: 0xee9452ff },
            // 8: Yellow
            TagColor { bg: 0x38301aff, border: 0x4a3f22ff, fg: 0xf5ce67ff },
            // 9: Olive
            TagColor { bg: 0x2e311dff, border: 0x3d4127ff, fg: 0xc2ce7eff },
            // Row 2 (10..20): Greens, Blues & Purples
            // 10: Pistachio
            TagColor { bg: 0x293221ff, border: 0x37432cff, fg: 0xc5dea8ff },
            // 11: Leaf Green
            TagColor { bg: 0x24321cff, border: 0x304325ff, fg: 0x9cce76ff },
            // 12: Moss Sage
            TagColor { bg: 0x1e302aff, border: 0x294038ff, fg: 0x82b5a2ff },
            // 13: Teal
            TagColor { bg: 0x1b2e33ff, border: 0x253e45ff, fg: 0x69b0c0ff },
            // 14: Light Blue
            TagColor { bg: 0x1f2e38ff, border: 0x2b3f4dff, fg: 0xa9d2ecff },
            // 15: Cobalt Blue
            TagColor { bg: 0x1e2a39ff, border: 0x29394dff, fg: 0x73a2daff },
            // 16: Navy
            TagColor { bg: 0x212733ff, border: 0x2e3647ff, fg: 0x8199c0ff },
            // 17: Cornflower
            TagColor { bg: 0x262936ff, border: 0x343849ff, fg: 0xa2aecfff },
            // 18: Soft Lavender
            TagColor { bg: 0x2d2436ff, border: 0x3d3149ff, fg: 0xba9ad6ff },
            // 19: Pink
            TagColor { bg: 0x362230ff, border: 0x482e40ff, fg: 0xe89dcfff },
        ],

        unknown_speaker: SpeakerAccent {
            name: "Unknown speaker",
            bg: 0x363636ff,
            border: 0x82817Eff,
            text: 0xD6D5D2ff,
            text_muted: 0xA3A098ff,
        },

        // 11 Deep Tinted + Calibrated Border + Luminous Header Speaker Bubble Color Groups
        speaker_accents: [
            // 0: Olive Green
            SpeakerAccent {
                name: "Olive Green",
                bg: 0x393D25ff,
                border: 0x838B65ff,
                text: 0xC8CBB0ff,
                text_muted: 0x9AB043ff,
            },
            // 1: Lavender
            SpeakerAccent {
                name: "Lavender",
                bg: 0x362E42ff,
                border: 0x837796ff,
                text: 0xCBC2D9ff,
                text_muted: 0xAE8ADFff,
            },
            // 2: Terracotta
            SpeakerAccent {
                name: "Terracotta",
                bg: 0x422C25ff,
                border: 0x977469ff,
                text: 0xDBC2BAff,
                text_muted: 0xE87C59ff,
            },
            // 3: Slate Blue
            SpeakerAccent {
                name: "Slate Blue",
                bg: 0x243442ff,
                border: 0x688096ff,
                text: 0xBACCDbff,
                text_muted: 0x5FA1DAff,
            },
            // 4: Shine Ochre
            SpeakerAccent {
                name: "Shine Ochre",
                bg: 0x403720ff,
                border: 0x8F8262ff,
                text: 0xD9CEB0ff,
                text_muted: 0xCE9929ff,
            },
            // 5: Dusty Rose
            SpeakerAccent {
                name: "Dusty Rose",
                bg: 0x422833ff,
                border: 0x97707Eff,
                text: 0xDBC0CAff,
                text_muted: 0xE8729Bff,
            },
            // 6: Eucalyptus
            SpeakerAccent {
                name: "Eucalyptus",
                bg: 0x223B32ff,
                border: 0x64897Aff,
                text: 0xB8D6CAff,
                text_muted: 0x4FB28Cff,
            },
            // 7: Apricot
            SpeakerAccent {
                name: "Apricot",
                bg: 0x423223ff,
                border: 0x937C65ff,
                text: 0xDBC9B8ff,
                text_muted: 0xE2893Fff,
            },
            // 8: Seafoam
            SpeakerAccent {
                name: "Seafoam",
                bg: 0x22383Dff,
                border: 0x64858Cff,
                text: 0xB8D2D6ff,
                text_muted: 0x4DABBEff,
            },
            // 9: Plum Orchid
            SpeakerAccent {
                name: "Plum Orchid",
                bg: 0x3D283Cff,
                border: 0x90708Fff,
                text: 0xD6C0D5ff,
                text_muted: 0xD177CCff,
            },
            // 10: Moss Sage
            SpeakerAccent {
                name: "Moss Sage",
                bg: 0x2D3D24ff,
                border: 0x728C64ff,
                text: 0xC2D4B8ff,
                text_muted: 0x74B350ff,
            },
        ],
    }
};

#[cfg(test)]
mod contrast_tests {
    use super::{DARK, LIGHT, Palette};

    const TEXT_MIN: f64 = 4.5;
    const UI_MIN: f64 = 3.0;

    fn linearize_channel(channel: u8) -> f64 {
        let s = f64::from(channel) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(rgba: u32) -> f64 {
        let r = ((rgba >> 24) & 0xFF) as u8;
        let g = ((rgba >> 16) & 0xFF) as u8;
        let b = ((rgba >> 8) & 0xFF) as u8;
        0.2126 * linearize_channel(r)
            + 0.7152 * linearize_channel(g)
            + 0.0722 * linearize_channel(b)
    }

    fn contrast_ratio(fg: u32, bg: u32) -> f64 {
        let l1 = relative_luminance(fg);
        let l2 = relative_luminance(bg);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn check_pair(
        failures: &mut Vec<String>,
        theme: &str,
        label: &str,
        fg: u32,
        bg: u32,
        min_ratio: f64,
    ) {
        let ratio = contrast_ratio(fg, bg);
        if ratio < min_ratio {
            failures.push(format!(
                "[{theme}] {label}: #{:06X} on #{:06X} = {ratio:.2}:1 (required >= {min_ratio:.1}:1)",
                fg >> 8,
                bg >> 8,
            ));
        }
    }

    fn audit_palette(theme: &str, p: &Palette) {
        let mut failures = Vec::new();
        let core_surfaces = [
            ("bg_sunken", p.bg_sunken),
            ("bg_canvas", p.bg_canvas),
            ("bg_elevated", p.bg_elevated),
            ("bg_hover", p.bg_hover),
            ("bg_active", p.bg_active),
        ];

        // 1. Neutral text hierarchy on all five core surfaces (WCAG 2.2 SC 1.4.3 / G18: >= 4.5:1)
        let neutral_texts = [
            ("text_primary", p.text_primary),
            ("text_secondary", p.text_secondary),
            ("text_muted", p.text_muted),
            ("text_faint", p.text_faint),
        ];
        for (text_name, text_col) in neutral_texts {
            for (surf_name, surf_col) in core_surfaces {
                check_pair(
                    &mut failures,
                    theme,
                    &format!("{text_name} on {surf_name}"),
                    text_col,
                    surf_col,
                    TEXT_MIN,
                );
            }
        }

        // 2. Semantic accent, button, status, and calendar_today text pairs (>= 4.5:1)
        check_pair(&mut failures, theme, "on_accent on accent", p.on_accent, p.accent, TEXT_MIN);
        check_pair(&mut failures, theme, "on_error on error", p.on_error, p.error, TEXT_MIN);
        check_pair(&mut failures, theme, "accent_text on accent_bg", p.accent_text, p.accent_bg, TEXT_MIN);
        check_pair(&mut failures, theme, "accent_text_muted on accent_bg", p.accent_text_muted, p.accent_bg, TEXT_MIN);
        check_pair(&mut failures, theme, "calendar_today on bg_elevated", p.calendar_today, p.bg_elevated, TEXT_MIN);
        check_pair(&mut failures, theme, "calendar_today on bg_canvas", p.calendar_today, p.bg_canvas, TEXT_MIN);
        check_pair(&mut failures, theme, "calendar_today on bg_sunken", p.calendar_today, p.bg_sunken, TEXT_MIN);

        for (surf_name, surf_col) in core_surfaces {
            for (name, col) in [
                ("accent_text", p.accent_text),
                ("accent_text_muted", p.accent_text_muted),
                ("success", p.success),
                ("warning", p.warning),
                ("error", p.error),
            ] {
                check_pair(
                    &mut failures,
                    theme,
                    &format!("{name} on {surf_name}"),
                    col,
                    surf_col,
                    TEXT_MIN,
                );
            }
        }

        // 3. Interactive UI borders, focus accents, and toggle tracks (WCAG 2.2 SC 1.4.11 / G195: >= 3.0:1)
        for (surf_name, surf_col) in core_surfaces {
            for (name, col) in [
                ("border_color", p.border_color),
                ("border_strong", p.border_strong),
                ("accent_border", p.accent_border),
                ("accent (focus/fill)", p.accent),
            ] {
                check_pair(
                    &mut failures,
                    theme,
                    &format!("{name} on {surf_name}"),
                    col,
                    surf_col,
                    UI_MIN,
                );
            }
        }
        check_pair(&mut failures, theme, "accent_border on accent_bg", p.accent_border, p.accent_bg, UI_MIN);
        check_pair(&mut failures, theme, "toggle knob (on_accent) on accent track", p.on_accent, p.accent, UI_MIN);
        check_pair(&mut failures, theme, "toggle knob (on_accent) on border_strong off-track", p.on_accent, p.border_strong, UI_MIN);

        // 4. Tag colors: fg on tag bg and core surfaces (>= 4.5:1 text & >= 3.0:1 icon)
        for (idx, tag) in p.tag_colors.iter().enumerate() {
            check_pair(&mut failures, theme, &format!("tag_colors[{idx}].fg on bg"), tag.fg, tag.bg, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("tag_colors[{idx}].fg on bg_canvas"), tag.fg, p.bg_canvas, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("tag_colors[{idx}].fg on bg_elevated"), tag.fg, p.bg_elevated, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("tag_colors[{idx}].fg on bg_sunken"), tag.fg, p.bg_sunken, TEXT_MIN);
        }

        // 5. Unknown speaker and all 11 speaker accents: text/text_muted >= 4.5:1, border >= 3.0:1
        let speakers = std::iter::once(&p.unknown_speaker).chain(p.speaker_accents.iter());
        for sp in speakers {
            let name = sp.name;
            check_pair(&mut failures, theme, &format!("speaker({name}).text on bg"), sp.text, sp.bg, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("speaker({name}).text_muted on bg"), sp.text_muted, sp.bg, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("speaker({name}).text_muted on bg_canvas"), sp.text_muted, p.bg_canvas, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("speaker({name}).text_muted on bg_elevated"), sp.text_muted, p.bg_elevated, TEXT_MIN);
            check_pair(&mut failures, theme, &format!("speaker({name}).border on bg"), sp.border, sp.bg, UI_MIN);
            check_pair(&mut failures, theme, &format!("speaker({name}).border on bg_canvas"), sp.border, p.bg_canvas, UI_MIN);
            check_pair(&mut failures, theme, &format!("speaker({name}).border on bg_elevated"), sp.border, p.bg_elevated, UI_MIN);
        }

        assert!(
            failures.is_empty(),
            "WCAG 2.2 contrast audit failed for {theme} ({} failures):\n{}",
            failures.len(),
            failures.join("\n"),
        );
    }

    #[test]
    fn light_palette_meets_wcag_aa_contrast() {
        audit_palette("LIGHT", &LIGHT);
    }

    #[test]
    fn dark_palette_meets_wcag_aa_contrast() {
        audit_palette("DARK", &DARK);
    }
}
