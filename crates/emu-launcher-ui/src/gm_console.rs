// SPDX-License-Identifier: AGPL-3.0-only
//! The GM commands page: a searchable catalog, parameter fields, a command
//! line, pinned macros, a target player and an output log.
//!
//! The console does not send anything itself. It emits
//! [`GmConsoleEvent::Send`] for commands the game can deliver remotely, and
//! the host reports replies with [`GmConsole::push_output`]. Chat-only
//! commands are copied to the clipboard.

use crate::{ActiveTheme, TextInput, TextInputEvent, Theme, components::*};
use emu_launcher_core::gm::{self, Delivery, GmCommand, ParamKind, Pin};
use gpui::{prelude::*, *};
use std::path::PathBuf;

const OUTPUT_LINES: usize = 80;

pub enum GmConsoleEvent {
    /// Send these commands, in order, to `target` (the first online
    /// character when `None`).
    Send {
        commands: Vec<String>,
        target: Option<String>,
    },
    /// The user asked for a fresh list of online characters.
    RefreshTargets,
}

pub struct GmConsole {
    catalog: Vec<GmCommand>,
    remote_note: SharedString,
    search: Entity<TextInput>,
    line: Entity<TextInput>,
    selected: Option<usize>,
    selected_category: Option<String>,
    category_menu_open: bool,
    target_menu_open: bool,
    open_param_picker: Option<usize>,
    picker_search: Entity<TextInput>,
    picker_category: Option<String>,
    picker_category_open: bool,
    list_scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    picker_scroll: ScrollHandle,
    params: Vec<Entity<TextInput>>,
    pins: Vec<Pin>,
    pins_path: PathBuf,
    targets: Vec<String>,
    target: Option<String>,
    output: Vec<(String, bool)>,
    _subscriptions: Vec<Subscription>,
    _param_subscriptions: Vec<Subscription>,
}

impl EventEmitter<GmConsoleEvent> for GmConsole {}

