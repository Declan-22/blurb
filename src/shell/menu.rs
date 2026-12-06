//! Top-bar menu model (ported directly from Peeklet).

use gpui::{Action, SharedString};

use super::actions::{
    CloseTab, NewMeeting, Quit, Redo, ShowHome, ShowModels, ToggleSettings, ToggleSidebar,
    ToggleTheme, ToggleTranscript, Undo,
};

pub struct Menu {
    pub label: SharedString,
    pub items: Vec<MenuItem>,
}

pub struct MenuEntry {
    pub label: SharedString,
    pub shortcut: Option<SharedString>,
    pub action: Box<dyn Action>,
}

pub enum MenuItem {
    Separator,
    Entry(MenuEntry),
}

impl MenuEntry {
    pub fn new(label: impl Into<SharedString>, action: impl Action + Clone + 'static) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            action: Box::new(action),
        }
    }
}

impl MenuItem {
    pub fn entry(label: impl Into<SharedString>, action: impl Action + Clone + 'static) -> Self {
        Self::Entry(MenuEntry::new(label, action))
    }

    pub fn separator() -> Self {
        Self::Separator
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        if let Self::Entry(ref mut entry) = self {
            entry.shortcut = Some(shortcut.into());
        }
        self
    }
}

pub fn default_menus() -> Vec<Menu> {
    vec![
        Menu {
            label: "File".into(),
            items: vec![
                MenuItem::entry("New Meeting", NewMeeting).shortcut("Ctrl+N"),
                MenuItem::separator(),
                MenuItem::entry("Close Tab", CloseTab).shortcut("Ctrl+W"),
                MenuItem::separator(),
                MenuItem::entry("Quit", Quit),
            ],
        },
        Menu {
            label: "Edit".into(),
            items: vec![
                MenuItem::entry("Undo", Undo).shortcut("Ctrl+Z"),
                MenuItem::entry("Redo", Redo).shortcut("Ctrl+Shift+Z"),
            ],
        },
        Menu {
            label: "View".into(),
            items: vec![
                MenuItem::entry("Home", ShowHome),
                MenuItem::entry("Local Models", ShowModels),
                MenuItem::separator(),
                MenuItem::entry("Toggle Sidebar", ToggleSidebar).shortcut("Ctrl+\\"),
                MenuItem::entry("Toggle Transcript", ToggleTranscript).shortcut("Ctrl+J"),
                MenuItem::separator(),
                MenuItem::entry("Toggle Theme", ToggleTheme).shortcut("Ctrl+Shift+T"),
                MenuItem::entry("Settings", ToggleSettings),
            ],
        },
    ]
}
