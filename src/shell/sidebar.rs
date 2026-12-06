//! Left navigation sidebar: Home, Models, and customizable Spaces -> Folders hierarchy.

use gpui::{AnyElement, FontWeight, MouseButton, WeakEntity, div, prelude::*, px, rgba, svg};

use super::root::RootView;
use crate::icons::{ICON_CPU, ICON_HOME, ICON_PLUS, icon_by_name};
use crate::persist::{FolderRecord, SpaceRecord, TabTarget};
use crate::theme::{FONT_UI, Theme, rem};

pub const SIDEBAR_WIDTH: f32 = 224.0;

pub fn render_sidebar(
    t: &Theme,
    root: WeakEntity<RootView>,
    active_target: Option<TabTarget>,
    spaces: &[SpaceRecord],
    folders: &[FolderRecord],
) -> AnyElement {
    let t_copy = *t;

    div()
        .id("sidebar")
        .w(rem(SIDEBAR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgba(t.bg_sunken))
        .border_r_1()
        .border_color(rgba(t.border_color))
        .px(rem(8.))
        .py(rem(10.))
        // Top nav: Home + Models
        .child(
            div()
                .flex()
                .flex_col()
                .gap(rem(2.))
                .child(render_nav_row(
                    "nav-home",
                    "Home",
                    ICON_HOME,
                    t.text_secondary,
                    active_target == Some(TabTarget::Home),
                    t,
                    {
                        let root = root.clone();
                        move |cx| {
                            let _ = root.update(cx, |r, cx| r.open_or_focus(TabTarget::Home, cx));
                        }
                    },
                ))
                .child(render_nav_row(
                    "nav-models",
                    "Models",
                    ICON_CPU,
                    t.text_secondary,
                    active_target == Some(TabTarget::Models),
                    t,
                    {
                        let root = root.clone();
                        move |cx| {
                            let _ = root.update(cx, |r, cx| r.open_or_focus(TabTarget::Models, cx));
                        }
                    },
                )),
        )
        // Spaces header
        .child(
            div()
                .mt(rem(18.))
                .mb(rem(4.))
                .px(rem(8.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(11.5))
                        .text_color(rgba(t.text_muted))
                        .child("Spaces"),
                )
                .child(
                    div()
                        .id("add-space-btn")
                        .w(rem(20.))
                        .h(rem(20.))
                        .rounded(rem(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(t.bg_hover)))
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| r.create_space_quick(cx));
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(ICON_PLUS)
                                .w(rem(12.))
                                .h(rem(12.))
                                .text_color(rgba(t.text_muted)),
                        ),
                ),
        )
        // Spaces + nested Folders list
        .child(
            div()
                .id("sidebar-spaces-scroll")
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(rem(2.))
                .children(spaces.iter().map(|space| {
                    let space_id = space.id;
                    let space_folders: Vec<&FolderRecord> =
                        folders.iter().filter(|f| f.space_id == space_id).collect();
                    let is_space_active = active_target == Some(TabTarget::Space(space_id));
                    let space_color = if space.color == 0 {
                        t_copy.text_secondary
                    } else {
                        space.color
                    };

                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(1.))
                        .child(
                            div()
                                .id(format!("space-row-{space_id}"))
                                .group(format!("space-grp-{space_id}"))
                                .h(rem(30.))
                                .px(rem(8.))
                                .rounded(rem(7.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(8.))
                                .cursor_pointer()
                                .bg(rgba(if is_space_active {
                                    t_copy.bg_active
                                } else {
                                    0x00000000
                                }))
                                .hover(|s| {
                                    s.bg(rgba(if is_space_active {
                                        t_copy.bg_active
                                    } else {
                                        t_copy.bg_hover
                                    }))
                                })
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.open_or_focus(TabTarget::Space(space_id), cx)
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .child(
                                    svg()
                                        .data(icon_by_name(&space.icon))
                                        .w(rem(15.))
                                        .h(rem(15.))
                                        .flex_shrink_0()
                                        .text_color(rgba(space_color)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .font_family(FONT_UI)
                                        .font_weight(if is_space_active {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_size(rem(13.))
                                        .text_color(rgba(t_copy.text_primary))
                                        .child(space.name.clone()),
                                )
                                .child(
                                    div()
                                        .id(format!("add-folder-in-{space_id}"))
                                        .w(rem(18.))
                                        .h(rem(18.))
                                        .rounded(rem(4.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .opacity(0.0)
                                        .group_hover(format!("space-grp-{space_id}"), |s| {
                                            s.opacity(1.0)
                                        })
                                        .hover(|s| s.bg(rgba(t_copy.bg_elevated)))
                                        .on_mouse_down(MouseButton::Left, {
                                            let root = root.clone();
                                            move |_, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.create_folder_quick(space_id, cx)
                                                });
                                                cx.stop_propagation();
                                            }
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_PLUS)
                                                .w(rem(11.))
                                                .h(rem(11.))
                                                .text_color(rgba(t_copy.text_muted)),
                                        ),
                                ),
                        )
                        .children(space_folders.into_iter().map(|folder| {
                            let fid = folder.id;
                            let is_active = active_target == Some(TabTarget::Folder(fid));
                            let fcol = if folder.color == 0 {
                                t_copy.text_secondary
                            } else {
                                folder.color
                            };

                            div()
                                .id(format!("folder-row-{fid}"))
                                .h(rem(28.))
                                .pl(rem(22.))
                                .pr(rem(8.))
                                .rounded(rem(7.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(8.))
                                .cursor_pointer()
                                .bg(rgba(if is_active {
                                    t_copy.bg_active
                                } else {
                                    0x00000000
                                }))
                                .hover(|s| {
                                    s.bg(rgba(if is_active {
                                        t_copy.bg_active
                                    } else {
                                        t_copy.bg_hover
                                    }))
                                })
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.open_or_focus(TabTarget::Folder(fid), cx)
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .child(
                                    svg()
                                        .data(icon_by_name(&folder.icon))
                                        .w(rem(14.))
                                        .h(rem(14.))
                                        .flex_shrink_0()
                                        .text_color(rgba(fcol)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .font_family(FONT_UI)
                                        .font_weight(if is_active {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_size(rem(12.5))
                                        .text_color(rgba(if is_active {
                                            t_copy.text_primary
                                        } else {
                                            t_copy.text_secondary
                                        }))
                                        .child(folder.name.clone()),
                                )
                        }))
                })),
        )
        .into_any_element()
}

fn render_nav_row(
    id: &'static str,
    label: &'static str,
    icon: &'static [u8],
    icon_color: u32,
    is_active: bool,
    t: &Theme,
    on_click: impl Fn(&mut gpui::App) + 'static,
) -> AnyElement {
    let t_bg = if is_active { t.bg_active } else { 0x00000000 };
    let t_hover = if is_active { t.bg_active } else { t.bg_hover };

    div()
        .id(id)
        .h(rem(30.))
        .px(rem(8.))
        .rounded(rem(7.))
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(8.))
        .cursor_pointer()
        .bg(rgba(t_bg))
        .hover(|s| s.bg(rgba(t_hover)))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            on_click(cx);
            cx.stop_propagation();
        })
        .child(
            svg()
                .data(icon)
                .w(rem(15.))
                .h(rem(15.))
                .flex_shrink_0()
                .text_color(rgba(icon_color)),
        )
        .child(
            div()
                .font_family(FONT_UI)
                .font_weight(if is_active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_size(rem(13.))
                .text_color(rgba(t.text_primary))
                .child(label),
        )
        .into_any_element()
}