impl GmConsole {
    /// `remote_note` explains where remote commands go; pins are stored at `pins_path`.
    pub fn new(
        cx: &mut Context<Self>,
        catalog: Vec<GmCommand>,
        remote_note: impl Into<SharedString>,
        pins_path: PathBuf,
    ) -> Self {
        let search = cx.new(|cx| {
            TextInput::new(cx, "")
                .placeholder("Search commands")
                .max_len(64)
        });
        let line = cx.new(|cx| TextInput::new(cx, "").placeholder("!command args; !next command"));
        let picker_search = cx.new(|cx| {
            TextInput::new(cx, "")
                .placeholder("Type ID or name to filter...")
                .max_len(96)
        });
        let mut subscriptions = vec![
            cx.subscribe(&search, |console, _, event, cx| {
                if matches!(event, TextInputEvent::Changed) {
                    console.category_menu_open = false;
                    console.target_menu_open = false;
                    cx.notify();
                }
            }),
            cx.subscribe(&line, |console, _, event, cx| match event {
                TextInputEvent::Changed => {
                    console.category_menu_open = false;
                    console.target_menu_open = false;
                    cx.notify();
                }
                TextInputEvent::Submitted => console.send_line(cx),
            }),
            cx.subscribe(&picker_search, |console, _, event, cx| match event {
                TextInputEvent::Changed => {
                    console.picker_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
                TextInputEvent::Submitted => console.pick_first_matching_choice(cx),
            }),
        ];
        let _ = &mut subscriptions;
        let (pins, error) = match gm::load_pins(&pins_path) {
            Ok(pins) => (pins, None),
            Err(error) => (Vec::new(), Some(format!("Could not read pins: {error}"))),
        };
        let mut console = Self {
            catalog,
            remote_note: remote_note.into(),
            search,
            line,
            selected: None,
            selected_category: None,
            category_menu_open: false,
            target_menu_open: false,
            open_param_picker: None,
            picker_search,
            picker_category: None,
            picker_category_open: false,
            list_scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            picker_scroll: ScrollHandle::new(),
            params: Vec::new(),
            pins,
            pins_path,
            targets: Vec::new(),
            target: None,
            output: Vec::new(),
            _subscriptions: subscriptions,
            _param_subscriptions: Vec::new(),
        };
        if let Some(error) = error {
            console.output.push((error, false));
        }
        console
    }

    /// Replaces the online character list, keeping the chosen target if present.
    pub fn set_targets(&mut self, targets: Vec<String>, cx: &mut Context<Self>) {
        if self.target.as_ref().is_some_and(|t| !targets.contains(t)) {
            self.target = None;
        }
        if self.targets != targets {
            self.targets = targets;
            cx.notify();
        }
    }

    /// Appends a reply line; `ok` selects the color.
    pub fn push_output(&mut self, line: impl Into<String>, ok: bool, cx: &mut Context<Self>) {
        self.output.push((line.into(), ok));
        let excess = self.output.len().saturating_sub(OUTPUT_LINES);
        self.output.drain(..excess);
        cx.notify();
    }

    /// Updates the choice list for a `(command_name, param_name)` pair at runtime
    /// (e.g. live active/completed quest IDs for the selected target player).
    pub fn set_param_choices(
        &mut self,
        command_name: &str,
        param_name: &str,
        choices: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;
        for cmd in &mut self.catalog {
            if cmd.name.eq_ignore_ascii_case(command_name) {
                for param in &mut cmd.params {
                    if param.name.eq_ignore_ascii_case(param_name) {
                        param.kind = ParamKind::Choice(choices.clone());
                        changed = true;
                    }
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn close_all_popups(&mut self, cx: &mut Context<Self>) {
        if self.category_menu_open
            || self.target_menu_open
            || self.open_param_picker.is_some()
            || self.picker_category_open
        {
            self.category_menu_open = false;
            self.target_menu_open = false;
            self.open_param_picker = None;
            self.picker_category_open = false;
            cx.notify();
        }
    }

    fn pick_first_matching_choice(&mut self, cx: &mut Context<Self>) {
        let Some(p_idx) = self.open_param_picker else {
            return;
        };
        let Some(cmd) = self.selected.and_then(|i| self.catalog.get(i)) else {
            return;
        };
        let Some(ParamKind::Choice(choices)) = cmd.params.get(p_idx).map(|p| &p.kind) else {
            return;
        };
        let filter = self
            .picker_search
            .read(cx)
            .text()
            .trim()
            .to_ascii_lowercase();
        let cat_filter = self.picker_category.as_deref();
        let first = choices.iter().find(|c| {
            if let Some(cat) = cat_filter
                && choice_category(c).as_deref() != Some(cat)
            {
                return false;
            }
            filter.is_empty() || c.to_ascii_lowercase().contains(&filter)
        });
        if let Some(choice) = first
            && let Some(input) = self.params.get(p_idx).cloned()
        {
            let val = gm::choice_parts(choice).0.to_string();
            input.update(cx, |inp, cx| inp.set_text(val, cx));
            self.open_param_picker = None;
            self.picker_category_open = false;
            self.compose(cx);
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = Some(index);
        self.open_param_picker = None;
        self.picker_category = None;
        self.picker_category_open = false;
        self.detail_scroll.set_offset(point(px(0.), px(0.)));
        let command = self.catalog[index].clone();
        self._param_subscriptions.clear();
        self.params = command
            .params
            .iter()
            .map(|param| {
                let default = param.default.clone();
                let hint = match &param.kind {
                    ParamKind::Choice(choices) if choices.len() > 6 => {
                        format!("Search {}...", param.name)
                    }
                    _ => param.name.clone(),
                };
                cx.new(|cx| {
                    let input = TextInput::new(cx, default).placeholder(hint);
                    match param.kind {
                        ParamKind::Integer { .. } => {
                            input.accept(|c| c.is_ascii_digit() || c == '-').max_len(20)
                        }
                        ParamKind::Float { .. } => input
                            .accept(|c| c.is_ascii_digit() || c == '-' || c == '.')
                            .max_len(24),
                        ParamKind::Choice(_) | ParamKind::Flags(_) | ParamKind::Text => input,
                    }
                })
            })
            .collect();
        for (p_idx, input) in self.params.clone().into_iter().enumerate() {
            let is_searchable_catalog = command
                .params
                .get(p_idx)
                .is_some_and(|p| matches!(&p.kind, ParamKind::Choice(c) if c.len() > 6));
            let subscription = cx.subscribe(&input, move |console, _, event, cx| match event {
                TextInputEvent::Changed => {
                    if is_searchable_catalog {
                        console.open_param_picker = Some(p_idx);
                    }
                    console.compose(cx);
                }
                TextInputEvent::Submitted => {
                    console.open_param_picker = None;
                    console.send_line(cx);
                }
            });
            self._param_subscriptions.push(subscription);
        }
        self.compose(cx);
    }

    fn compose(&mut self, cx: &mut Context<Self>) {
        let Some(command) = self.selected.and_then(|i| self.catalog.get(i)) else {
            return;
        };
        let values: Vec<String> = self
            .params
            .iter()
            .map(|input| input.read(cx).text().to_string())
            .collect();
        let line = if command.params.is_empty() && !command.example.is_empty() {
            command.example.clone()
        } else {
            command.compose(&values)
        };
        self.line.update(cx, |input, cx| input.set_text(line, cx));
        cx.notify();
    }

    fn line_text(&self, cx: &App) -> String {
        self.line.read(cx).text().trim().to_string()
    }

    fn send_line(&mut self, cx: &mut Context<Self>) {
        let commands = gm::split_macro(&self.line_text(cx));
        self.run(commands, cx);
    }

    fn run(&mut self, commands: Vec<String>, cx: &mut Context<Self>) {
        if commands.is_empty() {
            self.push_output("Enter a command first.", false, cx);
            return;
        }
        for line in &commands {
            if let Some(cmd) = gm::find(&self.catalog, line)
                && let Err(err) = cmd.validate(line)
            {
                self.push_output(format!("Validation error: {err}"), false, cx);
                return;
            }
        }
        let (chat, remote): (Vec<String>, Vec<String>) = commands.into_iter().partition(|line| {
            gm::find(&self.catalog, line).is_some_and(|c| c.delivery == Delivery::Chat)
        });
        if !chat.is_empty() {
            let text = chat.join("\n");
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            for line in &chat {
                self.push_output(format!("Copied for game chat: {line}"), true, cx);
            }
        }
        if !remote.is_empty() {
            for line in &remote {
                self.push_output(format!("> {line}"), true, cx);
            }
            cx.emit(GmConsoleEvent::Send {
                commands: remote,
                target: self.target.clone(),
            });
        }
    }

    fn copy_line(&mut self, cx: &mut Context<Self>) {
        let line = self.line_text(cx);
        if !line.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(line.clone()));
            self.push_output(format!("Copied: {line}"), true, cx);
        }
    }

    fn pin_line(&mut self, cx: &mut Context<Self>) {
        let Some(pin) = Pin::from_text(&self.line_text(cx)) else {
            self.push_output("Enter a command to pin.", false, cx);
            return;
        };
        if !self.pins.contains(&pin) {
            self.pins.push(pin);
            self.save_pins(cx);
        }
    }

    fn unpin(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.pins.len() {
            self.pins.remove(index);
            self.save_pins(cx);
        }
    }

    fn save_pins(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = gm::save_pins(&self.pins_path, &self.pins) {
            self.push_output(format!("Could not save pins: {error}"), false, cx);
        }
        cx.notify();
    }

    fn categories(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for cmd in &self.catalog {
            if let Some((_, count)) = out.iter_mut().find(|(c, _)| c == &cmd.category) {
                *count += 1;
            } else {
                out.push((cmd.category.clone(), 1));
            }
        }
        out
    }

    fn category_dropdown(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let cats = self.categories();
        let label = match &self.selected_category {
            Some(cat) => {
                let count = cats
                    .iter()
                    .find(|(c, _)| c == cat)
                    .map(|(_, n)| *n)
                    .unwrap_or(0);
                format!("{cat} ({count}) \u{25BE}")
            }
            None => format!("All Categories ({}) \u{25BE}", self.catalog.len()),
        };
        let open = self.category_menu_open;
        let mut container = div().relative().child(
            div()
                .id("gm-cat-dropdown-btn")
                .cursor_pointer()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(t.radius))
                .bg(rgb(t.bg_input))
                .border_1()
                .border_color(rgb(if open { t.accent } else { t.border }))
                .hover(|s| s.border_color(rgb(t.border_hover)))
                .text_size(px(12.))
                .text_color(rgb(t.text_main))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|console, _, _, cx| {
                    console.category_menu_open = !console.category_menu_open;
                    console.target_menu_open = false;
                    console.open_param_picker = None;
                    console.picker_category_open = false;
                    cx.notify();
                }))
                .child(label),
        );
        if open {
            let mut menu = div()
                .id("gm-cat-menu")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top_full()
                .left_0()
                .mt(px(4.))
                .min_w(px(240.))
                .p(px(4.))
                .max_h(px(280.))
                .overflow_y_scroll()
                .rounded(px(t.radius))
                .bg(rgb(t.bg_card))
                .border_1()
                .border_color(rgb(t.accent))
                .shadow_md()
                .flex()
                .flex_col()
                .gap(px(2.));
            let all_selected = self.selected_category.is_none();
            menu = menu.child(
                div()
                    .id("gm-cat-all")
                    .cursor_pointer()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(t.radius))
                    .bg(rgb(if all_selected {
                        t.nav_active
                    } else {
                        t.bg_card
                    }))
                    .hover(|s| s.bg(rgb(t.bg_card_alt)))
                    .text_size(px(12.))
                    .text_color(rgb(t.text_main))
                    .on_click(cx.listener(|console, _, _, cx| {
                        console.selected_category = None;
                        console.category_menu_open = false;
                        cx.notify();
                    }))
                    .child(format!("All Categories ({})", self.catalog.len())),
            );
            for (idx, (cat, count)) in cats.into_iter().enumerate() {
                let is_sel = self.selected_category.as_deref() == Some(cat.as_str());
                let cat_val = cat.clone();
                menu = menu.child(
                    div()
                        .id(("gm-cat-item", idx))
                        .cursor_pointer()
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(t.radius))
                        .bg(rgb(if is_sel { t.nav_active } else { t.bg_card }))
                        .hover(|s| s.bg(rgb(t.bg_card_alt)))
                        .text_size(px(12.))
                        .text_color(rgb(t.text_main))
                        .on_click(cx.listener(move |console, _, _, cx| {
                            console.selected_category = Some(cat_val.clone());
                            console.category_menu_open = false;
                            cx.notify();
                        }))
                        .child(format!("{cat} ({count})")),
                );
            }
            container = container.child(deferred(menu).with_priority(1));
        }
        container
    }

    fn command_list(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let query = self.search.read(cx).text().to_string();
        let mut list = div()
            .id("gm-commands")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
            .pr(px(4.))
            .flex()
            .flex_col()
            .gap(px(3.));
        let selected_bg = t.nav_active;
        let show_category_tag = self.selected_category.is_none();
        for (index, command) in self.catalog.iter().enumerate() {
            if let Some(cat) = &self.selected_category
                && &command.category != cat
            {
                continue;
            }
            if !command.matches(&query) {
                continue;
            }
            let selected = self.selected == Some(index);
            list = list.child(
                div()
                    .id(("gm-command", index))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(t.radius))
                    .bg(rgb(if selected { selected_bg } else { t.bg_card_alt }))
                    .border_1()
                    .border_color(rgb(if selected { t.accent } else { t.border }))
                    .hover(|s| s.border_color(rgb(t.border_hover)))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .on_click(cx.listener(move |console, _, _, cx| {
                        console.category_menu_open = false;
                        console.target_menu_open = false;
                        console.select(index, cx);
                    }))
                    .child(
                        div()
                            .w(px(140.))
                            .flex_none()
                            .font_family("Consolas")
                            .text_size(px(12.5))
                            .text_color(rgb(t.text_main))
                            .child(command.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(rgb(t.text_dim))
                            .child(command.summary.clone()),
                    )
                    .when(show_category_tag, |row| {
                        row.child(source_tag(t, command.category.clone()))
                    })
                    .when(command.delivery == Delivery::Chat, |row| {
                        row.child(source_tag(t, "chat"))
                    }),
            );
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(list)
            .child(vertical_scrollbar(
                t,
                "gm-commands-scrollbar",
                self.list_scroll.clone(),
            ))
    }

    fn details(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let panel = div()
            .id("gm-details")
            .flex_1()
            .min_h_0()
            .p(px(12.))
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
            .flex()
            .flex_col()
            .gap(px(8.));
        let wrap = |inner: Stateful<Div>| -> Div {
            div()
                .w(px(340.))
                .flex_none()
                .h_full()
                .rounded(px(t.radius))
                .bg(rgb(t.bg_card_alt))
                .border_1()
                .border_color(rgb(t.border))
                .overflow_hidden()
                .flex()
                .flex_row()
                .child(inner)
                .child(vertical_scrollbar(
                    t,
                    "gm-detail-scrollbar",
                    self.detail_scroll.clone(),
                ))
        };
        let Some(command) = self.selected.and_then(|i| self.catalog.get(i)) else {
            return wrap(
                panel
                    .child(section_title(t, "Select a GM command"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(t.text_dim))
                            .child("Choose a category or search on the left, fill the parameters below, then Send. Separate several commands with ';' and pin them as a macro."),
                    ),
            );
        };
        let delivery = match command.delivery {
            Delivery::Remote => self.remote_note.to_string(),
            Delivery::Chat => "Type in the game chat. Send copies it to the clipboard.".into(),
        };
        let mut panel = panel
            .child(section_title(t, command.usage()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(source_tag(t, command.category.clone()))
                    .when(
                        command.separator != " " && !command.separator.is_empty(),
                        |row| row.child(source_tag(t, format!("sep: '{}'", command.separator))),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(t.text_muted))
                    .child(delivery),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(t.text_main))
                    .child(command.summary.clone()),
            );
        if !command.params.is_empty() {
            let mut params_info = div().flex().flex_col().gap(px(4.)).child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(t.text_dim))
                    .child("Parameters"),
            );
            for param in &command.params {
                let req = if param.optional {
                    "optional"
                } else {
                    "required"
                };
                let mut line = format!("{} — {} ({})", param.name, param.format_limits(), req);
                if !param.hint.is_empty() {
                    line.push_str(&format!(": {}", param.hint));
                }
                params_info = params_info.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(t.text_muted))
                        .child(line),
                );
            }
            panel = panel.child(params_info);
        }
        panel = panel.when(!command.example.is_empty(), |panel| {
            panel.child(
                div()
                    .flex()
                    .child(source_tag(t, format!("e.g. {}", command.example))),
            )
        });
        wrap(panel)
    }

    fn params_bar(&self, t: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        let command = self.selected.and_then(|i| self.catalog.get(i))?;
        if command.params.is_empty() {
            return None;
        }
        let line_text = self.line_text(cx);
        let validation_err = if !line_text.is_empty() && !line_text.contains(';') {
            command.validate(&line_text).err()
        } else {
            None
        };
        let mut bar = div()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(t.radius))
            .bg(rgb(t.bg_card_alt))
            .border_1()
            .border_color(rgb(if validation_err.is_some() {
                t.err
            } else {
                t.border
            }))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(12.))
            .gap_y(px(6.))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(t.gold))
                    .child("Params:"),
            );
        for (p_idx, (param, input)) in command.params.iter().zip(&self.params).enumerate() {
            let limits = param.format_limits();
            let mut label = param.name.clone();
            if limits != "text" && !limits.starts_with("choice:") {
                label.push_str(&format!(" ({limits})"));
            }
            if param.optional {
                label.push_str(" (opt)");
            }
            label.push(':');
            let width = match &param.kind {
                ParamKind::Integer { .. } | ParamKind::Float { .. } => px(92.),
                ParamKind::Choice(choices) if choices.len() > 6 => px(155.),
                ParamKind::Choice(_) => px(108.),
                ParamKind::Flags(_) | ParamKind::Text => px(140.),
            };
            let mut item = div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(t.text_dim))
                        .child(label.clone()),
                )
                .child(div().w(width).child(input.clone()));
            if let ParamKind::Choice(choices) = &param.kind
                && !choices.is_empty()
            {
                if choices.len() <= 6 {
                    let mut chips = div().flex().items_center().gap(px(3.));
                    for (c_idx, choice) in choices.iter().enumerate() {
                        let val = choice.clone();
                        let target_input = input.clone();
                        chips = chips.child(
                            chip_button(t, ("gm-choice", p_idx * 100 + c_idx), choice.clone())
                                .on_click(cx.listener(move |console, _, _, cx| {
                                    target_input
                                        .update(cx, |inp, cx| inp.set_text(val.clone(), cx));
                                    console.compose(cx);
                                })),
                        );
                    }
                    item = item.child(chips);
                } else {
                    let picker_open = self.open_param_picker == Some(p_idx);
                    let raw_text = input.read(cx).text().trim().to_string();
                    let resolved_desc = if !raw_text.is_empty() {
                        choices.iter().find_map(|c| {
                            let (id, desc) = gm::choice_parts(c);
                            if id.eq_ignore_ascii_case(&raw_text) {
                                desc.map(str::to_string)
                            } else {
                                None
                            }
                        })
                    } else {
                        None
                    };
                    let btn_label = match (&raw_text.is_empty(), &resolved_desc) {
                        (false, Some(desc)) => format!("{raw_text} \u{2014} {desc}"),
                        (false, None) => raw_text.clone(),
                        (true, _) => format!("Select {}...", param.name),
                    };
                    let param_title = param_display_name(&param.name);
                    let mut picker = div().relative().child(
                        div()
                            .id(("gm-picker-btn", p_idx))
                            .cursor_pointer()
                            .w(px(230.))
                            .px(px(9.))
                            .py(px(5.))
                            .rounded(px(t.radius))
                            .bg(rgb(t.bg_input))
                            .border_1()
                            .border_color(rgb(if picker_open { t.accent } else { t.border }))
                            .hover(|s| s.border_color(rgb(t.border_hover)))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |console, _, window, cx| {
                                if picker_open {
                                    console.open_param_picker = None;
                                    console.picker_category_open = false;
                                } else {
                                    console.open_param_picker = Some(p_idx);
                                    console.picker_category = None;
                                    console.picker_category_open = false;
                                    console.picker_search.update(cx, |inp, cx| {
                                        inp.set_text("", cx);
                                    });
                                    console.picker_scroll.set_offset(point(px(0.), px(0.)));
                                    window.focus(&console.picker_search.focus_handle(cx));
                                }
                                console.category_menu_open = false;
                                console.target_menu_open = false;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(rgb(if raw_text.is_empty() {
                                        t.text_muted
                                    } else {
                                        t.text_main
                                    }))
                                    .child(btn_label),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .text_color(rgb(t.text_dim))
                                    .child("\u{25BE}"),
                            ),
                    );
                    if picker_open {
                        let filter = self
                            .picker_search
                            .read(cx)
                            .text()
                            .trim()
                            .to_ascii_lowercase();
                        let categories = collect_choice_categories(choices);
                        let cat_filter = self.picker_category.as_deref();

                        let mut popup = div()
                            .id(("gm-picker-menu", p_idx))
                            .occlude()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|console, _, _, cx| {
                                    cx.stop_propagation();
                                    if console.picker_category_open {
                                        console.picker_category_open = false;
                                        cx.notify();
                                    }
                                }),
                            )
                            .absolute()
                            .bottom_full()
                            .left_0()
                            .mb(px(4.))
                            .w(px(560.))
                            .rounded(px(t.radius))
                            .bg(rgb(t.bg_card))
                            .border_1()
                            .border_color(rgb(t.border_hover))
                            .shadow_md()
                            .flex()
                            .flex_col();

                        // Header: "Search <Param>:" + search TextInput + close button
                        popup = popup.child(
                            div()
                                .px(px(10.))
                                .py(px(8.))
                                .bg(rgb(t.bg_card_alt))
                                .border_b_1()
                                .border_color(rgb(t.border))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(t.gold))
                                        .child(format!("Search {param_title}:")),
                                )
                                .child(div().flex_1().min_w_0().child(self.picker_search.clone()))
                                .child(
                                    div()
                                        .id(("gm-picker-close", p_idx))
                                        .cursor_pointer()
                                        .px(px(6.))
                                        .py(px(2.))
                                        .rounded(px(t.radius))
                                        .hover(|s| s.bg(rgb(t.bg_card)))
                                        .text_size(px(13.))
                                        .text_color(rgb(t.text_dim))
                                        .on_click(cx.listener(|console, _, _, cx| {
                                            console.open_param_picker = None;
                                            console.picker_category_open = false;
                                            cx.notify();
                                        }))
                                        .child("\u{2715}"),
                                ),
                        );

                        // Category bar (when catalog entries have >= 2 categories)
                        let mut deferred_cat_menu: Option<Stateful<Div>> = None;
                        if categories.len() >= 2 {
                            let cat_label = match &self.picker_category {
                                Some(cat) => format!("{cat} \u{25BE}"),
                                None => "All \u{25BE}".to_string(),
                            };
                            let cat_open = self.picker_category_open;
                            let cat_btn = div()
                                .id(("gm-picker-cat-btn", p_idx))
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(3.))
                                .rounded(px(t.radius))
                                .bg(rgb(t.bg_input))
                                .border_1()
                                .border_color(rgb(if cat_open { t.accent } else { t.border }))
                                .hover(|s| s.border_color(rgb(t.border_hover)))
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t.text_main))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|console, _, _, cx| {
                                    console.picker_category_open = !console.picker_category_open;
                                    cx.notify();
                                }))
                                .child(cat_label);
                            if cat_open {
                                let mut cat_menu = div()
                                    .id(("gm-picker-cat-menu", p_idx))
                                    .occlude()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .absolute()
                                    .top(px(2.))
                                    .left(px(66.))
                                    .min_w(px(180.))
                                    .max_h(px(220.))
                                    .p(px(4.))
                                    .overflow_y_scroll()
                                    .rounded(px(t.radius))
                                    .bg(rgb(t.bg_card))
                                    .border_1()
                                    .border_color(rgb(t.accent))
                                    .shadow_md()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.));
                                cat_menu = cat_menu.child(
                                    div()
                                        .id(("gm-picker-cat-all", p_idx))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(4.))
                                        .rounded(px(t.radius))
                                        .bg(rgb(if self.picker_category.is_none() {
                                            t.nav_active
                                        } else {
                                            t.bg_card
                                        }))
                                        .hover(|s| s.bg(rgb(t.bg_card_alt)))
                                        .text_size(px(11.5))
                                        .text_color(rgb(t.text_main))
                                        .on_click(cx.listener(|console, _, _, cx| {
                                            console.picker_category = None;
                                            console.picker_category_open = false;
                                            console.picker_scroll.set_offset(point(px(0.), px(0.)));
                                            cx.notify();
                                        }))
                                        .child(format!("All ({})", choices.len())),
                                );
                                for (ci, (cat_name, count)) in categories.iter().enumerate() {
                                    let is_cur =
                                        self.picker_category.as_deref() == Some(cat_name.as_str());
                                    let cat_val = cat_name.clone();
                                    cat_menu = cat_menu.child(
                                        div()
                                            .id(("gm-picker-cat-opt", p_idx * 1000 + ci))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(t.radius))
                                            .bg(rgb(if is_cur { t.nav_active } else { t.bg_card }))
                                            .hover(|s| s.bg(rgb(t.bg_card_alt)))
                                            .text_size(px(11.5))
                                            .text_color(rgb(t.text_main))
                                            .on_click(cx.listener(move |console, _, _, cx| {
                                                console.picker_category = Some(cat_val.clone());
                                                console.picker_category_open = false;
                                                console
                                                    .picker_scroll
                                                    .set_offset(point(px(0.), px(0.)));
                                                cx.notify();
                                            }))
                                            .child(format!("{cat_name} ({count})")),
                                    );
                                }
                                deferred_cat_menu = Some(cat_menu);
                            }
                            popup = popup.child(
                                div()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .border_b_1()
                                    .border_color(rgb(t.border))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(rgb(t.text_dim))
                                            .child("Category:"),
                                    )
                                    .child(cat_btn),
                            );
                        }

                        // Scrollable 2-column monospace list + vertical scrollbar
                        let mut list = div()
                            .id(("gm-picker-list", p_idx))
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.picker_scroll)
                            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
                            .p(px(4.))
                            .flex()
                            .flex_col()
                            .gap(px(1.));

                        let mut shown = 0usize;
                        let mut total_matches = 0usize;
                        for (c_idx, choice) in choices.iter().enumerate() {
                            if let Some(cat) = cat_filter
                                && choice_category(choice).as_deref() != Some(cat)
                            {
                                continue;
                            }
                            if !filter.is_empty() && !choice.to_ascii_lowercase().contains(&filter)
                            {
                                continue;
                            }
                            total_matches += 1;
                            if shown >= 150 {
                                continue;
                            }
                            let (id_part, desc_part) = gm::choice_parts(choice);
                            let is_selected =
                                !raw_text.is_empty() && id_part.eq_ignore_ascii_case(&raw_text);
                            let val = id_part.to_string();
                            let target_input = input.clone();
                            let mut row = div()
                                .id(("gm-picker-item", p_idx * 100_000 + c_idx))
                                .cursor_pointer()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(2.))
                                .bg(rgb(if is_selected { t.accent } else { t.bg_card }))
                                .hover(|s| {
                                    s.bg(rgb(if is_selected { t.accent } else { t.bg_card_alt }))
                                })
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .on_click(cx.listener(move |console, _, _, cx| {
                                    target_input
                                        .update(cx, |inp, cx| inp.set_text(val.clone(), cx));
                                    console.open_param_picker = None;
                                    console.picker_category_open = false;
                                    console.compose(cx);
                                }))
                                .child(
                                    div()
                                        .w(px(124.))
                                        .flex_none()
                                        .truncate()
                                        .font_family("Consolas")
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if is_selected {
                                            t.on_accent
                                        } else {
                                            t.text_main
                                        }))
                                        .child(id_part.to_string()),
                                );
                            if let Some(desc) = desc_part {
                                row = row.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family("Consolas")
                                        .text_size(px(11.5))
                                        .text_color(rgb(if is_selected {
                                            t.on_accent
                                        } else {
                                            t.text_dim
                                        }))
                                        .child(desc.to_string()),
                                );
                            }
                            list = list.child(row);
                            shown += 1;
                        }
                        if shown == 0 {
                            list = list.child(
                                div()
                                    .px(px(8.))
                                    .py(px(10.))
                                    .text_size(px(11.5))
                                    .text_color(rgb(t.text_muted))
                                    .child("No matches found."),
                            );
                        }

                        // Footer status line
                        let footer_text = if total_matches > shown {
                            format!(
                                "{} {} (showing first {}) \u{2022} Enter or click to select",
                                format_count(total_matches),
                                param_title.to_ascii_lowercase(),
                                shown
                            )
                        } else {
                            format!(
                                "{} {} \u{2022} Enter or click to select",
                                format_count(total_matches),
                                param_title.to_ascii_lowercase()
                            )
                        };
                        let mut body = div()
                            .relative()
                            .w_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .h(px(260.))
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .child(list)
                                    .child(vertical_scrollbar(
                                        t,
                                        ("gm-picker-scrollbar", p_idx),
                                        self.picker_scroll.clone(),
                                    )),
                            )
                            .child(
                                div()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .bg(rgb(t.bg_card_alt))
                                    .border_t_1()
                                    .border_color(rgb(t.border))
                                    .text_size(px(11.))
                                    .text_color(rgb(t.text_muted))
                                    .child(footer_text),
                            );
                        if let Some(cat_menu) = deferred_cat_menu {
                            body = body.child(cat_menu);
                        }
                        popup = popup.child(body);

                        picker = picker.child(deferred(popup).with_priority(10));
                    }
                    // Replace the raw text box with the rich picker button for large catalogs
                    item = div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgb(t.text_dim))
                                .child(label),
                        )
                        .child(picker);
                }
            }
            bar = bar.child(item);
        }
        if let Some(err) = validation_err {
            bar = bar.child(div().text_size(px(11.5)).text_color(rgb(t.err)).child(err));
        }
        Some(bar)
    }

    fn targets_bar(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let label = match &self.target {
            Some(name) => format!("Target: {name} \u{25BE}"),
            None => format!("Target: Auto ({} online) \u{25BE}", self.targets.len()),
        };
        let open = self.target_menu_open;
        let mut dropdown = div().relative().child(
            div()
                .id("gm-target-dropdown-btn")
                .cursor_pointer()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(t.radius))
                .bg(rgb(t.bg_input))
                .border_1()
                .border_color(rgb(if open { t.accent } else { t.border }))
                .hover(|s| s.border_color(rgb(t.border_hover)))
                .text_size(px(12.))
                .text_color(rgb(t.text_main))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|console, _, _, cx| {
                    console.target_menu_open = !console.target_menu_open;
                    console.category_menu_open = false;
                    console.open_param_picker = None;
                    console.picker_category_open = false;
                    cx.notify();
                }))
                .child(label),
        );
        if open {
            let mut menu = div()
                .id("gm-target-menu")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top_full()
                .right_0()
                .mt(px(4.))
                .min_w(px(200.))
                .p(px(4.))
                .max_h(px(200.))
                .overflow_y_scroll()
                .rounded(px(t.radius))
                .bg(rgb(t.bg_card))
                .border_1()
                .border_color(rgb(t.accent))
                .shadow_md()
                .flex()
                .flex_col()
                .gap(px(2.));
            menu = menu.child(
                div()
                    .id("gm-target-auto")
                    .cursor_pointer()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(t.radius))
                    .bg(rgb(if self.target.is_none() {
                        t.nav_active
                    } else {
                        t.bg_card
                    }))
                    .hover(|s| s.bg(rgb(t.bg_card_alt)))
                    .text_size(px(12.))
                    .text_color(rgb(t.text_main))
                    .on_click(cx.listener(|console, _, _, cx| {
                        console.target = None;
                        console.target_menu_open = false;
                        cx.notify();
                    }))
                    .child("Auto (first online)"),
            );
            for (index, name) in self.targets.iter().enumerate() {
                let chosen = self.target.as_ref() == Some(name);
                let value = name.clone();
                menu = menu.child(
                    div()
                        .id(("gm-target", index))
                        .cursor_pointer()
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(t.radius))
                        .bg(rgb(if chosen { t.nav_active } else { t.bg_card }))
                        .hover(|s| s.bg(rgb(t.bg_card_alt)))
                        .text_size(px(12.))
                        .text_color(rgb(t.text_main))
                        .on_click(cx.listener(move |console, _, _, cx| {
                            console.target = Some(value.clone());
                            console.target_menu_open = false;
                            cx.notify();
                        }))
                        .child(name.clone()),
                );
            }
            dropdown = dropdown.child(deferred(menu).with_priority(1));
        }
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(dropdown)
            .child(
                header_button(t, "gm-refresh", "Refresh").on_click(cx.listener(|_, _, _, cx| {
                    cx.emit(GmConsoleEvent::RefreshTargets);
                })),
            )
    }

    fn pins_bar(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let mut bar = div()
            .flex_none()
            .px(px(12.))
            .py(px(5.))
            .bg(rgb(t.bg_card_alt))
            .border_t_1()
            .border_b_1()
            .border_color(rgb(t.border))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(t.gold))
                    .child("PINNED"),
            );
        if self.pins.is_empty() {
            bar = bar.child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(t.text_muted))
                    .child("Pin a command or a ';' macro to run it with one click."),
            );
        }
        for (index, pin) in self.pins.iter().enumerate() {
            let commands = pin.commands.clone();
            bar = bar.child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        chip_button(t, ("gm-pin", index), pin.label.clone()).on_click(
                            cx.listener(move |console, _, _, cx| console.run(commands.clone(), cx)),
                        ),
                    )
                    .child(
                        header_button(t, ("gm-unpin", index), "\u{00D7}").on_click(
                            cx.listener(move |console, _, _, cx| console.unpin(index, cx)),
                        ),
                    ),
            );
        }
        bar
    }
}

