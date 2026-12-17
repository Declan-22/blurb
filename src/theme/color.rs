// OKLCH warm-paper color system (light + dark), lifted from Peeklet.
// Stored as 0xRRGGBBAA u32 values; convert at the use site with `gpui::rgba(...)`.

pub const TAG_COLOR_COUNT: usize = 20;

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
    pub accent_bg: u32,
    pub accent_border: u32,
    pub accent_text: u32,
    pub accent_text_muted: u32,
    pub selection: u32,

    // Status
    pub success: u32,
    pub warning: u32,
    pub error: u32,

    // Shadows (semi-transparent black)
    pub shadow: u32,
    pub shadow_subtle: u32,

    // 20 Space/Folder tag colors (2 rows of 10: bg, border, text/icon fg)
    pub tag_colors: [TagColor; TAG_COLOR_COUNT],
}

// ========================================
// LIGHT — "Warm Paper Light"
// ========================================
pub const LIGHT: Palette = {
    const N1: u32 = 0xf2f2efff; // sunken
    const N2: u32 = 0xf9f8f6ff; // canvas
    const N3: u32 = 0xfdfdfcff; // elevated
    const N4: u32 = 0xeeede9ff; // hover
    const N5: u32 = 0xe5e4e0ff; // active
    const N6: u32 = 0xe6e5e1ff; // border_subtle
    const N7: u32 = 0xdad9d5ff; // border_color
    const N8: u32 = 0xc4c2bdff; // border_strong
    const N9: u32 = 0xa6a5a0ff; // text_faint
    const N10: u32 = 0x868581ff; // text_muted
    const N11: u32 = 0x686764ff; // text_secondary
    const N12: u32 = 0x201f1cff; // text_primary

    Palette {
        bg_sunken: N1,
        bg_canvas: N2,
        bg_elevated: N3,
        bg_hover: N4,
        bg_active: N5,
        bg_active_hover: 0xd4d3ceff, // clearly darker warm step below N5 in light mode

        border_subtle: N6,
        border_color: N7,
        border_strong: N8,

        text_primary: N12,
        text_secondary: N11,
        text_muted: N10,
        text_faint: N9,

        accent: 0xFCEB53ff,            // #fceb53 warm yellow accent
        accent_bg: 0xFFF6B0ff,         // bright sunny yellow bubble/button bg (no opacity)
        accent_border: 0xEDE085ff,     // subtle 1-step border around accent_bg
        accent_text: 0xA38200ff,       // saturated golden-yellow text on accent_bg
        accent_text_muted: 0xCBB038ff, // softer golden-yellow text on bg_canvas (timestamps, etc.)
        selection: 0xFCEB5388,         // yellow highlighter selection

        success: 0x5d8758ff,
        warning: 0xb58531ff,
        error: 0xb95954ff,

        shadow: 0x00000014,
        shadow_subtle: 0x0000000a,

        tag_colors: [
            // Row 1 (0..10): Neutrals & Warm
            // 0: Adaptive Ink (text_secondary)
            TagColor { bg: 0xeae9e5ff, border: 0xdeddd8ff, fg: 0x686764ff },
            // 1: Brown (#53443D)
            TagColor { bg: 0xede7e4ff, border: 0xe0d6d1ff, fg: 0x53443dff },
            // 2: Cream (inspired by #EBEFE0)
            TagColor { bg: 0xf2f0e6ff, border: 0xe5e1d1ff, fg: 0xc8c1a8ff },
            // 3: Berry (#700B30)
            TagColor { bg: 0xf5e2e9ff, border: 0xe8cdd7ff, fg: 0x700b30ff },
            // 4: Wine (#930400)
            TagColor { bg: 0xf7e3e2ff, border: 0xebceccff, fg: 0x930400ff },
            // 5: Coral Red
            TagColor { bg: 0xfbe7e8ff, border: 0xf2d3d5ff, fg: 0xe05862ff },
            // 6: Peach / Terracotta
            TagColor { bg: 0xfceee8ff, border: 0xf3ddd4ff, fg: 0xe5987eff },
            // 7: Tangerine (#E3792F)
            TagColor { bg: 0xfcece0ff, border: 0xf4dbc8ff, fg: 0xe3792fff },
            // 8: Yellow (#F5C74D)
            TagColor { bg: 0xfdf5ddff, border: 0xf3e6beff, fg: 0xf5c74dff },
            // 9: Olive (#B0BC68)
            TagColor { bg: 0xf3f5e4ff, border: 0xe4e8ccff, fg: 0xb0bc68ff },
            // Row 2 (10..20): Greens, Blues & Purples
            // 10: Pistachio (#B9D399)
            TagColor { bg: 0xf0f6e8ff, border: 0xdfebd2ff, fg: 0xb9d399ff },
            // 11: Leaf Green (#89BC62)
            TagColor { bg: 0xebf4e4ff, border: 0xd8e8ccff, fg: 0x89bc62ff },
            // 12: Moss Sage (#6A9C89)
            TagColor { bg: 0xe6f1edff, border: 0xd1e3ddff, fg: 0x6a9c89ff },
            // 13: Teal
            TagColor { bg: 0xe3f0f3ff, border: 0xcde2e7ff, fg: 0x4b93a3ff },
            // 14: Light Blue (#98C5E2)
            TagColor { bg: 0xeaf3f9ff, border: 0xd6e6f2ff, fg: 0x98c5e2ff },
            // 15: Cobalt Blue
            TagColor { bg: 0xe5eef8ff, border: 0xd0e0f1ff, fg: 0x5282bdff },
            // 16: Navy (#4D6080)
            TagColor { bg: 0xe7ebf2ff, border: 0xd4dbe6ff, fg: 0x4d6080ff },
            // 17: Cornflower (#8894B7)
            TagColor { bg: 0xecedf5ff, border: 0xdcddeaff, fg: 0x8894b7ff },
            // 18: Soft Lavender
            TagColor { bg: 0xf1ebf7ff, border: 0xe2d8ecff, fg: 0xa682c4ff },
            // 19: Pink (#DD88C1)
            TagColor { bg: 0xf9ebf4ff, border: 0xefd7e6ff, fg: 0xdd88c1ff },
        ],
    }
};

