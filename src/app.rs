use std::borrow::Cow;

use gpui::{App, AppContext, Bounds, KeyBinding, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use crate::persist::{Store, TabTarget};
use crate::shell::RootView;
use crate::shell::actions::*;
use crate::theme::{self, ThemeMode};

pub fn run() {
    crate::tray::init();
    application().run(move |cx: &mut App| {
        load_fonts(cx);
        let store = Store::open_default();
        let saved_mode = store.get("theme.mode").map(|v| match v.as_str() {
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::Light,
        });
        theme::init(cx, Some(saved_mode.unwrap_or(ThemeMode::Light)));
        register_action_handlers(cx);
        bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);

        let saved_scale = store
            .get("ui.scale")
            .and_then(|v| v.parse::<f32>().ok())
            .map(crate::shell::settings_modal::clamp_ui_scale)
            .unwrap_or(1.0);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(760.), px(520.))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Komma".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            move |window, cx| {
                window.set_rem_size(px(16.0 * saved_scale));
                let view = cx.new(move |cx| RootView::new(cx, store));
                view.update(cx, |_root, cx| {
                    cx.observe_window_activation(window, |root, window, cx| {
                        if window.is_window_active() {
                            root.refresh_model_readiness(cx);
                            root.refresh_os_reduced_motion(cx);
                        }
                    })
                    .detach();
                });
                let focus = view.read(cx).focus.clone();
                window.focus(&focus, cx);
                cx.set_global(RootHandle(view.downgrade()));
                let view_for_close = view.downgrade();
                window.on_window_should_close(cx, move |_window, cx| {
                    let _ = view_for_close.update(cx, |root, _| root.flush_pending_saves());
                    let close_to_tray = view_for_close
                        .read_with(cx, |root, _| root.close_to_tray)
                        .unwrap_or(false);
                    if close_to_tray {
                        crate::tray::capture_main_window();
                        crate::tray::hide_main_window();
                        false
                    } else {
                        crate::tray::shutdown();
                        true
                    }
                });
                view
            },
        )
        .expect("open komma window");

        cx.activate(true);
        crate::tray::capture_main_window();
    });
}

fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-VariableFont_wght.ttf")),
        Cow::Borrowed(include_bytes!(
            "../assets/fonts/LibreBaskerville-VariableFont.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../assets/fonts/LibreBaskerville-Italic-VariableFont.ttf"
        )),
        Cow::Borrowed(include_bytes!("../assets/fonts/PaperMono-Regular.ttf")),
    ];
    cx.text_system()
        .add_fonts(fonts)
        .expect("failed to load bundled fonts");
}

fn with_root(cx: &mut App, f: impl FnOnce(&mut RootView, &mut gpui::Context<RootView>)) {
    let handle = cx.global::<RootHandle>().0.clone();
    let _ = handle.update(cx, f);
}

fn register_action_handlers(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| {
        with_root(cx, |root, _| root.flush_pending_saves());
        crate::tray::shutdown();
        cx.quit();
    });
    cx.on_action(|_: &ToggleTheme, cx| {
        with_root(cx, |root, cx| root.toggle_theme(cx));
    });
    cx.on_action(|_: &ToggleSidebar, cx| {
        with_root(cx, |root, cx| root.toggle_sidebar(cx));
    });
    cx.on_action(|_: &ToggleTranscript, cx| {
        with_root(cx, |root, cx| root.toggle_transcript(cx));
    });
    cx.on_action(|_: &ToggleSettings, cx| {
        with_root(cx, |root, cx| root.toggle_settings(cx));
    });
    cx.on_action(|_: &ShowHome, cx| {
        with_root(cx, |root, cx| root.open_or_focus(TabTarget::Home, cx));
    });
    cx.on_action(|_: &ShowModels, cx| {
        with_root(cx, |root, cx| root.open_or_focus(TabTarget::Models, cx));
    });
    cx.on_action(|_: &NewMeeting, cx| {
        with_root(cx, |root, cx| root.create_and_open_meeting(cx));
    });
    cx.on_action(|_: &CloseTab, cx| {
        with_root(cx, |root, cx| root.close_active_tab(cx));
    });
    cx.on_action(|_: &Undo, cx| {
        with_root(cx, |root, cx| root.undo(cx));
    });
    cx.on_action(|_: &Redo, cx| {
        with_root(cx, |root, cx| root.redo(cx));
    });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewMeeting, None),
        KeyBinding::new("ctrl-w", CloseTab, None),
        KeyBinding::new("ctrl-\\", ToggleSidebar, None),
        KeyBinding::new("ctrl-shift-t", ToggleTheme, None),
        KeyBinding::new("ctrl-j", ToggleTranscript, None),
        KeyBinding::new("ctrl-z", Undo, None),
        KeyBinding::new("ctrl-shift-z", Redo, None),
    ]);
}
