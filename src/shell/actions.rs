use gpui::{WeakEntity, actions};

use super::root::RootView;

actions!(
    blurb,
    [
        Quit,
        ToggleTheme,
        ToggleSidebar,
        ToggleTranscript,
        ToggleSettings,
        ShowHome,
        ShowModels,
        NewMeeting,
        CloseTab,
        Undo,
        Redo,
    ]
);

pub struct RootHandle(pub WeakEntity<RootView>);

impl gpui::Global for RootHandle {}