impl Render for GmConsole {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *cx.theme();
        let mut output = console_box(&t).h(px(110.)).flex_none();
        if self.output.is_empty() {
            output = output.child(
                div()
                    .text_color(rgb(t.text_muted))
                    .child("Replies from the server appear here."),
            );
        }
        let skip = self.output.len().saturating_sub(6);
        for (line, ok) in &self.output[skip..] {
            output = output.child(
                div()
                    .truncate()
                    .text_color(rgb(if *ok { t.text_dim } else { t.err }))
                    .child(line.clone()),
            );
        }
        card(&t)
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|console, _, _, cx| console.close_all_popups(cx)),
            )
            .child(
                card_header(&t, "GM COMMANDS")
                    .child(self.category_dropdown(&t, cx))
                    .child(div().w(px(200.)).child(self.search.clone()))
                    .child(div().flex_1())
                    .child(self.targets_bar(&t, cx)),
            )
            .child(self.pins_bar(&t, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .gap(px(10.))
                            .child(self.command_list(&t, cx))
                            .child(self.details(&t, cx)),
                    )
                    .when_some(self.params_bar(&t, cx), |col, bar| col.child(bar))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(t.gold))
                                    .child("\u{203A}"),
                            )
                            .child(div().flex_1().child(self.line.clone()))
                            .child(
                                button(&t, "gm-copy", "Copy").on_click(
                                    cx.listener(|console, _, _, cx| console.copy_line(cx)),
                                ),
                            )
                            .child(
                                button(&t, "gm-pin-line", "Pin").on_click(
                                    cx.listener(|console, _, _, cx| console.pin_line(cx)),
                                ),
                            )
                            .child(
                                play_button(&t, "gm-send", "Send")
                                    .py(px(8.))
                                    .text_size(px(12.5))
                                    .on_click(
                                        cx.listener(|console, _, _, cx| console.send_line(cx)),
                                    ),
                            ),
                    )
                    .child(output),
            )
    }
}

