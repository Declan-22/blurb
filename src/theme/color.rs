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

    // Dedicated neutral speech bubble color for Unknown speaker
    pub unknown_speaker: SpeakerAccent,

    // 11 Speaker Accent groups for speech bubbles, badges, and pills
    pub speaker_accents: [SpeakerAccent; SPEAKER_ACCENT_COUNT],
}

// ========================================
// LIGHT — "Warm Ivory Paper" (Pure White Elevated + #F8F7F2 Canvas + Cerulean #5798D7)
// ========================================
pub const LIGHT: Palette = {
    const N1: u32 = 0xF3F2ECff; // sunken (sidebar & inset surfaces)
    const N2: u32 = 0xF8F7F2ff; // canvas (warm off-white paper)
    const N3: u32 = 0xFFFFFFff; // elevated (pure white cards, modals, bubbles)
    const N4: u32 = 0xF1EFE7ff; // hover (gentle step on canvas)
    const N5: u32 = 0xEBE9E0ff; // active (sidebar hover/active & active states)
    const N6: u32 = 0xEAE8DFff; // border_subtle
    const N7: u32 = 0xDFDDD3ff; // border_color
    const N8: u32 = 0xCBC9BEff; // border_strong
    const N9: u32 = 0xA8A69Cff; // text_faint
    const N10: u32 = 0x86847Bff; // text_muted
    const N11: u32 = 0x636159ff; // text_secondary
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

        accent: 0x5798D7ff,            // #5798D7 Cerulean app-wide accent
        accent_bg: 0xD5E6F6ff,         // soft cerulean fill (Mic bubbles, active pills)
        accent_border: 0xA3C7EAff,     // crisp 1-step cerulean border
        accent_text: 0x1F466Eff,       // deep navy-cerulean ink on accent_bg
        accent_text_muted: 0x3E75ADff, // muted cerulean text on canvas (timestamps, "Me" header)
        selection: 0x5798D770,         // cerulean selection highlight (~44% opacity)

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

        unknown_speaker: SpeakerAccent {
            name: "Unknown speaker",
            bg: 0xEFEDE6ff,
            border: 0xD4D2CAff,
            text: 0x41403Cff,
            text_muted: 0xA7A5A0ff,
        },

        // 11 Airy Pastel + Toned-Down Border + Vibrant Header Speaker Bubble Color Groups
        // (anchored on Olive Green: bg #E4E7D1, border #C9D0A7, text #757C5A, header #788C15)
        speaker_accents: [
            // 0: Olive Green
            SpeakerAccent {
                name: "Olive Green",
                bg: 0xE4E7D1ff,
                border: 0xC9D0A7ff,
                text: 0x757C5Aff,
                text_muted: 0x788C15ff,
            },
            // 1: Lavender
            SpeakerAccent {
                name: "Lavender",
                bg: 0xE8E1F0ff,
                border: 0xCCC0DCff,
                text: 0x6F5E85ff,
                text_muted: 0x8A66B8ff,
            },
            // 2: Terracotta
            SpeakerAccent {
                name: "Terracotta",
                bg: 0xF0E0DAff,
                border: 0xDBBEB3ff,
                text: 0x855B4Eff,
                text_muted: 0xC25A38ff,
            },
            // 3: Slate Blue
            SpeakerAccent {
                name: "Slate Blue",
                bg: 0xDCE7F0ff,
                border: 0xB8CDE0ff,
                text: 0x526D85ff,
                text_muted: 0x3B7CB3ff,
            },
            // 4: Shine Ochre
            SpeakerAccent {
                name: "Shine Ochre",
                bg: 0xF2EBD3ff,
                border: 0xDDD0A4ff,
                text: 0x826E44ff,
                text_muted: 0xC28E15ff,
            },
            // 5: Dusty Rose
            SpeakerAccent {
                name: "Dusty Rose",
                bg: 0xF0DFE6ff,
                border: 0xDABBC8ff,
                text: 0x855668ff,
                text_muted: 0xBD4B76ff,
            },
            // 6: Eucalyptus
            SpeakerAccent {
                name: "Eucalyptus",
                bg: 0xDAEBE4ff,
                border: 0xB4D4C7ff,
                text: 0x4F7868ff,
                text_muted: 0x268F6Bff,
            },
            // 7: Apricot
            SpeakerAccent {
                name: "Apricot",
                bg: 0xF2E5D7ff,
                border: 0xDEC6ADff,
                text: 0x876447ff,
                text_muted: 0xCC7426ff,
            },
            // 8: Seafoam
            SpeakerAccent {
                name: "Seafoam",
                bg: 0xDAEAEDff,
                border: 0xB4D2D8ff,
                text: 0x4E757Dff,
                text_muted: 0x24899Cff,
            },
            // 9: Plum Orchid
            SpeakerAccent {
                name: "Plum Orchid",
                bg: 0xEDE0ECff,
                border: 0xD6BDD5ff,
                text: 0x7D577Cff,
                text_muted: 0xA34DA0ff,
            },
            // 10: Moss Sage
            SpeakerAccent {
                name: "Moss Sage",
                bg: 0xE0EAD8ff,
                border: 0xBFD4B0ff,
                text: 0x5E7A4Eff,
                text_muted: 0x528F2Bff,
            },
        ],
    }
};

