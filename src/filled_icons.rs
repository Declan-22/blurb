//! 70 solid filled (`fill="currentColor"`) SVG icons for customizable Spaces and Folders.

macro_rules! solid_svg {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24"><path d="M0 0h24v24H0z" fill="none"/>"#,
            $body,
            r#"</svg>"#
        )
        .as_bytes()
    };
}

pub const FILLED_ICONS: &[(&str, &[u8])] = &[
    // Row 1: Favorites & Core
    ("star", solid_svg!(r#"<path fill="currentColor" d="M12 2.5l2.9 5.9 6.5.9-4.7 4.6 1.1 6.5L12 17.3 6.2 20.4l1.1-6.5L2.6 9.3l6.5-.9z"/>"#)),
    ("heart", solid_svg!(r#"<path fill="currentColor" d="M12 20.5s-7.5-4.7-9.2-9C1.5 8.1 3.7 4.5 7.3 4.5c2 0 3.6 1 4.7 2.5 1.1-1.5 2.7-2.5 4.7-2.5 3.6 0 5.8 3.6 4.5 7-1.7 4.3-9.2 9-9.2 9z"/>"#)),
    ("spark", solid_svg!(r#"<path fill="currentColor" d="M12 2l2.4 7.2L21.5 12l-7.1 2.8L12 22l-2.4-7.2L2.5 12l7.1-2.8z"/>"#)),
    ("bookmark", solid_svg!(r#"<path fill="currentColor" d="M6 3.5A2.5 2.5 0 0 1 8.5 1h7A2.5 2.5 0 0 1 18 3.5V22l-6-3.8L6 22z"/>"#)),
    ("bolt", solid_svg!(r#"<path fill="currentColor" d="M13.2 2L4.5 13.5h6.3L9.8 22l9.7-11.8h-6.3z"/>"#)),
    ("hash", solid_svg!(r#"<path fill="currentColor" d="M10.5 3l-.8 4.5h4.8l.8-4.5h2.4l-.8 4.5H20v2.4h-3.5l-.8 4.2H19v2.4h-3.7L14.5 21h-2.4l.8-4.5H8.1L7.3 21H4.9l.8-4.5H3v-2.4h3.1l.8-4.2H4V7.5h3.3L8.1 3zm-.9 6.9l-.8 4.2h4.8l.8-4.2z"/>"#)),
    ("doc", solid_svg!(r#"<path fill="currentColor" d="M6 2.5h7.5L19 8v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-15.5a2 2 0 0 1 2-2zm7 1.8V9h4.7z"/>"#)),
    ("folder", solid_svg!(r#"<path fill="currentColor" d="M3 6.5A2.5 2.5 0 0 1 5.5 4h4.2l2.1 2.2H18.5A2.5 2.5 0 0 1 21 8.7v8.8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z"/>"#)),
    ("briefcase", solid_svg!(r#"<path fill="currentColor" d="M9 4a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v2h4a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4zm2 0v2h2V4z"/>"#)),
    ("inbox", solid_svg!(r#"<path fill="currentColor" d="M4.5 4h15A2.5 2.5 0 0 1 22 6.5v11a2.5 2.5 0 0 1-2.5 2.5h-15A2.5 2.5 0 0 1 2 17.5v-11A2.5 2.5 0 0 1 4.5 4zm0 2.5v6.5h4l1.5 2.5h4l1.5-2.5h4V6.5z"/>"#)),

    // Row 2: Comms & Notes
    ("list", solid_svg!(r#"<path fill="currentColor" d="M4 5h16a1.5 1.5 0 0 1 0 3H4a1.5 1.5 0 0 1 0-3zm0 5.5h16a1.5 1.5 0 0 1 0 3H4a1.5 1.5 0 0 1 0-3zm0 5.5h11a1.5 1.5 0 0 1 0 3H4a1.5 1.5 0 0 1 0-3z"/>"#)),
    ("tag", solid_svg!(r#"<path fill="currentColor" d="M3 5.5A2.5 2.5 0 0 1 5.5 3h5.4a2.5 2.5 0 0 1 1.8.7l7.6 7.6a2.5 2.5 0 0 1 0 3.5l-5.5 5.5a2.5 2.5 0 0 1-3.5 0L3.7 12.7A2.5 2.5 0 0 1 3 10.9zm4.5 3.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z"/>"#)),
    ("paperclip", solid_svg!(r#"<path fill="currentColor" d="M16.5 6.5v9.8a4.5 4.5 0 0 1-9 0V5.8a3 3 0 0 1 6 0v9.5a1.5 1.5 0 0 1-3 0V7h-2v8.3a3.5 3.5 0 0 0 7 0V5.8a5 5 0 0 0-10 0v10.5a6.5 6.5 0 0 0 13 0V6.5z"/>"#)),
    ("chat", solid_svg!(r#"<path fill="currentColor" d="M4 5.5A2.5 2.5 0 0 1 6.5 3h11A2.5 2.5 0 0 1 20 5.5v8.5a2.5 2.5 0 0 1-2.5 2.5H9.5L5 20.5V16.5A2.5 2.5 0 0 1 4 14z"/>"#)),
    ("mail", solid_svg!(r#"<path fill="currentColor" d="M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zm0 2.5L12 13l8-5.5V7l-8 5.2L4 7z"/>"#)),
    ("phone", solid_svg!(r#"<path fill="currentColor" d="M6.6 3h3.2l1.3 4.2-2 1.8a11.5 11.5 0 0 0 5.9 5.9l1.8-2L21 14.2v3.2a2.5 2.5 0 0 1-2.7 2.5C10.2 19.3 4.7 13.8 4.1 5.7A2.5 2.5 0 0 1 6.6 3z"/>"#)),
    ("mic", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a3.5 3.5 0 0 1 3.5 3.5v5.5a3.5 3.5 0 0 1-7 0V6A3.5 3.5 0 0 1 12 2.5zm-6 9a6 6 0 0 0 12 0h2a8 8 0 0 1-7 7.9V22h-2v-2.6A8 8 0 0 1 4 11.5z"/>"#)),
    ("video", solid_svg!(r#"<path fill="currentColor" d="M4 6.5A2.5 2.5 0 0 1 6.5 4h8A2.5 2.5 0 0 1 17 6.5v11a2.5 2.5 0 0 1-2.5 2.5h-8A2.5 2.5 0 0 1 4 17.5zm14.5 3.2L22 7.5v9l-3.5-2.2z"/>"#)),
    ("megaphone", solid_svg!(r#"<path fill="currentColor" d="M19 4v14l-9-3.2H6a2.5 2.5 0 0 1-2.5-2.5v-2.6A2.5 2.5 0 0 1 6 7.2h4zm-12 11.5h2.8l1.2 4.5H8.2z"/>"#)),
    ("bell", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a6.5 6.5 0 0 1 6.5 6.5v4.2l1.8 2.8H3.7l1.8-2.8V9A6.5 6.5 0 0 1 12 2.5zm-2.5 15.5h5a2.5 2.5 0 0 1-5 0z"/>"#)),

    // Row 3: People, Security & Places
    ("user", solid_svg!(r#"<path fill="currentColor" d="M12 3a4.5 4.5 0 1 1 0 9 4.5 4.5 0 0 1 0-9zm-7.5 16.5C4.5 15.8 7.8 14 12 14s7.5 1.8 7.5 5.5V21h-15z"/>"#)),
    ("users", solid_svg!(r#"<path fill="currentColor" d="M9 4.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7zm7.5 1.5a2.8 2.8 0 1 1 0 5.6 2.8 2.8 0 0 1 0-5.6zM3 19c0-3 2.7-5 6-5s6 2 6 5v1H3zm13.2-4.8c2.7.4 4.8 2 4.8 4.8v1h-4.5v-1c0-1.9-.7-3.6-1.9-4.7z"/>"#)),
    ("lock", solid_svg!(r#"<path fill="currentColor" d="M7.5 10V7.5a4.5 4.5 0 0 1 9 0V10H18a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V12a2 2 0 0 1 2-2zm2.2 0h4.6V7.5a2.3 2.3 0 0 0-4.6 0z"/>"#)),
    ("shield", solid_svg!(r#"<path fill="currentColor" d="M12 2.2l8 3.3v6.2c0 5-3.4 8.7-8 10.1-4.6-1.4-8-5.1-8-10.1V5.5z"/>"#)),
    ("home", solid_svg!(r#"<path fill="currentColor" d="M12 3L3 10.5V20a1.5 1.5 0 0 0 1.5 1.5H9.5v-6h5v6h5A1.5 1.5 0 0 0 21 20v-9.5z"/>"#)),
    ("building", solid_svg!(r#"<path fill="currentColor" d="M5 3h10a2 2 0 0 1 2 2v16H3V5a2 2 0 0 1 2-2zm2 4v2h2V7zm4 0v2h2V7zm-4 4v2h2v-2zm4 0v2h2v-2zm-4 4v2h2v-2zm12-6h2v12h-2z"/>"#)),
    ("bank", solid_svg!(r#"<path fill="currentColor" d="M12 2.5L3 7.5v2h18v-2zM5 11v7h2.5v-7zm5.75 0v7h2.5v-7zm5.75 0v7H19v-7zM3 19.5V21h18v-1.5z"/>"#)),
    ("flag", solid_svg!(r#"<path fill="currentColor" d="M5 3h2v18H5zm3 1h11l-2.5 5 2.5 5H8z"/>"#)),
    ("pin", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a6.5 6.5 0 0 1 6.5 6.5c0 4.6-6.5 12.5-6.5 12.5S5.5 13.6 5.5 9A6.5 6.5 0 0 1 12 2.5zm0 4a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z"/>"#)),
    ("map", solid_svg!(r#"<path fill="currentColor" d="M3 5.5l6-2.5 6 2.5 6-2.5v15.5l-6 2.5-6-2.5-6 2.5z"/>"#)),

    // Row 4: Engineering & Tech
    ("code", solid_svg!(r#"<path fill="currentColor" d="M8.7 7.3L4 12l4.7 4.7-1.4 1.4L1.2 12l6.1-6.1zm6.6 0l1.4-1.4 6.1 6.1-6.1 6.1-1.4-1.4L20 12zm-1.5-2.5l-2.6 14.4-2-.4 2.6-14.4z"/>"#)),
    ("terminal", solid_svg!(r#"<path fill="currentColor" d="M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm2.5 5.2L9.3 12l-2.8 2.8 1.4 1.4L12.1 12 7.9 7.8zm5.5 5.3v2h5.5v-2z"/>"#)),
    ("cpu", solid_svg!(r#"<path fill="currentColor" d="M8 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zm1-4h2v3H9zm4 0h2v3h-2zM9 19h2v3H9zm4 0h2v3h-2zM2 9h3v2H2zm0 4h3v2H2zm17-4h3v2h-3zm0 4h3v2h-3z"/>"#)),
    ("database", solid_svg!(r#"<path fill="currentColor" d="M12 3c4.4 0 8 1.3 8 3s-3.6 3-8 3-8-1.3-8-3 3.6-3 8-3zm-8 5.5c1.8 1.2 4.7 1.8 8 1.8s6.2-.6 8-1.8V12c0 1.7-3.6 3-8 3s-8-1.3-8-3zm0 6c1.8 1.2 4.7 1.8 8 1.8s6.2-.6 8-1.8V18c0 1.7-3.6 3-8 3s-8-1.3-8-3z"/>"#)),
    ("rocket", solid_svg!(r#"<path fill="currentColor" d="M14.5 3.5c3.5-.5 6 0 6 0s.5 2.5 0 6c-.6 3.8-3.4 6.6-6.2 8.2l-1.8 3.3-3-3.5-3.5-3 3.3-1.8c1.6-2.8 4.4-5.6 8.2-6.2zm-.2 6.2a1.7 1.7 0 1 0 0-3.4 1.7 1.7 0 0 0 0 3.4zM5.5 15.5l3 3-4.5 1.5z"/>"#)),
    ("wrench", solid_svg!(r#"<path fill="currentColor" d="M14.7 6.3a5 5 0 0 0 6.1 6.1l-8.9 8.9a2.2 2.2 0 0 1-3.1-3.1l8.9-8.9a5 5 0 0 0-3-3z"/>"#)),
    ("gear", solid_svg!(r#"<path fill="currentColor" d="M10.4 2.5h3.2l.6 2.4c.6.2 1.2.5 1.8.8l2.2-1.2 2.3 2.3-1.2 2.2c.3.6.6 1.2.8 1.8l2.4.6v3.2l-2.4.6c-.2.6-.5 1.2-.8 1.8l1.2 2.2-2.3 2.3-2.2-1.2c-.6.3-1.2.6-1.8.8l-.6 2.4h-3.2l-.6-2.4c-.6-.2-1.2-.5-1.8-.8l-2.2 1.2-2.3-2.3 1.2-2.2c-.3-.6-.6-1.2-.8-1.8l-2.4-.6v-3.2l2.4-.6c.2-.6.5-1.2.8-1.8L3.5 6.8l2.3-2.3 2.2 1.2c.6-.3 1.2-.6 1.8-.8zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z"/>"#)),
    ("key", solid_svg!(r#"<path fill="currentColor" d="M8.5 5a5.5 5.5 0 0 1 5.2 3.8H22v3.4h-2.5v2.5h-3v-2.5h-2.8A5.5 5.5 0 1 1 8.5 5zm0 3.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"/>"#)),
    ("globe", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19zm-6.5 9.5c0-.9.2-1.7.5-2.5h2.8c-.2.8-.3 1.6-.3 2.5s.1 1.7.3 2.5H6c-.3-.8-.5-1.6-.5-2.5zm6.5 6.8c-1.1-1-1.9-2.5-2.3-4.3h4.6c-.4 1.8-1.2 3.3-2.3 4.3zm-2.3-6.8c0-.9.1-1.7.3-2.5h4c.2.8.3 1.6.3 2.5s-.1 1.7-.3 2.5h-4c-.2-.8-.3-1.6-.3-2.5zm2.3-6.8c1.1 1 1.9 2.5 2.3 4.3H9.7c.4-1.8 1.2-3.3 2.3-4.3zm3.7 4.3h2.8c.3.8.5 1.6.5 2.5s-.2 1.7-.5 2.5h-2.8c.2-.8.3-1.6.3-2.5s-.1-1.7-.3-2.5z"/>"#)),
    ("cube", solid_svg!(r#"<path fill="currentColor" d="M12 2.3l8.5 4.8v9.8L12 21.7 3.5 16.9V7.1zm0 2.3L6 8l6 3.4L18 8z"/>"#)),

    // Row 5: Science, Study & Creative
    ("flask", solid_svg!(r#"<path fill="currentColor" d="M8.5 2.5h7v2h-1.2v4.3l5 8.8A2.5 2.5 0 0 1 17.1 21H6.9a2.5 2.5 0 0 1-2.2-3.4l5-8.8V4.5H8.5z"/>"#)),
    ("book", solid_svg!(r#"<path fill="currentColor" d="M6.5 2.5H19a1.5 1.5 0 0 1 1.5 1.5v16a1.5 1.5 0 0 1-1.5 1.5H6.5A3 3 0 0 1 3.5 18.5v-13a3 3 0 0 1 3-3zm0 14.5a1 1 0 1 0 0 2H18v-2z"/>"#)),
    ("grad", solid_svg!(r#"<path fill="currentColor" d="M12 3L2 8.2l10 5.2 8.2-4.3v5.4h1.8V8.2zm-6.2 8.3v4.4c0 1.8 3 3.3 6.2 3.3s6.2-1.5 6.2-3.3v-4.4L12 14.6z"/>"#)),
    ("bulb", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a6.5 6.5 0 0 1 4 11.6c-.7.6-1 1.3-1 2.1v.3H9v-.3c0-.8-.3-1.5-1-2.1A6.5 6.5 0 0 1 12 2.5zM9.2 18h5.6v1.5a2.3 2.3 0 0 1-2.3 2.3h-1a2.3 2.3 0 0 1-2.3-2.3z"/>"#)),
    ("palette", solid_svg!(r#"<path fill="currentColor" d="M12 3a9 9 0 0 0 0 18h1.5a2 2 0 0 0 1.5-3.3 1.5 1.5 0 0 1 1.1-2.5H18a3 3 0 0 0 3-3c0-5-4-9.2-9-9.2zm-4.5 7.5a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm3.5-3a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm4.5 1a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3z"/>"#)),
    ("brush", solid_svg!(r#"<path fill="currentColor" d="M19.5 3.5a2.2 2.2 0 0 1 1 3.5l-7.2 7.2-3.5-3.5L17 3.5a2.2 2.2 0 0 1 2.5 0zM8.5 12.2l3.3 3.3c-.2 2.6-2.2 4.5-5.3 4.5-1.5 0-2.8-.6-3.5-1.5 1.6-.4 2.4-1.5 2.5-3 .2-1.7 1.2-2.9 3-3.3z"/>"#)),
    ("pen", solid_svg!(r#"<path fill="currentColor" d="M16.8 3.2l4 4L8.5 19.5l-5 1 1-5z"/>"#)),
    ("camera", solid_svg!(r#"<path fill="currentColor" d="M8.5 4h7l1.5 2H20a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h3zm3.5 5a4 4 0 1 0 0 8 4 4 0 0 0 0-8z"/>"#)),
    ("music", solid_svg!(r#"<path fill="currentColor" d="M10 4.5L20 3v12.5a3.5 3.5 0 1 1-2-3.1V7.6l-6 .9v9a3.5 3.5 0 1 1-2-3.1z"/>"#)),
    ("puzzle", solid_svg!(r#"<path fill="currentColor" d="M10.5 3a2.2 2.2 0 0 1 4.4 0h3.6a1.5 1.5 0 0 1 1.5 1.5v3.6a2.2 2.2 0 0 1 0 4.4v3.6a1.5 1.5 0 0 1-1.5 1.5h-3.6a2.2 2.2 0 0 0-4.4 0H6.9a1.5 1.5 0 0 1-1.5-1.5v-3.6a2.2 2.2 0 0 0 0-4.4V4.5A1.5 1.5 0 0 1 6.9 3z"/>"#)),

    // Row 6: Time, Metrics & Goals
    ("calendar", solid_svg!(r#"<path fill="currentColor" d="M7 2.5h2v2.5h6V2.5h2v2.5h2a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h2zM5 10v9h14v-9z"/>"#)),
    ("clock", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19zm-1 4.5h2v5.2l3.6 2.1-1 1.7L11 13.3z"/>"#)),
    ("chart", solid_svg!(r#"<path fill="currentColor" d="M4 13h4v8H4zm6-5h4v13h-4zm6-5h4v18h-4z"/>"#)),
    ("trend", solid_svg!(r#"<path fill="currentColor" d="M15 5h6v6h-2.2V8.7l-5.6 5.6-3.5-3.5-5.3 5.3-1.6-1.6 6.9-6.9 3.5 3.5 4-4H15z"/>"#)),
    ("dollar", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19zm1 4v1.1c1.4.3 2.3 1.2 2.5 2.5h-1.9c-.1-.7-.6-1.1-1.6-1.1-.9 0-1.5.4-1.5 1s.5.9 1.9 1.2c2.1.5 3.3 1.2 3.3 2.8 0 1.4-1 2.4-2.7 2.7v1.1h-1.8v-1.1c-1.6-.3-2.6-1.2-2.8-2.7h1.9c.2.8.8 1.3 1.9 1.3 1 0 1.6-.4 1.6-1.1 0-.6-.5-1-1.9-1.3-2-.5-3.2-1.2-3.2-2.8 0-1.3 1-2.3 2.5-2.6V6.5z"/>"#)),
    ("target", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19zm0 3.5a6 6 0 1 1 0 12 6 6 0 0 1 0-12zm0 3.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6z"/>"#)),
    ("trophy", solid_svg!(r#"<path fill="currentColor" d="M6 3h12v3h3v3.5a4.5 4.5 0 0 1-4.1 4.5A6 6 0 0 1 13 16.9V19h3.5v2h-9v-2H11v-2.1A6 6 0 0 1 7.1 14 4.5 4.5 0 0 1 3 9.5V6h3zm-1 5v1.5A2.5 2.5 0 0 0 6.5 11.8V8zm14 0h-1.5v3.8A2.5 2.5 0 0 0 19 9.5z"/>"#)),
    ("check_circle", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19zm4.7 7.2l-5.6 5.6-3.8-3.8 1.4-1.4 2.4 2.4 4.2-4.2z"/>"#)),
    ("compass", solid_svg!(r#"<path fill="currentColor" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19zm4.3 5.2l-2.3 6.3-6.3 2.3 2.3-6.3z"/>"#)),
    ("layers", solid_svg!(r#"<path fill="currentColor" d="M12 3l9.5 5.2L12 13.4 2.5 8.2zm-7.5 8.3L12 15.4l7.5-4.1 2 1.1L12 17.6 2.5 12.4zm0 4.2L12 19.6l7.5-4.1 2 1.1L12 21.8 2.5 16.6z"/>"#)),

    // Row 7: Nature & Lifestyle
    ("sun", solid_svg!(r#"<path fill="currentColor" d="M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zm-1-5h2v3h-2zm0 17h2v3h-2zM2 11h3v2H2zm17 0h3v2h-3zM4.9 4.9l2.1 2.1-1.4 1.4-2.1-2.1zm12.1 12.1l2.1 2.1-1.4 1.4-2.1-2.1zm2.1-10l-2.1 2.1-1.4-1.4 2.1-2.1zM7 17l-2.1 2.1-1.4-1.4 2.1-2.1z"/>"#)),
    ("moon", solid_svg!(r#"<path fill="currentColor" d="M14.5 3.1a8.5 8.5 0 1 0 6.4 14.3 7.5 7.5 0 0 1-6.4-14.3z"/>"#)),
    ("cloud", solid_svg!(r#"<path fill="currentColor" d="M7.5 19a4.5 4.5 0 0 1-.8-8.9A6 6 0 0 1 18.2 9a4.2 4.2 0 0 1-.2 10z"/>"#)),
    ("flame", solid_svg!(r#"<path fill="currentColor" d="M12.5 2.5c3.2 3 6.5 6.4 6.5 11a7 7 0 1 1-14 0c0-2.7 1.3-5.2 3.2-7.2.2 1.7 1 2.7 1.8 3.2-.2-2.7.8-5.1 2.5-7z"/>"#)),
    ("leaf", solid_svg!(r#"<path fill="currentColor" d="M20 4C11 4 4.5 8.5 4.5 16c0 1.4.4 2.8 1 4l2.2-1.5c-.4-.7-.7-1.6-.7-2.5 3.8 1.5 11.5.5 13-12z"/>"#)),
    ("coffee", solid_svg!(r#"<path fill="currentColor" d="M4 7h12v7a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zm13 1h1.5a3 3 0 0 1 0 6H17v-2h1.5a1 1 0 0 0 0-2H17zM3 20h14v1.5H3z"/>"#)),
    ("gift", solid_svg!(r#"<path fill="currentColor" d="M5 9h6v12H5a1.5 1.5 0 0 1-1.5-1.5V9zm8 0h6v10.5A1.5 1.5 0 0 1 17.5 21H13zM4 5.5h4.2A2.3 2.3 0 0 1 12 4.4a2.3 2.3 0 0 1 3.8 1.1H20a1 1 0 0 1 1 1V8H3V6.5a1 1 0 0 1 1-1z"/>"#)),
    ("bag", solid_svg!(r#"<path fill="currentColor" d="M7.5 7V6a4.5 4.5 0 0 1 9 0v1H19a1.5 1.5 0 0 1 1.5 1.5L19.5 19a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2L3.5 8.5A1.5 1.5 0 0 1 5 7zm2.2 0h4.6V6a2.3 2.3 0 0 0-4.6 0z"/>"#)),
    ("ticket", solid_svg!(r#"<path fill="currentColor" d="M3 6.5A1.5 1.5 0 0 1 4.5 5h15A1.5 1.5 0 0 1 21 6.5V10a2 2 0 0 0 0 4v3.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5V14a2 2 0 0 0 0-4z"/>"#)),
    ("crown", solid_svg!(r#"<path fill="currentColor" d="M3 7l4.5 4.2L12 4.5l4.5 6.7L21 7l-2 12H5z"/>"#)),
];

pub fn filled_icon_by_name(name: &str) -> &'static [u8] {
    FILLED_ICONS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, svg)| *svg)
        .unwrap_or_else(|| FILLED_ICONS[7].1) // default: solid folder
}
