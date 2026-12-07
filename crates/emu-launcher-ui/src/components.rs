// SPDX-License-Identifier: AGPL-3.0-only
//! Stateless styled elements. Each takes the theme explicitly so it can be
//! used from any render function.

use crate::Theme;
use gpui::{prelude::*, *};
use std::cell::RefCell;

struct ActiveScrollDrag {
    id: ElementId,
    grab_offset: f32,
    thumb_h: f32,
}

thread_local! {
    static ACTIVE_SCROLL_DRAG: RefCell<Option<ActiveScrollDrag>> = const { RefCell::new(None) };
}

/// A bordered card. Put a [`card_header`] and a [`card_body`] inside.
pub fn card(t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(t.radius))
        .bg(rgb(t.bg_card))
        .border_1()
        .border_color(rgb(t.border))
}

/// The tinted title strip at the top of a card. Add actions as children;
/// they are placed after the title, so use `.child(div().flex_1())` to push
/// them to the right edge.
pub fn card_header(t: &Theme, title: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .h(px(38.))
        .px(px(12.))
        .gap(px(8.))
        .bg(rgb(t.bg_card_alt))
        .flex()
        .items_center()
        .child(section_title(t, title))
}

/// Padded card content area.
pub fn card_body() -> Div {
    div().p(px(12.)).flex().flex_col().gap(px(8.))
}

pub fn section_title(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.gold))
        .child(text.into())
}

pub fn field_label(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(t.text_dim))
        .mb(px(3.))
        .child(text.into())
}

/// A labelled form field: label above `control`.
pub fn field(t: &Theme, label: impl Into<SharedString>, control: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(field_label(t, label))
        .child(control)
}

/// A read-only value styled like an input.
pub fn value_box(t: &Theme, value: impl Into<SharedString>) -> Div {
    div()
        .px(px(9.))
        .py(px(6.))
        .rounded(px(t.radius))
        .bg(rgb(t.bg_input))
        .border_1()
        .border_color(rgb(t.border))
        .text_size(px(13.))
        .text_color(rgb(t.text_main))
        .truncate()
        .child(value.into())
}

pub fn nav_tab(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (t.nav_active, t.text_main)
    } else {
        (t.bg_header, t.text_dim)
    };
    let (hover_bg, hover_fg) = (t.nav_hover, t.text_main);
    div()
        .id(id)
        .cursor_pointer()
        .px(px(16.))
        .h_full()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .when(!active, |s| {
            s.hover(move |s| s.bg(rgb(hover_bg)).text_color(rgb(hover_fg)))
        })
        .child(label.into())
}

/// The regular action button.
pub fn button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let hover = t.button_hover;
    div()
        .id(id)
        .cursor_pointer()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(t.radius))
        .bg(rgb(t.button))
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.text_main))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(rgb(hover)))
        .child(label.into())
}

/// A compact button for card header strips.
pub fn header_button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let hover = t.border;
    div()
        .id(id)
        .cursor_pointer()
        .px(px(9.))
        .py(px(3.))
        .rounded(px(t.radius))
        .bg(rgb(t.bg_card))
        .text_size(px(11.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.text_dim))
        .hover(move |s| s.bg(rgb(hover)))
        .child(label.into())
}

/// The large accent-colored play button.
pub fn play_button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let hover = t.accent_hover;
    div()
        .id(id)
        .cursor_pointer()
        .px(px(26.))
        .py(px(10.))
        .rounded(px(t.radius))
        .bg(rgb(t.accent))
        .text_size(px(14.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.on_accent))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(rgb(hover)))
        .child(label.into())
}

/// A pager button. Disabled buttons are dimmed and ignore hover.
pub fn page_button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    disabled: bool,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (t.accent, t.on_accent)
    } else if disabled {
        (t.bg_card_alt, t.text_muted)
    } else {
        (t.bg_card, t.text_dim)
    };
    let hover = t.border;
    div()
        .id(id)
        .min_w(px(26.))
        .h(px(24.))
        .px(px(6.))
        .rounded(px(t.radius))
        .bg(rgb(bg))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(fg))
        .flex()
        .items_center()
        .justify_center()
        .when(!active && !disabled, |s| {
            s.cursor_pointer().hover(move |s| s.bg(rgb(hover)))
        })
        .child(label.into())
}