// ========================================
// DARK — "Warm Paper Dark" (Cerulean #5798D7 + Deep Editorial Tones)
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

        accent: 0x5798D7ff,            // #5798D7 Cerulean app-wide accent
        accent_bg: 0x22384Eff,         // deep rich cerulean bubble/pill bg
        accent_border: 0x3A5E82ff,     // crisp 1-step cerulean border
        accent_text: 0xD6E8FAff,       // luminous pale cerulean text on accent_bg
        accent_text_muted: 0x7EB4E6ff, // muted cerulean text on canvas (timestamps, "Me" header)
        selection: 0x5798D780,         // cerulean selection highlight (~50% opacity)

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

        unknown_speaker: SpeakerAccent {
            name: "Unknown speaker",
            bg: 0x363636ff,
            border: 0x4F4E4Bff,
            text: 0xD6D5D2ff,
            text_muted: 0x838079ff,
        },

        // 11 Deep Tinted + Toned-Down Border + Vibrant Header Speaker Bubble Color Groups
        // (anchored on Olive Green: bg #393D25, border #555C38, text #C8CBB0, header #788C15)
        speaker_accents: [
            // 0: Olive Green
            SpeakerAccent {
                name: "Olive Green",
                bg: 0x393D25ff,
                border: 0x555C38ff,
                text: 0xC8CBB0ff,
                text_muted: 0x788C15ff,
            },
            // 1: Lavender
            SpeakerAccent {
                name: "Lavender",
                bg: 0x362E42ff,
                border: 0x524663ff,
                text: 0xCBC2D9ff,
                text_muted: 0x8A66B8ff,
            },
            // 2: Terracotta
            SpeakerAccent {
                name: "Terracotta",
                bg: 0x422C25ff,
                border: 0x63443Aff,
                text: 0xDBC2BAff,
                text_muted: 0xC25A38ff,
            },
            // 3: Slate Blue
            SpeakerAccent {
                name: "Slate Blue",
                bg: 0x243442ff,
                border: 0x384E63ff,
                text: 0xBACCDbff,
                text_muted: 0x3B7CB3ff,
            },
            // 4: Shine Ochre
            SpeakerAccent {
                name: "Shine Ochre",
                bg: 0x403720ff,
                border: 0x5E5233ff,
                text: 0xD9CEB0ff,
                text_muted: 0xC28E15ff,
            },
            // 5: Dusty Rose
            SpeakerAccent {
                name: "Dusty Rose",
                bg: 0x422833ff,
                border: 0x633F4Dff,
                text: 0xDBC0CAff,
                text_muted: 0xBD4B76ff,
            },
            // 6: Eucalyptus
            SpeakerAccent {
                name: "Eucalyptus",
                bg: 0x223B32ff,
                border: 0x36594Cff,
                text: 0xB8D6CAff,
                text_muted: 0x268F6Bff,
            },
            // 7: Apricot
            SpeakerAccent {
                name: "Apricot",
                bg: 0x423223ff,
                border: 0x634D38ff,
                text: 0xDBC9B8ff,
                text_muted: 0xCC7426ff,
            },
            // 8: Seafoam
            SpeakerAccent {
                name: "Seafoam",
                bg: 0x22383Dff,
                border: 0x36555Cff,
                text: 0xB8D2D6ff,
                text_muted: 0x24899Cff,
            },
            // 9: Plum Orchid
            SpeakerAccent {
                name: "Plum Orchid",
                bg: 0x3D283Cff,
                border: 0x5C3E5Bff,
                text: 0xD6C0D5ff,
                text_muted: 0xA34DA0ff,
            },
            // 10: Moss Sage
            SpeakerAccent {
                name: "Moss Sage",
                bg: 0x2D3D24ff,
                border: 0x445C37ff,
                text: 0xC2D4B8ff,
                text_muted: 0x528F2Bff,
            },
        ],
    }
};