// ========================================
// DARK — "Warm Paper Dark"
// ========================================
pub const DARK: Palette = {
    const N1: u32 = 0x212121ff; // sunken
    const N2: u32 = 0x292929ff; // canvas
    const N3: u32 = 0x2F2F2Fff; // elevated
    const N4: u32 = 0x373737ff; // hover
    const N5: u32 = 0x2A2A2Aff; // active
    const N6: u32 = 0x3D3D3Cff; // border_subtle
    const N7: u32 = 0x454544ff; // border_color
    const N8: u32 = 0x4C4C4Bff; // border_strong
    const N9: u32 = 0x605f5bff; // text_faint
    const N10: u32 = 0x7d7c78ff; // text_muted
    const N11: u32 = 0x9e9d99ff; // text_secondary
    const N12: u32 = 0xe2e1ddff; // text_primary

    Palette {
        bg_sunken: N1,
        bg_canvas: N2,
        bg_elevated: N3,
        bg_hover: N4,
        bg_active: N5,
        bg_active_hover: 0x373737ff, // clearly brighter warm step above N5 in dark mode

        border_subtle: N6,
        border_color: N7,
        border_strong: N8,

        text_primary: N12,
        text_secondary: N11,
        text_muted: N10,
        text_faint: N9,

        accent: 0xFCEB53ff,            // #fceb53 warm yellow accent
        accent_bg: 0x5E541Eff,         // brighter saturated warm yellow bubble bg on dark canvas
        accent_border: 0x786B27ff,     // subtle 1-step border around accent_bg on dark canvas
        accent_text: 0xFFF176ff,       // brighter luminous yellow text on accent_bg
        accent_text_muted: 0xB8A846ff, // mid-tone warm yellow text on bg_canvas (timestamps, etc.)
        selection: 0xFCEB5355,         // dark-mode yellow highlighter selection

        success: 0x86b281ff,
        warning: 0xd7a85bff,
        error: 0xdf7f78ff,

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
            TagColor { bg: 0x361e28ff, border: 0x472835ff, fg: 0xc95b82ff },
            // 4: Wine
            TagColor { bg: 0x381f1eff, border: 0x4a2a28ff, fg: 0xd95b55ff },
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
            TagColor { bg: 0x212733ff, border: 0x2e3647ff, fg: 0x7a91b8ff },
            // 17: Cornflower
            TagColor { bg: 0x262936ff, border: 0x343849ff, fg: 0xa2aecfff },
            // 18: Soft Lavender
            TagColor { bg: 0x2d2436ff, border: 0x3d3149ff, fg: 0xba9ad6ff },
            // 19: Pink
            TagColor { bg: 0x362230ff, border: 0x482e40ff, fg: 0xe89dcfff },
        ],
    }
};