/// One option of a segmented choice.
pub fn segment_button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let (bg, fg, border) = if active {
        (t.accent, t.on_accent, t.accent)
    } else {
        (t.bg_input, t.text_dim, t.border)
    };
    div()
        .id(id)
        .cursor_pointer()
        .flex_1()
        .py(px(6.))
        .rounded(px(t.radius))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .text_size(px(11.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(fg))
        .flex()
        .items_center()
        .justify_center()
        .child(label.into())
}

/// A link-colored quick action.
pub fn chip_button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let hover = t.border;
    div()
        .id(id)
        .cursor_pointer()
        .px(px(10.))
        .py(px(5.))
        .rounded(px(t.radius))
        .bg(rgb(t.bg_card_alt))
        .border_1()
        .border_color(rgb(t.border))
        .text_size(px(12.))
        .text_color(rgb(t.link))
        .hover(move |s| s.bg(rgb(hover)))
        .child(label.into())
}

/// `FEAT(scope)`: the Conventional Commit badge of a changelog entry.
pub fn commit_badge(t: &Theme, kind: &str, scope: &str) -> Div {
    let (bg, fg) = t.commit_badge(kind);
    let label = match (kind.is_empty(), scope.is_empty()) {
        (true, _) => "COMMIT".to_string(),
        (false, true) => kind.to_ascii_uppercase(),
        (false, false) => format!("{}({scope})", kind.to_ascii_uppercase()),
    };
    div()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(t.radius))
        .bg(rgb(bg))
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(fg))
        .child(label)
}

/// A small colored dot followed by a label, as used in status pills.
pub fn status_dot(color: u32) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(rgb(color))
}

/// A bordered list row for changelog entries and option rows.
pub fn list_row(t: &Theme) -> Div {
    div()
        .px(px(11.))
        .py(px(8.))
        .rounded(px(t.radius))
        .bg(rgb(t.bg_card_alt))
        .border_1()
        .border_color(rgb(t.border))
        .flex()
        .flex_col()
        .gap(px(4.))
}

/// Linearly interpolate between two `0xRRGGBB` colors at `t` in `0.0..=1.0`.
fn lerp_rgb(from: u32, to: u32, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let lerp_ch = |shift: u32| -> u32 {
        let a = ((from >> shift) & 0xff) as f32;
        let b = ((to >> shift) & 0xff) as f32;
        (a + (b - a) * t).round().clamp(0.0, 255.0) as u32
    };
    rgb((lerp_ch(16) << 16) | (lerp_ch(8) << 8) | lerp_ch(0))
}

/// An animated checkbox square with smooth check/uncheck color fill and checkmark transition.
///
/// Pass `generation = 0` on initial render (no startup animation), and increment
/// `generation` on each user toggle to trigger the transition.
pub fn checkbox_animated(
    t: &Theme,
    id: impl AsRef<str>,
    checked: bool,
    generation: u64,
) -> AnyElement {
    if generation == 0 {
        return checkbox(t, checked).into_any_element();
    }
    let radius = t.radius;
    let bg_off = t.bg_input;
    let border_off = t.border_hover;
    let accent = t.accent;
    let on_accent = t.on_accent;
    let duration = std::time::Duration::from_millis(if checked { 160 } else { 140 });
    let anim_id = SharedString::from(format!("{}-{}", id.as_ref(), generation));

    div()
        .size(px(15.))
        .flex_none()
        .rounded(px(radius))
        .border_1()
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .justify_center()
        .with_animation(
            anim_id,
            Animation::new(duration).with_easing(ease_out_quint()),
            move |el, delta| {
                let progress = if checked { delta } else { 1.0 - delta };
                let bg = lerp_rgb(bg_off, accent, progress);
                let border = lerp_rgb(border_off, accent, progress);
                let check_size = 7.0 + 4.0 * progress;
                let mut check_color = rgb(on_accent);
                check_color.a = progress;
                el.bg(bg)
                    .border_color(border)
                    .text_size(px(check_size))
                    .text_color(check_color)
                    .when(progress > 0.05, |s| s.child("\u{2713}"))
            },
        )
        .into_any_element()
}

