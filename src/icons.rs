//! Inline SVG icons matching Peeklet's exact GPUI-verified SVG format
//! (`width="1em" height="1em" viewBox="0 0 24 24"` + transparent bounds path + `currentColor`).
//! Always apply `.text_color(rgba(...))` directly on the `gpui::svg()` element.

pub const ICON_HOME: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M3.5 10.5L12 4l8.5 6.5M5.5 9.5v9.5a1.5 1.5 0 0 0 1.5 1.5h10a1.5 1.5 0 0 0 1.5-1.5V9.5" />
</svg>"#;

pub const ICON_CPU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="6" y="6" width="12" height="12" rx="2.5" />
		<rect x="9.5" y="9.5" width="5" height="5" rx="0.8" />
		<path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
	</g>
</svg>"#;

pub const ICON_LOCK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="5" y="11" width="14" height="9.5" rx="2.5" />
		<path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3" />
	</g>
</svg>"#;

pub const ICON_FLASK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M9 3h6M10 3v5.5L5.2 17.6A2 2 0 0 0 7 20.5h10a2 2 0 0 0 1.8-2.9L14 8.5V3M7.5 14.5h9" />
</svg>"#;

pub const ICON_BRIEFCASE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="3.5" y="7.5" width="17" height="12.5" rx="2.5" />
		<path d="M9 7.5V5.8A1.8 1.8 0 0 1 10.8 4h2.4A1.8 1.8 0 0 1 15 5.8v1.7" />
	</g>
</svg>"#;

pub const ICON_FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M3.5 7.5a2 2 0 0 1 2-2h4.2l2 2.2h6.8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" />
</svg>"#;

pub const ICON_SPARK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M12 3l2.1 6.4L20.5 12l-6.4 2.1L12 20.5l-2.1-6.4L3.5 12l6.4-2.1z" />
</svg>"#;

pub const ICON_CODE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M8.5 8L4 12l4.5 4M15.5 8L20 12l-4.5 4M13.5 5.5l-3 13" />
</svg>"#;

pub const ICON_BOOK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M4.5 5.5A2.5 2.5 0 0 1 7 3h12.5v16.5H7A2.5 2.5 0 0 0 4.5 22zM4.5 5.5V20" />
</svg>"#;

pub const ICON_STAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M12 3.5l2.6 5.3 5.9.9-4.3 4.2 1 5.8L12 17l-5.2 2.7 1-5.8-4.3-4.2 5.9-.9z" />
</svg>"#;

pub const ICON_NOTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M6 4h9l4 4v11.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19.5v-14A1.5 1.5 0 0 1 6 4zM9 12h6M9 16h4" />
</svg>"#;

pub const ICON_PLUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8" d="M12 5v14M5 12h14" />
</svg>"#;

pub const ICON_MINIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7" d="M6 12h12" />
</svg>"#;

pub const ICON_SEARCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7">
		<circle cx="11" cy="11" r="6.5" />
		<path d="M16 16l4 4" />
	</g>
</svg>"#;

pub const ICON_CALENDAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="4" y="5.5" width="16" height="14.5" rx="2.2" />
		<path d="M8 3.5v3M16 3.5v3M4 10h16" />
	</g>
</svg>"#;

pub const ICON_USERS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<circle cx="9.5" cy="8.5" r="3" />
		<path d="M4 19a5.5 5.5 0 0 1 11 0M16 7.5a2.5 2.5 0 0 1 0 5M17.5 14.5A4.5 4.5 0 0 1 21 19" />
	</g>
</svg>"#;

pub const ICON_LINES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8" d="M4.5 7h15M4.5 12h15M4.5 17h10" />
</svg>"#;

pub const ICON_WAVEFORM: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="2" d="M4.5 10v4M8.2 7v10M12 4.5v15M15.8 7.5v9M19.5 10.5v3" />
</svg>"#;

pub const ICON_PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M8 5.5v13l10.5-6.5z" />
</svg>"#;

pub const ICON_STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<rect x="6.5" y="6.5" width="11" height="11" rx="2" fill="currentColor" />
</svg>"#;

pub const ICON_SLIDERS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7" d="M7 4v16M17 4v16M4.5 9h5M14.5 15h5" />
</svg>"#;

pub const ICON_CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.6" d="M5.5 12.5l4.2 4.2L18.5 7.5" />
</svg>"#;

/// All customizable icons available for Spaces and Folders.
pub const CUSTOM_ICON_KEYS: &[(&str, &str)] = &[
    ("lock", "Lock"),
    ("folder", "Folder"),
    ("flask", "Science"),
    ("briefcase", "Work"),
    ("spark", "Spark"),
    ("code", "Code"),
    ("book", "Book"),
    ("star", "Star"),
];

pub const CUSTOM_ICON_COLORS: &[u32] = &[
    0x686764ff, // Neutral slate
    0x5d8758ff, // Sage green
    0x8fa300ff, // Chartreuse
    0xc87a28ff, // Warm amber
    0xb95954ff, // Terracotta
    0x5377a6ff, // Steel blue
    0x8661a8ff, // Soft violet
];

pub fn icon_by_name(name: &str) -> &'static [u8] {
    match name {
        "lock" => ICON_LOCK,
        "flask" => ICON_FLASK,
        "briefcase" => ICON_BRIEFCASE,
        "spark" => ICON_SPARK,
        "code" => ICON_CODE,
        "book" => ICON_BOOK,
        "star" => ICON_STAR,
        _ => ICON_FOLDER,
    }
}