fn param_display_name(param_name: &str) -> String {
    let lower = param_name.to_ascii_lowercase();
    if lower.contains("quest") {
        "Quest".into()
    } else if lower.contains("item") || lower == "code" {
        "Item".into()
    } else if lower.contains("monster") || lower.contains("mob") {
        "Monster".into()
    } else if lower.contains("skill") {
        "Skill".into()
    } else if lower.contains("buff") {
        "Buff".into()
    } else if lower.contains("npc") {
        "NPC".into()
    } else if lower.contains("mount") {
        "Mount".into()
    } else if lower.contains("map") || lower.contains("dungeon") {
        "Map".into()
    } else {
        param_name.replace('_', " ")
    }
}

/// Extract a short category tag from a labeled choice entry, e.g.:
/// - `"Q0002S01 — Title (Act 1, 1)"` -> `Some("Act 1")`
/// - `"Q0001S01 — Title [ACTIVE]"` -> `Some("ACTIVE")`
/// - `"Ibaga0004 — Basic Bag (Bags)"` -> `Some("Bags")`
fn choice_category(choice: &str) -> Option<String> {
    if let Some(bracket) = choice.rsplit('[').next().and_then(|s| s.strip_suffix(']')) {
        let tag = bracket.trim();
        if !tag.is_empty() {
            return Some(tag.to_string());
        }
    }
    let open = choice.rfind('(')?;
    let close = choice[open..].rfind(')')?;
    let inner = choice[open + 1..open + close].trim();
    let cat = inner.split(',').next()?.trim();
    if cat.is_empty() {
        None
    } else {
        Some(cat.to_string())
    }
}

fn collect_choice_categories(choices: &[String]) -> Vec<(String, usize)> {
    let mut order: Vec<String> = Vec::new();
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for c in choices {
        if let Some(cat) = choice_category(c) {
            if !counts.contains_key(&cat) {
                order.push(cat.clone());
            }
            *counts.entry(cat).or_insert(0) += 1;
        }
    }
    order
        .into_iter()
        .map(|cat| {
            let n = counts[&cat];
            (cat, n)
        })
        .collect()
}

fn format_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}
