//! Left navigation sidebar: Home, Models, and customizable Spaces -> Folders hierarchy
//! with smooth hover fades and slash-menu-styled item dropdowns (`...` or right-click).

use std::collections::HashMap;

use gpui::{
    AnyElement, FontWeight, MouseButton, PathBuilder, ScrollHandle, WeakEntity, Window, canvas,
    deferred, div, point, prelude::*, px, rgba, svg,
};

use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use super::tooltip::render_anchored_tooltip;
use crate::icons::{
    ICON_CPU, ICON_FOLDER_ADD, ICON_HOME, ICON_MORE_HORIZONTAL, ICON_PLUS, ICON_RENAME,
    ICON_SPEAKERS, ICON_TRASH, icon_by_name,
};
use crate::persist::{FolderRecord, SpaceRecord, TabTarget};
use crate::theme::{FONT_UI, Theme, WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};

pub const SIDEBAR_WIDTH: f32 = 224.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMenuTarget {
    Space(i64),
    Folder(i64),
}

#[derive(Clone, Copy, Debug)]
pub struct SidebarItemMenu {
    pub target: SidebarMenuTarget,
    pub x: f32,
    pub y: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn render_sidebar(
    t: &Theme,
    root: WeakEntity<RootView>,
    scroll_handle: &ScrollHandle,
    active_target: Option<TabTarget>,
    open_menu_target: Option<SidebarMenuTarget>,
    spaces: &[SpaceRecord],
    folders: &[FolderRecord],
    fades: &HashMap<String, f32>,
    tooltip_display: Option<&str>,
    tooltip_progress: f32,
) -> AnyElement {
    let t_copy = *t;
    let add_space_fade = fades.get("sb-add-space").copied().unwrap_or(0.0);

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
        .px(rem(4.))
        .py(rem(8.))
        // Top nav: Home + Models
        .child(
            div()
                .flex()
                .flex_col()
                .gap(rem(2.))
                .child(render_nav_row(
                    "nav-home",
                    "sb-nav-home",
                    "Home",
                    ICON_HOME,
                    t.text_secondary,
                    active_target == Some(TabTarget::Home),
                    fades.get("sb-nav-home").copied().unwrap_or(0.0),
                    t,
                    root.clone(),
                    {
                        let root = root.clone();
                        move |cx| {
                            let _ = root.update(cx, |r, cx| r.open_or_focus(TabTarget::Home, cx));
                        }
                    },
                ))
                .child(render_nav_row(
                    "nav-models",
                    "sb-nav-models",
                    "Models",
                    ICON_CPU,
                    t.text_secondary,
                    active_target == Some(TabTarget::Models),
                    fades.get("sb-nav-models").copied().unwrap_or(0.0),
                    t,
                    root.clone(),
                    {
                        let root = root.clone();
                        move |cx| {
                            let _ = root.update(cx, |r, cx| r.open_or_focus(TabTarget::Models, cx));
                        }
                    },
                ))
                .child(render_nav_row(
                    "nav-speakers",
                    "sb-nav-speakers",
                    "Speakers",
                    ICON_SPEAKERS,
                    t.text_secondary,
                    active_target == Some(TabTarget::Speakers),
                    fades.get("sb-nav-speakers").copied().unwrap_or(0.0),
                    t,
                    root.clone(),
                    {
                        let root = root.clone();
                        move |cx| {
                            let _ =
                                root.update(cx, |r, cx| r.open_or_focus(TabTarget::Speakers, cx));
                        }
                    },
                )),
        )
        // Spaces header
        .child(
            div()
                .id("spaces-header-row")
                .group("spaces-header-grp")
                .mt(rem(16.))
                .mb(rem(4.))
                .pl(rem(6.))
                .pr(rem(4.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(11.5))
                        .text_color(rgba(t.text_secondary))
                        .child("Spaces"),
                )
                .child(
                    div()
                        .id("add-space-btn")
                        .relative()
                        .w(rem(18.))
                        .h(rem(18.))
                        .rounded(rem(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .opacity(0.0)
                        .group_hover("spaces-header-grp", |s| s.opacity(1.0))
                        .bg(rgba(with_alpha(t.bg_active, add_space_fade)))
                        .on_hover({
                            let root = root.clone();
                            move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.animate_fade(
                                        "sb-add-space",
                                        if *hovered { 1.0 } else { 0.0 },
                                        cx,
                                    );
                                    if *hovered {
                                        r.set_toolbar_tooltip_hover(Some("sb-add-space"), cx);
                                    } else {
                                        r.clear_toolbar_tooltip_hover("sb-add-space", cx);
                                    }
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.dismiss_toolbar_tooltip("sb-add-space", cx);
                                    r.open_create_space_modal(cx);
                                });
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(ICON_PLUS)
                                .w(rem(12.))
                                .h(rem(12.))
                                .text_color(rgba(lerp_rgb(
                                    t.text_secondary,
                                    t.text_primary,
                                    add_space_fade,
                                ))),
                        )
                        .when(
                            tooltip_display == Some("sb-add-space") && tooltip_progress > 0.005,
                            |el| {
                                el.child(render_anchored_tooltip(
                                    "Create Space",
                                    None,
                                    tooltip_progress,
                                    t,
                                ))
                            },
                        ),
                ),
        )
        // Spaces + nested Folders list
        .child(
            div()
                .id("sidebar-spaces-scroll")
                .track_scroll(scroll_handle)
                .on_mouse_down(MouseButton::Middle, {
                    let root_as = root.clone();
                    let scroll_as = scroll_handle.clone();
                    move |ev, _, cx| {
                        let _ = root_as.update(cx, |r, cx| {
                            r.start_autoscroll(scroll_as.clone(), ev.position, cx);
                        });
                        cx.stop_propagation();
                    }
                })
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(
                    smooth_scroll_wrapper(
                        SmoothScrollId::Sidebar,
                        scroll_handle.clone(),
                        root.clone(),
                    )
                    .flex()
                    .flex_col()
                    .gap(rem(2.))
                    .children(spaces.iter().map(|space| {
                    let space_id = space.id;
                    let space_folders: Vec<&FolderRecord> =
                        folders.iter().filter(|f| f.space_id == space_id).collect();
                    let is_space_active = active_target == Some(TabTarget::Space(space_id));
                    let is_space_menu_open =
                        open_menu_target == Some(SidebarMenuTarget::Space(space_id));
                    let space_tag = t_copy.tag_color(space.color);
                    let row_key = format!("sb-space-row-{space_id}");
                    let row_hover = fades.get(&row_key).copied().unwrap_or(0.0);
                    let row_fade = if is_space_active || is_space_menu_open {
                        1.0
                    } else {
                        row_hover
                    };
                    let closed_key = format!("sb-space-closed-{space_id}");
                    let closed_p = fades.get(&closed_key).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                    let closed_eased = closed_p * closed_p * (3.0 - 2.0 * closed_p);
                    let open_eased = 1.0 - closed_eased;
                    // Smooth 90° rotation: 0 rad = downward (expanded), -PI/2 rad = right-facing (collapsed)
                    let chevron_angle = -std::f32::consts::FRAC_PI_2 * closed_eased;
                    let folders_count = space_folders.len();
                    let full_folders_h = if folders_count == 0 {
                        0.0
                    } else {
                        folders_count as f32 * 25.0 + (folders_count.saturating_sub(1)) as f32 * 1.0
                    };
                    let more_key = format!("sb-more-space-{space_id}");
                    let more_fade = if is_space_menu_open {
                        1.0
                    } else {
                        fades.get(&more_key).copied().unwrap_or(0.0)
                    };
                    let add_f_key = format!("sb-add-folder-{space_id}");
                    let add_f_fade = fades.get(&add_f_key).copied().unwrap_or(0.0);

                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(1.))
                        .child(
                            div()
                                .id(format!("space-row-{space_id}"))
                                .group(format!("space-grp-{space_id}"))
                                .h(rem(26.))
                                .pl(rem(5.))
                                .pr(rem(4.))
                                .rounded(rem(9.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(7.))
                                .cursor_pointer()
                                .bg(rgba(with_alpha(t_copy.bg_active, row_fade)))
                                .on_hover({
                                    let root = root.clone();
                                    let row_key = row_key.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.animate_fade(
                                                &row_key,
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    }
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
                                .on_mouse_down(MouseButton::Right, {
                                    let root = root.clone();
                                    move |ev, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.toggle_sidebar_item_menu(
                                                SidebarMenuTarget::Space(space_id),
                                                ev.position.x.as_f32(),
                                                ev.position.y.as_f32(),
                                                cx,
                                            );
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .child(
                                    div()
                                        .id(format!("space-toggle-{space_id}"))
                                        .relative()
                                        .w(rem(18.))
                                        .h(rem(18.))
                                        .rounded(rem(5.))
                                        .bg(rgba(space_tag.bg))
                                        .border_1()
                                        .border_color(rgba(space_tag.border))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, {
                                            let root = root.clone();
                                            move |_, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.toggle_space_collapsed(space_id, cx)
                                                });
                                                cx.stop_propagation();
                                            }
                                        })
                                        // Space icon fades out on hover as rotating chevron fades in
                                        .when(row_hover < 0.99, |el| {
                                            el.child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .opacity(1.0 - row_hover)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(
                                                        svg()
                                                            .data(icon_by_name(&space.icon))
                                                            .w(rem(12.))
                                                            .h(rem(12.))
                                                            .text_color(rgba(space_tag.fg)),
                                                    ),
                                            )
                                        })
                                        .when(row_hover > 0.01, |el| {
                                            el.child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .opacity(row_hover)
                                                    .child(render_rotating_chevron(
                                                        chevron_angle,
                                                        space_tag.fg,
                                                    )),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .font_family(FONT_UI)
                                        .font_weight(FontWeight::NORMAL)
                                        .text_size(rem(13.))
                                        .text_color(rgba(t_copy.text_secondary))
                                        .child(space.name.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(2.))
                                        .flex_shrink_0()
                                        .opacity(if is_space_menu_open { 1.0 } else { 0.0 })
                                        .group_hover(format!("space-grp-{space_id}"), |s| {
                                            s.opacity(1.0)
                                        })
                                        // `...` options button to the left of `+`
                                        .child(
                                            div()
                                                .id(format!("more-space-{space_id}"))
                                                .relative()
                                                .w(rem(18.))
                                                .h(rem(18.))
                                                .rounded(rem(5.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .bg(rgba(with_alpha(
                                                    t_copy.bg_active_hover,
                                                    more_fade,
                                                )))
                                                .on_hover({
                                                    let root = root.clone();
                                                    let more_key = more_key.clone();
                                                    move |hovered, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.animate_fade(
                                                                &more_key,
                                                                if *hovered { 1.0 } else { 0.0 },
                                                                cx,
                                                            );
                                                            if *hovered {
                                                                r.set_toolbar_tooltip_hover(
                                                                    Some(more_key.clone()),
                                                                    cx,
                                                                );
                                                            } else {
                                                                r.clear_toolbar_tooltip_hover(
                                                                    &more_key, cx,
                                                                );
                                                            }
                                                        });
                                                    }
                                                })
                                                .on_mouse_down(MouseButton::Left, {
                                                    let root = root.clone();
                                                    let more_key = more_key.clone();
                                                    move |ev, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.dismiss_toolbar_tooltip(
                                                                &more_key, cx,
                                                            );
                                                            r.toggle_sidebar_item_menu(
                                                                SidebarMenuTarget::Space(space_id),
                                                                ev.position.x.as_f32(),
                                                                ev.position.y.as_f32(),
                                                                cx,
                                                            );
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .child(
                                                    svg()
                                                        .data(ICON_MORE_HORIZONTAL)
                                                        .w(rem(13.))
                                                        .h(rem(13.))
                                                        .text_color(rgba(lerp_rgb(
                                                            t_copy.text_secondary,
                                                            t_copy.text_primary,
                                                            more_fade,
                                                        ))),
                                                )
                                                .when(
                                                    tooltip_display == Some(more_key.as_str())
                                                        && tooltip_progress > 0.005,
                                                    |el| {
                                                        el.child(render_anchored_tooltip(
                                                            "Space Options",
                                                            None,
                                                            tooltip_progress,
                                                            &t_copy,
                                                        ))
                                                    },
                                                ),
                                        )
                                        // `+` create folder button
                                        .child(
                                            div()
                                                .id(format!("add-folder-in-{space_id}"))
                                                .relative()
                                                .w(rem(18.))
                                                .h(rem(18.))
                                                .rounded(rem(5.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .bg(rgba(with_alpha(
                                                    t_copy.bg_active_hover,
                                                    add_f_fade,
                                                )))
                                                .on_hover({
                                                    let root = root.clone();
                                                    let add_f_key = add_f_key.clone();
                                                    move |hovered, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.animate_fade(
                                                                &add_f_key,
                                                                if *hovered { 1.0 } else { 0.0 },
                                                                cx,
                                                            );
                                                            if *hovered {
                                                                r.set_toolbar_tooltip_hover(
                                                                    Some(add_f_key.clone()),
                                                                    cx,
                                                                );
                                                            } else {
                                                                r.clear_toolbar_tooltip_hover(
                                                                    &add_f_key, cx,
                                                                );
                                                            }
                                                        });
                                                    }
                                                })
                                                .on_mouse_down(MouseButton::Left, {
                                                    let root = root.clone();
                                                    let add_f_key = add_f_key.clone();
                                                    move |_, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.dismiss_toolbar_tooltip(
                                                                &add_f_key, cx,
                                                            );
                                                            r.open_create_folder_modal(space_id, cx);
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .child(
                                                    svg()
                                                        .data(ICON_PLUS)
                                                        .w(rem(12.))
                                                        .h(rem(12.))
                                                        .text_color(rgba(lerp_rgb(
                                                            t_copy.text_secondary,
                                                            t_copy.text_primary,
                                                            add_f_fade,
                                                        ))),
                                                )
                                                .when(
                                                    tooltip_display == Some(add_f_key.as_str())
                                                        && tooltip_progress > 0.005,
                                                    |el| {
                                                        el.child(render_anchored_tooltip(
                                                            "Create Folder",
                                                            None,
                                                            tooltip_progress,
                                                            &t_copy,
                                                        ))
                                                    },
                                                ),
                                        ),
                                ),
                        )
                        .when(folders_count > 0 && open_eased > 0.005, |el| {
                            el.child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(rem(full_folders_h * open_eased))
                                    .opacity(open_eased)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .relative()
                                            .top(rem(-6.0 * closed_eased))
                                            .w_full()
                                            .flex()
                                            .flex_col()
                                            .gap(rem(1.))
                                            .children(space_folders.into_iter().map(|folder| {
                            let fid = folder.id;
                            let is_active = active_target == Some(TabTarget::Folder(fid));
                            let is_folder_menu_open =
                                open_menu_target == Some(SidebarMenuTarget::Folder(fid));
                            let fcol = t_copy.tag_color(folder.color).fg;
                            let f_row_key = format!("sb-folder-row-{fid}");
                            let f_row_fade = if is_active || is_folder_menu_open {
                                1.0
                            } else {
                                fades.get(&f_row_key).copied().unwrap_or(0.0)
                            };
                            let f_more_key = format!("sb-more-folder-{fid}");
                            let f_more_fade = if is_folder_menu_open {
                                1.0
                            } else {
                                fades.get(&f_more_key).copied().unwrap_or(0.0)
                            };

                            div()
                                .id(format!("folder-row-{fid}"))
                                .group(format!("folder-grp-{fid}"))
                                .h(rem(25.))
                                .pl(rem(16.))
                                .pr(rem(4.))
                                .rounded(rem(9.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(7.))
                                .cursor_pointer()
                                .bg(rgba(with_alpha(t_copy.bg_active, f_row_fade)))
                                .on_hover({
                                    let root = root.clone();
                                    let f_row_key = f_row_key.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.animate_fade(
                                                &f_row_key,
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    }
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
                                .on_mouse_down(MouseButton::Right, {
                                    let root = root.clone();
                                    move |ev, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.toggle_sidebar_item_menu(
                                                SidebarMenuTarget::Folder(fid),
                                                ev.position.x.as_f32(),
                                                ev.position.y.as_f32(),
                                                cx,
                                            );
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
                                        .font_weight(FontWeight::NORMAL)
                                        .text_size(rem(12.5))
                                        .text_color(rgba(t_copy.text_secondary))
                                        .child(folder.name.clone()),
                                )
                                .child(
                                    div()
                                        .id(format!("more-folder-{fid}"))
                                        .relative()
                                        .w(rem(18.))
                                        .h(rem(18.))
                                        .rounded(rem(5.))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .opacity(if is_folder_menu_open { 1.0 } else { 0.0 })
                                        .group_hover(format!("folder-grp-{fid}"), |s| {
                                            s.opacity(1.0)
                                        })
                                        .bg(rgba(with_alpha(
                                            t_copy.bg_active_hover,
                                            f_more_fade,
                                        )))
                                        .on_hover({
                                            let root = root.clone();
                                            let f_more_key = f_more_key.clone();
                                            move |hovered, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.animate_fade(
                                                        &f_more_key,
                                                        if *hovered { 1.0 } else { 0.0 },
                                                        cx,
                                                    );
                                                    if *hovered {
                                                        r.set_toolbar_tooltip_hover(
                                                            Some(f_more_key.clone()),
                                                            cx,
                                                        );
                                                    } else {
                                                        r.clear_toolbar_tooltip_hover(
                                                            &f_more_key, cx,
                                                        );
                                                    }
                                                });
                                            }
                                        })
                                        .on_mouse_down(MouseButton::Left, {
                                            let root = root.clone();
                                            let f_more_key = f_more_key.clone();
                                            move |ev, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.dismiss_toolbar_tooltip(&f_more_key, cx);
                                                    r.toggle_sidebar_item_menu(
                                                        SidebarMenuTarget::Folder(fid),
                                                        ev.position.x.as_f32(),
                                                        ev.position.y.as_f32(),
                                                        cx,
                                                    );
                                                });
                                                cx.stop_propagation();
                                            }
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_MORE_HORIZONTAL)
                                                .w(rem(13.))
                                                .h(rem(13.))
                                                .text_color(rgba(lerp_rgb(
                                                    t_copy.text_secondary,
                                                    t_copy.text_primary,
                                                    f_more_fade,
                                                ))),
                                        )
                                        .when(
                                            tooltip_display == Some(f_more_key.as_str())
                                                && tooltip_progress > 0.005,
                                            |el| {
                                                el.child(render_anchored_tooltip(
                                                    "Folder Options",
                                                    None,
                                                    tooltip_progress,
                                                    &t_copy,
                                                ))
                                            },
                                        ),
                                )
                        })),
                                    ),
                            )
                        })
                })),
                ),
        )
        .into_any_element()
}

/// Crisp vector chevron rotated smoothly by `angle_rad` (`0` = downward, `-PI/2` = right-facing).
fn render_rotating_chevron(angle_rad: f32, color: u32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let scale = window.rem_size().as_f32() / 16.0;
            let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5;
            let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() * 0.5;
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let rot = |x: f32, y: f32| {
                let rx = (x * cos_a - y * sin_a) * scale;
                let ry = (x * sin_a + y * cos_a) * scale;
                point(px(cx + rx), px(cy + ry))
            };
            let mut pb = PathBuilder::stroke(px(1.5 * scale));
            pb.move_to(rot(-3.2, -1.5));
            pb.line_to(rot(0.0, 1.8));
            pb.line_to(rot(3.2, -1.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, rgba(color));
            }
        },
    )
    .size_full()
    .into_any_element()
}