/// A checkbox square; wrap it with a clickable row to toggle it.
pub fn checkbox(t: &Theme, checked: bool) -> Div {
    let (bg, border) = if checked {
        (t.accent, t.accent)
    } else {
        (t.bg_input, t.border_hover)
    };
    div()
        .size(px(15.))
        .flex_none()
        .rounded(px(t.radius))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.on_accent))
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |s| s.child("\u{2713}"))
}

/// A monospace tag naming where something is implemented or read.
pub fn source_tag(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(t.radius))
        .bg(rgb(t.bg_input))
        .font_family("Consolas")
        .text_size(px(11.))
        .text_color(rgb(t.link))
        .child(text.into())
}

/// A gold category heading inside a scrolling list.
pub fn category_heading(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .pt(px(10.))
        .pb(px(2.))
        .px(px(4.))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(t.gold))
        .child(text.into())
}

/// A dark console box for command output and logs.
pub fn console_box(t: &Theme) -> Div {
    div()
        .p(px(10.))
        .rounded(px(t.radius))
        .bg(rgb(t.bg_console))
        .border_1()
        .border_color(rgb(t.border))
        .font_family("Consolas")
        .text_size(px(12.))
        .text_color(rgb(t.text_dim))
        .flex()
        .flex_col()
        .gap(px(2.))
        .overflow_hidden()
}

/// Page numbers for a pager: the first and last page, the current page and
/// its neighbours, with `None` where pages are skipped. Pages are zero-based.
pub fn page_window(current: usize, total: usize) -> Vec<Option<usize>> {
    let mut pages = Vec::new();
    for page in 0..total {
        let near = page.abs_diff(current) <= 1;
        if page == 0 || page + 1 == total || near {
            pages.push(Some(page));
        } else if pages.last().is_some_and(Option::is_some) {
            pages.push(None);
        }
    }
    pages
}

