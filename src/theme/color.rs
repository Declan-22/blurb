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

    // 5 Botanical Speaker Accent groups (Light Iris, June Bud, Seashell Blush, Cerulean Sky, Petal Rose)
    pub speaker_accents: [SpeakerAccent; SPEAKER_ACCENT_COUNT],
}

// ========================================
// LIGHT — "Milky Off-White" (Clean Milk + Venice #8894B7)
// ========================================
pub const LIGHT: Palette = {
    const N1: u32 = 0xF3F2EFff; // sunken (soft milk sidebar)
    const N2: u32 = 0xFAF9F7ff; // canvas (crisp barely-warm milky white)
    const N3: u32 = 0xFDFDFCff; // elevated (clean porcelain)
    const N4: u32 = 0xEFEEEAff; // hover
    const N5: u32 = 0xE7E6E2ff; // active
    const N6: u32 = 0xE8E7E3ff; // border_subtle
    const N7: u32 = 0xDCDBD6ff; // border_color
    const N8: u32 = 0xC7C6C1ff; // border_strong
    const N9: u32 = 0xA6A5A0ff; // text_faint
    const N10: u32 = 0x858480ff; // text_muted
    const N11: u32 = 0x656460ff; // text_secondary
    const N12: u32 = 0x1F1E1Cff; // text_primary

    Palette {
        bg_sunken: N1,
        bg_canvas: N2,
        bg_elevated: N3,
        bg_hover: N4,
        bg_active: N5,
        bg_active_hover: 0xDCDBD6ff, // clean step below N5

        border_subtle: N6,
        border_color: N7,
        border_strong: N8,

        text_primary: N12,
        text_secondary: N11,
        text_muted: N10,
        text_faint: N9,

        accent: 0x8894B7ff,            // #8894B7 Venice app-wide accent
        accent_bg: 0xD4DCF0ff,         // rich dusty Venice fill (Mic bubbles, active pills)
        accent_border: 0xAAB6DCff,     // crisp 1-step Venice border
        accent_text: 0x2C3659ff,       // deep slate-indigo ink on accent_bg
        accent_text_muted: 0x5F6B94ff, // muted Venice text on canvas (timestamps, "Me" header)
        selection: 0x8894B744,         // soft Venice selection highlight

        success: 0x505A42ff,           // Deep Olive
        warning: 0xB88228ff,           // Warm Ochre
        error: 0xA34843ff,             // Earthy Terracotta Red

        shadow: 0x241E1418,
        shadow_subtle: 0x241E140c,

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

        // 11 Deep Editorial Speaker Bubble Color Groups (inspired by Deep Olive, Lavender, Venice, Shine, Cream)
        speaker_accents: [
            // 0: Deep Olive (#505A42)
            SpeakerAccent {
                name: "Deep Olive",
                bg: 0xCFD6C2ff,
                border: 0xB2BC9Fff,
                text: 0x323A28ff,
                text_muted: 0x576347ff,
            },
            // 1: Dusty Lavender (#C8BBD6)
            SpeakerAccent {
                name: "Lavender",
                bg: 0xD8CEE4ff,
                border: 0xBFAFD1ff,
                text: 0x423257ff,
                text_muted: 0x6B5885ff,
            },
            // 2: Terracotta Clay
            SpeakerAccent {
                name: "Terracotta",
                bg: 0xE8CCC2ff,
                border: 0xD4AD9Fff,
                text: 0x662B1Dff,
                text_muted: 0x914F3Eff,
            },
            // 3: Slate Cerulean
            SpeakerAccent {
                name: "Slate Blue",
                bg: 0xC7D9E6ff,
                border: 0xA6C1D4ff,
                text: 0x1F435Eff,
                text_muted: 0x496E8Aff,
            },
            // 4: Shine Ochre (#F5C74D)
            SpeakerAccent {
                name: "Shine Ochre",
                bg: 0xF0DFB4ff,
                border: 0xDEC587ff,
                text: 0x5E4309ff,
                text_muted: 0x8A6A24ff,
            },
            // 5: Dusty Rose
            SpeakerAccent {
                name: "Dusty Rose",
                bg: 0xE8CBD5ff,
                border: 0xD4ACBAff,
                text: 0x63253Bff,
                text_muted: 0x8F4B63ff,
            },
            // 6: Pine Eucalyptus
            SpeakerAccent {
                name: "Eucalyptus",
                bg: 0xC5DCD2ff,
                border: 0xA3C4B6ff,
                text: 0x1D4738ff,
                text_muted: 0x447362ff,
            },
            // 7: Warm Apricot
            SpeakerAccent {
                name: "Apricot",
                bg: 0xEED5BEff,
                border: 0xDBB999ff,
                text: 0x663A14ff,
                text_muted: 0x916136ff,
            },
            // 8: Deep Seafoam
            SpeakerAccent {
                name: "Seafoam",
                bg: 0xC4DBDFff,
                border: 0xA1C3C9ff,
                text: 0x1B464Fff,
                text_muted: 0x44717Aff,
            },
            // 9: Plum Orchid
            SpeakerAccent {
                name: "Plum Orchid",
                bg: 0xE0C8DFff,
                border: 0xCAA7C8ff,
                text: 0x542352ff,
                text_muted: 0x7E487Cff,
            },
            // 10: Moss Sage
            SpeakerAccent {
                name: "Moss Sage",
                bg: 0xD6DEC0ff,
                border: 0xBCC79Dff,
                text: 0x3D4A1Eff,
                text_muted: 0x64753Eff,
            },
        ],
    }
};