/// Slash-menu-styled dropdown for Space (Create folder, Rename, Delete space)
/// and Folder (Rename, Delete folder) items, opened via `...` or right-click.
pub fn render_sidebar_item_menu(
    t: &Theme,
    root: WeakEntity<RootView>,
    menu: SidebarItemMenu,
    progress: f32,
    focused_index: Option<usize>,
    fades: &HashMap<String, f32>,
    window: &Window,
) -> AnyElement {
    let t_copy = *t;
    let opacity = progress.clamp(0.0, 1.0);
    let menu_w = 172.0_f32;
    let item_count = match menu.target {
        SidebarMenuTarget::Space(_) => 3.0,
        SidebarMenuTarget::Folder(_) => 2.0,
    };
    let menu_h = item_count * ENTRY_HEIGHT + (item_count - 1.0) * 2.0 + PANEL_PADDING_Y * 2.0 + 4.0;
    let vp = window.viewport_size();
    let max_x = (vp.width.as_f32() - menu_w - 8.0).max(8.0);
    let max_y = (vp.height.as_f32() - menu_h - 8.0).max(8.0);
    let left = menu.x.clamp(8.0, max_x);
    let top = menu.y.clamp(8.0, max_y);

    let create_fade = fades.get("sb-menu-create-folder").copied().unwrap_or(0.0);
    let rename_fade = fades.get("sb-menu-rename").copied().unwrap_or(0.0);
    let delete_fade = fades.get("sb-menu-delete").copied().unwrap_or(0.0);
    let delete_red = t.error;
    let delete_hover_bg = t.tag_colors[5].bg;

    let mut panel = div()
        .id("sidebar-item-menu")
        .occlude()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(rem(menu_w))
        .px(rem(PANEL_PADDING_X))
        .py(rem(PANEL_PADDING_Y))
        .gap(rem(2.))
        .rounded(rem(10.))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_lg()])
        .opacity(opacity)
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());

    let mut item_idx = 0usize;
    if let SidebarMenuTarget::Space(space_id) = menu.target {
        let is_focused = focused_index == Some(item_idx);
        item_idx += 1;
        panel = panel.child(
            div()
                .id("sb-menu-create-folder")
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .border_1()
                .border_color(rgba(if is_focused { t_copy.accent } else { 0x00000000 }))
                .cursor_pointer()
                .bg(rgba(with_alpha(
                    t_copy.bg_hover,
                    if is_focused { 1.0 } else { create_fade },
                )))
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(8.))
                .on_hover({
                    let root = root.clone();
                    move |hovered, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.animate_fade(
                                "sb-menu-create-folder",
                                if *hovered { 1.0 } else { 0.0 },
                                cx,
                            );
                        });
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    let root = root.clone();
                    move |_, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.close_sidebar_item_menu(cx);
                            r.open_create_folder_modal(space_id, cx);
                        });
                        cx.stop_propagation();
                    }
                })
                .child(
                    svg()
                        .data(ICON_FOLDER_ADD)
                        .w(rem(14.))
                        .h(rem(14.))
                        .flex_shrink_0()
                        .text_color(rgba(t_copy.text_secondary)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(FONT_UI)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(rgba(t_copy.text_primary))
                        .child("Create folder"),
                ),
        );
    }

    let delete_label = match menu.target {
        SidebarMenuTarget::Space(_) => "Delete space",
        SidebarMenuTarget::Folder(_) => "Delete folder",
    };

    let rename_focused = focused_index == Some(item_idx);
    item_idx += 1;
    let delete_focused = focused_index == Some(item_idx);

    panel = panel
        .child(
            div()
                .id("sb-menu-rename")
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .border_1()
                .border_color(rgba(if rename_focused { t_copy.accent } else { 0x00000000 }))
                .cursor_pointer()
                .bg(rgba(with_alpha(
                    t_copy.bg_hover,
                    if rename_focused { 1.0 } else { rename_fade },
                )))
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(8.))
                .on_hover({
                    let root = root.clone();
                    move |hovered, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.animate_fade("sb-menu-rename", if *hovered { 1.0 } else { 0.0 }, cx);
                        });
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    let root = root.clone();
                    let target = menu.target;
                    move |_, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.close_sidebar_item_menu(cx);
                            match target {
                                SidebarMenuTarget::Space(sid) => r.open_rename_space_modal(sid, cx),
                                SidebarMenuTarget::Folder(fid) => {
                                    r.open_rename_folder_modal(fid, cx)
                                }
                            }
                        });
                        cx.stop_propagation();
                    }
                })
                .child(
                    svg()
                        .data(ICON_RENAME)
                        .w(rem(14.))
                        .h(rem(14.))
                        .flex_shrink_0()
                        .text_color(rgba(t_copy.text_secondary)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(FONT_UI)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(rgba(t_copy.text_primary))
                        .child("Rename"),
                ),
        )
        .child(
            div()
                .id("sb-menu-delete")
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .border_1()
                .border_color(rgba(if delete_focused { delete_red } else { 0x00000000 }))
                .cursor_pointer()
                .bg(rgba(with_alpha(
                    delete_hover_bg,
                    if delete_focused { 1.0 } else { delete_fade },
                )))
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(8.))
                .on_hover({
                    let root = root.clone();
                    move |hovered, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.animate_fade("sb-menu-delete", if *hovered { 1.0 } else { 0.0 }, cx);
                        });
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    let root = root.clone();
                    let target = menu.target;
                    move |_, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.close_sidebar_item_menu(cx);
                            match target {
                                SidebarMenuTarget::Space(sid) => {
                                    r.open_delete_space_modal(sid, cx)
                                }
                                SidebarMenuTarget::Folder(fid) => {
                                    r.open_delete_folder_modal(fid, cx)
                                }
                            }
                        });
                        cx.stop_propagation();
                    }
                })
                .child(
                    svg()
                        .data(ICON_TRASH)
                        .w(rem(14.))
                        .h(rem(14.))
                        .flex_shrink_0()
                        .text_color(rgba(delete_red)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(FONT_UI)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(rgba(delete_red))
                        .child(delete_label),
                ),
        );

    deferred(
        div()
            .id("sidebar-item-menu-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, {
                let root = root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.close_sidebar_item_menu(cx));
                    cx.stop_propagation();
                }
            })
            .on_mouse_down(MouseButton::Right, {
                let root = root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.close_sidebar_item_menu(cx));
                    cx.stop_propagation();
                }
            })
            .child(panel),
    )
    .with_priority(1060)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_nav_row(
    id: &'static str,
    fade_key: &'static str,
    label: &'static str,
    icon: &'static [u8],
    icon_color: u32,
    is_active: bool,
    hover_fade: f32,
    t: &Theme,
    root: WeakEntity<RootView>,
    on_click: impl Fn(&mut gpui::App) + 'static,
) -> AnyElement {
    let alpha = if is_active { 1.0 } else { hover_fade };

    div()
        .id(id)
        .h(rem(26.))
        .px(rem(6.))
        .rounded(rem(9.))
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(7.))
        .cursor_pointer()
        .bg(rgba(with_alpha(t.bg_active, alpha)))
        .on_hover(move |hovered, _, cx| {
            let _ = root.update(cx, |r, cx| {
                r.animate_fade(fade_key, if *hovered { 1.0 } else { 0.0 }, cx);
            });
        })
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
                .font_weight(FontWeight::NORMAL)
                .text_size(rem(13.))
                .text_color(rgba(t.text_secondary))
                .child(label),
        )
        .into_any_element()
}
