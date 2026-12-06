// SPDX-License-Identifier: AGPL-3.0-only
//! The launcher window frame: header, accent rule, body and play bar.

use crate::{Theme, components::status_dot};
use emu_launcher_core::Brand;
use gpui::{prelude::*, *};
use std::path::Path;

/// The full-window container. Add [`header`], [`accent_rule`], a body and
/// [`footer`] as children in that order.
pub fn window_root(t: &Theme) -> Div {
    div()
        .size_full()
        .bg(rgb(t.bg_dark))
        .text_color(rgb(t.text_main))
        .font_family("Segoe UI")
        .flex()
        .flex_col()
}

/// Header with the emblem and brand on the left, `tabs` after it and
/// `status` aligned right.
pub fn header(
    t: &Theme,
    brand: &Brand,
    emblem: impl IntoElement,
    tabs: impl IntoElement,
    status: impl IntoElement,
) -> Div {
    div()
        .flex_none()
        .h(px(74.))
        .pl(px(18.))
        .pr(px(18.))
        .bg(rgb(t.bg_header))
        .flex()
        .items_center()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(emblem)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(19.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(t.text_main))
                                .child(brand.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(t.gold))
                                .child(brand.subtitle.clone()),
                        ),
                ),
        )
        .child(div().h_full().ml(px(34.)).flex().child(tabs))
        .child(div().flex_1())
        .child(status)
}

/// A square badge with initials, used when no emblem image is available.
pub fn initials_emblem(t: &Theme, initials: impl Into<SharedString>) -> Div {
    div()
        .size(px(44.))
        .flex_none()
        .rounded(px(t.radius))
        .bg(rgb(t.accent))
        .text_color(rgb(t.on_accent))
        .text_size(px(17.))
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(initials.into())
}

/// Renders a 44x44 rounded emblem image (PNG/WebP/JPEG recommended for GPUI),
/// falling back to [`initials_emblem`] if `path` does not exist.
pub fn image_emblem(
    t: &Theme,
    path: &Path,
    fallback_initials: impl Into<SharedString>,
) -> AnyElement {
    if path.exists() {
        div()
            .size(px(44.))
            .flex_none()
            .rounded(px(t.radius))
            .overflow_hidden()
            .bg(rgb(t.bg_card_alt))
            .border_1()
            .border_color(rgb(t.border))
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(path.to_path_buf())
                    .size(px(40.))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    } else {
        initials_emblem(t, fallback_initials).into_any_element()
    }
}

/// Applies a `.ico` file as both the small (titlebar) and big (taskbar / Alt-Tab)
/// window icon for the top-level window matching `window_title` on Windows.
///
/// Call this right after `cx.open_window(...)`. Returns `true` if the icon was
/// loaded and applied, or `false` on non-Windows platforms / if the file or
/// window was not found.
#[cfg(windows)]
pub fn apply_window_icon(icon_path: &Path, window_title: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, LoadImageW,
        SendMessageW, WM_SETICON,
    };

    if !icon_path.exists() {
        return false;
    }
    let path_wide: Vec<u16> = icon_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let title_wide: Vec<u16> = window_title
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: Null-terminated UTF-16 strings passed to standard Win32 APIs.
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title_wide.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        let big = LoadImageW(
            std::ptr::null_mut(),
            path_wide.as_ptr(),
            IMAGE_ICON,
            32,
            32,
            LR_LOADFROMFILE | LR_DEFAULTSIZE,
        );
        let small = LoadImageW(
            std::ptr::null_mut(),
            path_wide.as_ptr(),
            IMAGE_ICON,
            16,
            16,
            LR_LOADFROMFILE,
        );
        if !big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
        }
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
        }
        !big.is_null() || !small.is_null()
    }
}

/// No-op on non-Windows platforms.
#[cfg(not(windows))]
pub fn apply_window_icon(_icon_path: &Path, _window_title: &str) -> bool {
    false
}

/// Right-hand header status: a clickable pill with a colored dot and a
/// detail line below it.
pub fn header_status(
    t: &Theme,
    id: impl Into<ElementId>,
    dot: u32,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    detail: impl IntoElement,
) -> Div {
    let hover = t.border;
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(4.))
        .child(
            div()
                .id(id)
                .cursor_pointer()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(t.radius))
                .bg(rgb(t.bg_card_alt))
                .hover(move |s| s.bg(rgb(hover)))
                .on_click(on_click)
                .flex()
                .items_center()
                .gap(px(7.))
                .child(status_dot(dot))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(t.text_main))
                        .child(label.into()),
                ),
        )
        .child(detail)
}

/// The 2 px accent line under the header.
pub fn accent_rule(t: &Theme) -> Div {
    div().flex_none().h(px(2.)).w_full().bg(rgb(t.accent))
}

/// The page area between the header and the footer.
pub fn body() -> Div {
    div()
        .flex_1()
        .min_h_0()
        .px(px(16.))
        .py(px(14.))
        .flex()
        .flex_col()
}

/// The always-visible bottom bar: status text on the left, `actions` right.
pub fn footer(t: &Theme, status: impl Into<SharedString>, actions: impl IntoElement) -> Div {
    div()
        .flex_none()
        .h(px(62.))
        .px(px(16.))
        .bg(rgb(t.bg_header))
        .border_t_1()
        .border_color(rgb(t.border))
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(11.5))
                .text_color(rgb(t.text_dim))
                .truncate()
                .child(status.into()),
        )
        .child(div().flex().items_center().gap(px(8.)).child(actions))
}