// ========================================
// DARK — "Warm Paper Dark" (Venice #8894B7 + Deep Editorial Tones)
// ========================================
pub const DARK: Palette = {
    const N1: u32 = 0x201F1Dff; // sunken
    const N2: u32 = 0x282724ff; // canvas
    const N3: u32 = 0x302F2Bff; // elevated
    const N4: u32 = 0x393733ff; // hover
    const N5: u32 = 0x2B2A27ff; // active
    const N6: u32 = 0x3D3B37ff; // border_subtle
    const N7: u32 = 0x474540ff; // border_color
    const N8: u32 = 0x54514Bff; // border_strong
    const N9: u32 = 0x66635Cff; // text_faint
    const N10: u32 = 0x858178ff; // text_muted
    const N11: u32 = 0xA8A399ff; // text_secondary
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

        accent: 0x8894B7ff,            // #8894B7 Venice app-wide accent
        accent_bg: 0x353D54ff,         // deep rich Venice bubble/pill bg
        accent_border: 0x535F82ff,     // crisp 1-step Venice border
        accent_text: 0xD8E0F8ff,       // luminous pale Venice text on accent_bg
        accent_text_muted: 0x9BA7CCff, // muted Venice text on canvas (timestamps, "Me" header)
        selection: 0x8894B755,         // Venice selection highlight

        success: 0x8FA378ff,
        warning: 0xD9AF5Bff,
        error: 0xD97D77ff,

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

        speaker_accents: [
            // 0: Deep Olive (#505A42)
            SpeakerAccent {
                name: "Deep Olive",
                bg: 0x353D2Cff,
                border: 0x4E5941ff,
                text: 0xDCE6CCff,
                text_muted: 0xA3B38Fff,
            },
            // 1: Dusty Lavender (#C8BBD6)
            SpeakerAccent {
                name: "Lavender",
                bg: 0x3E344Aff,
                border: 0x5B4D6Eff,
                text: 0xE3D7F2ff,
                text_muted: 0xB3A0CCff,
            },
            // 2: Terracotta Clay
            SpeakerAccent {
                name: "Terracotta",
                bg: 0x4A2E26ff,
                border: 0x6B4337ff,
                text: 0xF5D2C6ff,
                text_muted: 0xC79889ff,
            },
            // 3: Slate Cerulean
            SpeakerAccent {
                name: "Slate Blue",
                bg: 0x263A4Aff,
                border: 0x38556Eff,
                text: 0xCCE2F2ff,
                text_muted: 0x8FB2CCff,
            },
            // 4: Shine Ochre (#F5C74D)
            SpeakerAccent {
                name: "Shine Ochre",
                bg: 0x473B20ff,
                border: 0x695730ff,
                text: 0xF7E4B2ff,
                text_muted: 0xC9B277ff,
            },
            // 5: Dusty Rose
            SpeakerAccent {
                name: "Dusty Rose",
                bg: 0x4A2B37ff,
                border: 0x6B3F50ff,
                text: 0xF5CEDCff,
                text_muted: 0xC793A6ff,
            },
            // 6: Pine Eucalyptus
            SpeakerAccent {
                name: "Eucalyptus",
                bg: 0x243D33ff,
                border: 0x365C4Dff,
                text: 0xC8E8DBff,
                text_muted: 0x8CB8A6ff,
            },
            // 7: Warm Apricot
            SpeakerAccent {
                name: "Apricot",
                bg: 0x4A3624ff,
                border: 0x6B4F35ff,
                text: 0xF5DEC4ff,
                text_muted: 0xC7A887ff,
            },
            // 8: Deep Seafoam
            SpeakerAccent {
                name: "Seafoam",
                bg: 0x223B40ff,
                border: 0x335961ff,
                text: 0xC6E5EBff,
                text_muted: 0x8AB4BDff,
            },
            // 9: Plum Orchid
            SpeakerAccent {
                name: "Plum Orchid",
                bg: 0x452B44ff,
                border: 0x664065ff,
                text: 0xEED0EDff,
                text_muted: 0xC295C0ff,
            },
            // 10: Moss Sage
            SpeakerAccent {
                name: "Moss Sage",
                bg: 0x383E24ff,
                border: 0x525C36ff,
                text: 0xE2EBC5ff,
                text_muted: 0xABB888ff,
            },
        ],
    }
};
