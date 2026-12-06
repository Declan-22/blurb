// OKLCH warm-paper color system (light + dark), lifted from Peeklet.
// Stored as 0xRRGGBBAA u32 values; convert at the use site with `gpui::rgba(...)`.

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
    pub selection: u32,

    // Status
    pub success: u32,
    pub warning: u32,
    pub error: u32,

    // Shadows (semi-transparent black)
    pub shadow: u32,
    pub shadow_subtle: u32,

    // 10 Space/Folder tag colors (bg, border, text/icon fg)
    pub tag_colors: [TagColor; 10],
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

        accent: 0xb8cb00ff,    // #B8CB00 light mode chartreuse accent
        selection: 0xb8cb0099, // #B8CB00 highlighter selection

        success: 0x5d8758ff,
        warning: 0xb58531ff,
        error: 0xb95954ff,

        shadow: 0x00000014,
        shadow_subtle: 0x0000000a,

        tag_colors: [
            // 0: Neutral Gray
            TagColor { bg: 0xe8e7e3ff, border: 0xd0cfcaff, fg: 0x5c5b57ff },
            // 1: Coral Red
            TagColor { bg: 0xfbe6e4ff, border: 0xf0bfbaff, fg: 0xc4433cff },
            // 2: Warm Orange
            TagColor { bg: 0xfcece0ff, border: 0xf2cbaeff, fg: 0xc86419ff },
            // 3: Amber Gold
            TagColor { bg: 0xfaf2dbff, border: 0xebd79eff, fg: 0xa67a14ff },
            // 4: Chartreuse Lime
            TagColor { bg: 0xf0f4d8ff, border: 0xd5df95ff, fg: 0x718200ff },
            // 5: Sage Green
            TagColor { bg: 0xe4f2e5ff, border: 0xb8dabaff, fg: 0x3b7a44ff },
            // 6: Teal Cyan
            TagColor { bg: 0xe0f2f2ff, border: 0xadd8d8ff, fg: 0x26797cff },
            // 7: Steel Blue
            TagColor { bg: 0xe3eefaff, border: 0xb6d1f0ff, fg: 0x2f6cb8ff },
            // 8: Soft Violet
            TagColor { bg: 0xeee8faff, border: 0xd0c1f0ff, fg: 0x6f48b8ff },
            // 9: Rose Pink
            TagColor { bg: 0xfae6f0ff, border: 0xecbadaff, fg: 0xb83d7aff },
        ],
    }
};

// ========================================
// DARK — "Warm Paper Dark"
// ========================================
pub const DARK: Palette = {
    const N1: u32 = 0x161512ff; // sunken
    const N2: u32 = 0x1c1c19ff; // canvas
    const N3: u32 = 0x232320ff; // elevated
    const N4: u32 = 0x2b2a27ff; // hover
    const N5: u32 = 0x343330ff; // active
    const N6: u32 = 0x2c2b29ff; // border_subtle
    const N7: u32 = 0x393834ff; // border_color
    const N8: u32 = 0x4d4c47ff; // border_strong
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
        bg_active_hover: 0x474642ff, // clearly brighter warm step above N5 in dark mode

        border_subtle: N6,
        border_color: N7,
        border_strong: N8,

        text_primary: N12,
        text_secondary: N11,
        text_muted: N10,
        text_faint: N9,

        accent: 0xd3e500ff,    // #D3E500 dark mode chartreuse accent
        selection: 0xd3e50044, // #D3E500 highlighter selection on dark canvas

        success: 0x86b281ff,
        warning: 0xd7a85bff,
        error: 0xdf7f78ff,

        shadow: 0x00000048,
        shadow_subtle: 0x00000028,

        tag_colors: [
            // 0: Neutral Gray
            TagColor { bg: 0x2e2d2aff, border: 0x45443fff, fg: 0xb4b3aeff },
            // 1: Coral Red
            TagColor { bg: 0x38201eff, border: 0x5e312eff, fg: 0xeb7870ff },
            // 2: Warm Orange
            TagColor { bg: 0x382618ff, border: 0x613f24ff, fg: 0xee964bff },
            // 3: Amber Gold
            TagColor { bg: 0x362d18ff, border: 0x5c4c24ff, fg: 0xe2ba58ff },
            // 4: Chartreuse Lime
            TagColor { bg: 0x2c3018ff, border: 0x4c5424ff, fg: 0xc2d63dff },
            // 5: Sage Green
            TagColor { bg: 0x1e3021ff, border: 0x305236ff, fg: 0x6ec27aff },
            // 6: Teal Cyan
            TagColor { bg: 0x1a2f30ff, border: 0x2b5052ff, fg: 0x5cc2c6ff },
            // 7: Steel Blue
            TagColor { bg: 0x1d2a3bff, border: 0x2e4866ff, fg: 0x6da8f0ff },
            // 8: Soft Violet
            TagColor { bg: 0x2a223bff, border: 0x483866ff, fg: 0xae8cf0ff },
            // 9: Rose Pink
            TagColor { bg: 0x38202eff, border: 0x5e314bff, fg: 0xe87ab0ff },
        ],
    }
};