/// A themed vertical scrollbar paired with a GPUI [`ScrollHandle`].
///
/// Place it as a right-hand sibling of a `.overflow_y_scroll().track_scroll(&handle)`
/// container inside a `flex().flex_row()` wrapper. Clicking anywhere on the track
/// jumps to that position, and dragging the thumb or track scrolls smoothly; the
/// thumb hides automatically when all content fits.
pub fn vertical_scrollbar(
    t: &Theme,
    id: impl Into<ElementId>,
    handle: ScrollHandle,
) -> Stateful<Div> {
    let elem_id: ElementId = id.into();
    let bounds = handle.bounds();
    let max_offset = handle.max_offset();
    let viewport_h = f32::from(bounds.size.height).max(0.0);
    let max_y = f32::from(max_offset.height).max(0.0);
    let scroll_y = (-f32::from(handle.offset().y)).clamp(0.0, max_y);

    let track_h = (viewport_h - 8.0).max(0.0);
    let show_thumb = max_y > 1.0 && track_h > 0.0;
    let (thumb_top, thumb_h) = if show_thumb {
        let content_h = viewport_h + max_y;
        let thumb_h = ((viewport_h / content_h) * track_h).clamp(24.0, track_h);
        let travel = (track_h - thumb_h).max(0.0);
        let top = if max_y > 0.0 {
            (scroll_y / max_y) * travel
        } else {
            0.0
        };
        (top, thumb_h)
    } else {
        (0.0, 0.0)
    };

    let is_dragging = ACTIVE_SCROLL_DRAG.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|drag| drag.id == elem_id)
    });

    let mut track = div()
        .id(elem_id.clone())
        .flex_none()
        .w(px(10.))
        .h_full()
        .py(px(4.))
        .px(px(2.))
        .bg(rgb(t.bg_card_alt))
        .border_l_1()
        .border_color(rgb(t.border))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .relative();

    if show_thumb {
        let thumb_bg = if is_dragging { t.accent } else { t.text_muted };
        let drag_id = elem_id.clone();
        let drag_handle = handle.clone();
        let interaction = canvas(
            |_bounds, _window, _cx| (),
            move |track_bounds, _, window, _cx| {
                let down_id = drag_id.clone();
                let down_handle = drag_handle.clone();
                window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || ev.button != MouseButton::Left
                        || !track_bounds.contains(&ev.position)
                    {
                        return;
                    }
                    let max_y = f32::from(down_handle.max_offset().height).max(0.0);
                    if max_y <= 0.0 {
                        return;
                    }
                    let track_top = f32::from(track_bounds.origin.y) + 4.0;
                    let track_h = (f32::from(track_bounds.size.height) - 8.0).max(1.0);
                    let vh = f32::from(down_handle.bounds().size.height).max(1.0);
                    let cur_thumb_h = ((vh / (vh + max_y)) * track_h).clamp(24.0, track_h);
                    let travel = (track_h - cur_thumb_h).max(0.0);
                    let cur_scroll_y = (-f32::from(down_handle.offset().y)).clamp(0.0, max_y);
                    let cur_thumb_top = (cur_scroll_y / max_y) * travel;
                    let click_y = f32::from(ev.position.y) - track_top;

                    let grab_offset =
                        if click_y >= cur_thumb_top && click_y <= cur_thumb_top + cur_thumb_h {
                            click_y - cur_thumb_top
                        } else {
                            let half = cur_thumb_h * 0.5;
                            if travel > 0.0 {
                                let desired = (click_y - half).clamp(0.0, travel);
                                down_handle
                                    .set_offset(point(px(0.), px(-((desired / travel) * max_y))));
                            }
                            half
                        };

                    ACTIVE_SCROLL_DRAG.with(|cell| {
                        *cell.borrow_mut() = Some(ActiveScrollDrag {
                            id: down_id.clone(),
                            grab_offset,
                            thumb_h: cur_thumb_h,
                        });
                    });
                    cx.stop_propagation();
                    window.refresh();
                });

                let move_id = drag_id.clone();
                let move_handle = drag_handle.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let active = ACTIVE_SCROLL_DRAG.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .filter(|d| d.id == move_id)
                            .map(|d| (d.grab_offset, d.thumb_h))
                    });
                    let Some((grab_offset, saved_thumb_h)) = active else {
                        return;
                    };
                    if ev.pressed_button != Some(MouseButton::Left) {
                        ACTIVE_SCROLL_DRAG.with(|cell| *cell.borrow_mut() = None);
                        window.refresh();
                        return;
                    }
                    let max_y = f32::from(move_handle.max_offset().height).max(0.0);
                    let track_top = f32::from(track_bounds.origin.y) + 4.0;
                    let track_h = (f32::from(track_bounds.size.height) - 8.0).max(1.0);
                    let travel = (track_h - saved_thumb_h).max(0.0);
                    if max_y > 0.0 && travel > 0.0 {
                        let desired =
                            (f32::from(ev.position.y) - track_top - grab_offset).clamp(0.0, travel);
                        move_handle.set_offset(point(px(0.), px(-((desired / travel) * max_y))));
                        window.refresh();
                    }
                    cx.stop_propagation();
                });

                let up_id = drag_id.clone();
                window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, _cx| {
                    if phase != DispatchPhase::Bubble || ev.button != MouseButton::Left {
                        return;
                    }
                    let cleared = ACTIVE_SCROLL_DRAG.with(|cell| {
                        let mut borrow = cell.borrow_mut();
                        if borrow.as_ref().is_some_and(|d| d.id == up_id) {
                            *borrow = None;
                            true
                        } else {
                            false
                        }
                    });
                    if cleared {
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .inset_0();

        track = track
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .left(px(2.))
                    .right(px(2.))
                    .top(px(4. + thumb_top))
                    .h(px(thumb_h))
                    .rounded(px(3.))
                    .bg(rgb(thumb_bg))
                    .hover(|s| s.bg(rgb(t.accent))),
            )
            .child(interaction);
    }
    track
}

#[cfg(test)]
mod tests {
    use super::page_window;

    #[test]
    fn pager_elides_distant_pages() {
        assert_eq!(page_window(0, 1), [Some(0)]);
        assert_eq!(page_window(0, 21), [Some(0), Some(1), None, Some(20)]);
        assert_eq!(
            page_window(10, 21),
            [Some(0), None, Some(9), Some(10), Some(11), None, Some(20)]
        );
        assert_eq!(page_window(2, 4), [Some(0), Some(1), Some(2), Some(3)]);
        assert!(page_window(0, 0).is_empty());
    }
}
