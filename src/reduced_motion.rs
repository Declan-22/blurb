//! OS reduced-motion preference detection and persisted tri-state preference mode
//! (zero external crate dependencies).

/// User-facing reduced-motion setting persisted under `ui.reduce_motion`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReduceMotionMode {
    /// Follow the operating system's reduced-motion / animation preference.
    #[default]
    System,
    /// Always reduce motion inside Komma regardless of OS preference.
    On,
    /// Always allow motion inside Komma regardless of OS preference.
    Off,
}

impl ReduceMotionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::On => "on",
            Self::Off => "off",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "on" | "1" | "true" => Self::On,
            "off" | "0" | "false" => Self::Off,
            _ => Self::System,
        }
    }

    /// Resolves whether reduced motion is effectively active given the OS preference.
    pub fn is_reduced(self, os_prefers_reduced: bool) -> bool {
        match self {
            Self::System => os_prefers_reduced,
            Self::On => true,
            Self::Off => false,
        }
    }
}

/// Queries the operating system's reduced-motion preference without third-party crates.
///
/// - **Windows**: `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, ...)` via `user32.dll`.
/// - **macOS**: `[[NSWorkspace sharedWorkspace] accessibilityDisplayShouldReduceMotion]`.
/// - **Linux**: GNOME `gsettings` (`enable-animations`), GTK `settings.ini`, or KDE `kdeglobals`.
/// - **Fallback**: `false` when unavailable or unreadable.
pub fn os_prefers_reduced_motion() -> bool {
    platform::os_prefers_reduced_motion()
}

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::c_void;

    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut c_void,
            f_win_ini: u32,
        ) -> i32;
    }

    pub fn os_prefers_reduced_motion() -> bool {
        let mut client_area_animations_enabled: i32 = 1;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut client_area_animations_enabled as *mut i32).cast::<c_void>(),
                0,
            )
        };
        if ok != 0 {
            client_area_animations_enabled == 0
        } else {
            false
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    pub fn os_prefers_reduced_motion() -> bool {
        unsafe {
            let cls = objc_getClass(b"NSWorkspace\0".as_ptr().cast::<c_char>());
            if cls.is_null() {
                return false;
            }
            let sel_shared = sel_registerName(b"sharedWorkspace\0".as_ptr().cast::<c_char>());
            let msg_send_ptr: unsafe extern "C" fn(*const c_void, *const c_void) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let workspace = msg_send_ptr(cls, sel_shared);
            if workspace.is_null() {
                return false;
            }
            let sel_reduce = sel_registerName(
                b"accessibilityDisplayShouldReduceMotion\0"
                    .as_ptr()
                    .cast::<c_char>(),
            );
            let msg_send_bool: unsafe extern "C" fn(*const c_void, *const c_void) -> i8 =
                std::mem::transmute(objc_msgSend as *const ());
            msg_send_bool(workspace, sel_reduce) != 0
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::path::PathBuf;
    use std::process::Command;

    use super::{parse_gtk_enable_animations, parse_kde_animation_factor};

    pub fn os_prefers_reduced_motion() -> bool {
        // 1. GNOME / freedesktop gsettings
        if let Ok(output) = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                match stdout.trim() {
                    "false" => return true,
                    "true" => return false,
                    _ => {}
                }
            }
        }

        // 2. GTK 4 / GTK 3 settings.ini
        if let Some(config_dir) = xdg_config_dir() {
            for rel in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
                if let Ok(contents) = std::fs::read_to_string(config_dir.join(rel)) {
                    if let Some(enabled) = parse_gtk_enable_animations(&contents) {
                        return !enabled;
                    }
                }
            }

            // 3. KDE Plasma kdeglobals
            if let Ok(contents) = std::fs::read_to_string(config_dir.join("kdeglobals")) {
                if let Some(reduced) = parse_kde_animation_factor(&contents) {
                    return reduced;
                }
            }
        }

        false
    }

    fn xdg_config_dir() -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            let path = PathBuf::from(xdg);
            if !path.as_os_str().is_empty() {
                return Some(path);
            }
        }
        dirs::config_dir()
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod platform {
    pub fn os_prefers_reduced_motion() -> bool {
        false
    }
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_gtk_enable_animations(contents: &str) -> Option<bool> {
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("gtk-enable-animations") {
                match val.trim().to_ascii_lowercase().as_str() {
                    "0" | "false" => return Some(false),
                    "1" | "true" => return Some(true),
                    _ => {}
                }
            }
        }
    }
    None
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_kde_animation_factor(contents: &str) -> Option<bool> {
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("AnimationDurationFactor") {
                if let Ok(factor) = val.trim().parse::<f32>() {
                    return Some(factor <= 0.0);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduce_motion_mode_roundtrip_and_resolution() {
        assert_eq!(ReduceMotionMode::from_str("system"), ReduceMotionMode::System);
        assert_eq!(ReduceMotionMode::from_str("on"), ReduceMotionMode::On);
        assert_eq!(ReduceMotionMode::from_str("off"), ReduceMotionMode::Off);
        assert_eq!(ReduceMotionMode::from_str("ON"), ReduceMotionMode::On);
        assert_eq!(ReduceMotionMode::from_str("unknown"), ReduceMotionMode::System);

        assert_eq!(ReduceMotionMode::System.as_str(), "system");
        assert_eq!(ReduceMotionMode::On.as_str(), "on");
        assert_eq!(ReduceMotionMode::Off.as_str(), "off");

        assert!(ReduceMotionMode::System.is_reduced(true));
        assert!(!ReduceMotionMode::System.is_reduced(false));
        assert!(ReduceMotionMode::On.is_reduced(false));
        assert!(ReduceMotionMode::On.is_reduced(true));
        assert!(!ReduceMotionMode::Off.is_reduced(true));
        assert!(!ReduceMotionMode::Off.is_reduced(false));
    }

    #[test]
    fn parses_linux_gtk_and_kde_animation_settings() {
        assert_eq!(
            parse_gtk_enable_animations("[Settings]\ngtk-enable-animations = 0\n"),
            Some(false)
        );
        assert_eq!(
            parse_gtk_enable_animations("[Settings]\ngtk-enable-animations=false\n"),
            Some(false)
        );
        assert_eq!(
            parse_gtk_enable_animations("[Settings]\ngtk-enable-animations=1\n"),
            Some(true)
        );
        assert_eq!(
            parse_gtk_enable_animations("[Settings]\n# gtk-enable-animations=0\n"),
            None
        );

        assert_eq!(
            parse_kde_animation_factor("[KDE]\nAnimationDurationFactor=0\n"),
            Some(true)
        );
        assert_eq!(
            parse_kde_animation_factor("[KDE]\nAnimationDurationFactor=1\n"),
            Some(false)
        );
        assert_eq!(parse_kde_animation_factor("[KDE]\nOther=0\n"), None);
    }
}
