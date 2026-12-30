//! Table-only predicate editor. The grid and the builder share one applied filter tree.
use super::*;

pub(super) struct WhereBar {
    input: Entity<TextInput>,
    history: Entity<ComboBox>,
    recent: Vec<String>,
    applied: String,
}

impl WhereBar {
    fn new(theme: Theme, applied: String, cx: &mut Context<GridView>) -> Self {
        let submit = cx.weak_entity();
        let cancel = submit.clone();
        let pick = submit.clone();
        let input = cx.new(|cx| {
            TextInput::new(
                theme,
                applied.clone(),
                TextInputOptions {
                    bare: true,
                    placeholder: t!("grid.where_hint").to_string().into(),
                    ..Default::default()
                },
                cx,
            )
            .on_submit(Rc::new(move |_, cx| {
                let _ = submit.update(cx, |grid, cx| grid.submit_where(false, cx));
            }))
            .on_cancel(Rc::new(move |window, cx| {
                let _ = cancel.update(cx, |grid, cx| {
                    if let Some(bar) = &grid.where_bar {
                        bar.input
                            .update(cx, |input, cx| input.set_text(bar.applied.clone(), cx));
                    }
                    window.focus(&grid.focus, cx);
                    cx.notify();
                });
            }))
        });
        let history = cx.new(|cx| {
            let mut combo = ComboBox::new(theme, vec![], "", 340., cx)
                .field_width(88.)
                .height(22.)
                .searchable(false)
                .on_select(Rc::new(move |value, window, cx| {
                    let _ = pick.update(cx, |grid, cx| {
                        if let Some(bar) = &grid.where_bar {
                            bar.input.update(cx, |input, cx| {
                                input.set_text(value.to_string(), cx);
                                input.focus_state(window, cx);
                            });
                        }
                    });
                }));
            combo.set_placeholder("WHERE", cx);
            combo
        });
        Self {
            input,
            history,
            applied,
            recent: vec![],
        }
    }

    pub(super) fn set_theme(&self, theme: Theme, cx: &mut App) {
        self.input.update(cx, |v, cx| v.set_theme(theme, cx));
        self.history.update(cx, |v, cx| v.set_theme(theme, cx));
    }
}

impl GridView {
    fn predicate(&self) -> String {
        crate::session::filter_display_fragment(
            &self.state.filters,
            self.state.dialect,
            &self.state.all_columns,
        )
        .unwrap_or_default()
    }

    pub(super) fn sync_where_bar(&mut self, cx: &mut Context<Self>) {
        if self.where_bar.is_none() {
            return;
        }
        let applied = self.predicate();
        let Some(bar) = &mut self.where_bar else {
            return;
        };
        bar.applied = applied.clone();
        bar.input
            .update(cx, |v, cx| v.set_text(applied.clone(), cx));
        if !applied.is_empty() {
            bar.recent.retain(|s| s != &applied);
            bar.recent.insert(0, applied);
            bar.recent.truncate(12);
            bar.history.update(cx, |v, cx| {
                v.set_options(
                    bar.recent.iter().cloned().map(ComboOption::plain).collect(),
                    cx,
                );
                v.set_selected("", cx);
            });
        }
    }

    fn where_text(&self, cx: &App) -> String {
        self.where_bar
            .as_ref()
            .and_then(|bar| bar.input.read(cx).current_text(cx))
            .unwrap_or_default()
    }

    fn submit_where(&mut self, clear: bool, cx: &mut Context<Self>) {
        if self.is_busy() || self.saving {
            return;
        }
        let text = if clear {
            String::new()
        } else {
            self.where_text(cx)
        };
        if !clear && self.where_bar.as_ref().is_some_and(|b| b.applied == text) {
            return;
        }
        let columns = self
            .state
            .all_columns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>();
        let Some(nodes) = crate::sql_grid::parse_filter(&text, self.state.dialect, &columns) else {
            let _ = self.app.update(cx, |app, cx| {
                app.error_dialog = Some(t!("grid.where_invalid").to_string());
                cx.notify();
            });
            return;
        };
        let nav = GridNav::Predicate(nodes);
        if !self.guard_pending(nav.clone(), cx) {
            self.run_grid_nav(nav, cx);
        }
    }

    fn edit_grid_sql(&self, cx: &mut Context<Self>) {
        let draft = self.where_text(cx);
        let sql = if self.where_bar.as_ref().is_some_and(|b| b.applied == draft) {
            self.state.sql()
        } else {
            crate::session::table_query_draft(&self.state, &draft)
        };
        let connection = self.state.connection.clone();
        let db = self.state.database.clone();
        let table = self.state.table.clone();
        let app = self.app.clone();
        cx.defer(move |cx| {
            let _ = app.update(cx, |app, cx| {
                if let Some(i) = app.connection_index_of(&connection) {
                    let schema = app
                        .driver_supports(i, DriverCapability::Schemas)
                        .then(|| sidebar::split_schema(&table).map(|(name, _)| name))
                        .flatten();
                    app.open_query_with_sql(i, Some(db), schema, sql, cx);
                }
            });
        });
    }

    pub(super) fn render_where_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        if self.where_bar.is_none() {
            self.where_bar = Some(WhereBar::new(theme, self.predicate(), cx));
        }
        let bar = self.where_bar.as_ref().unwrap();
        let ready = !self.is_busy() && !self.saving;
        let order = self
            .state
            .sort_columns()
            .into_iter()
            .map(|s| format!("{} {}", s.column, if s.descending { "↓" } else { "↑" }))
            .collect::<Vec<_>>()
            .join(", ");
        div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .h(px(32.))
            .flex_none()
            .bg(rgb(theme.input_bg))
            .border_b_1()
            .border_color(rgb(theme.border))
            .text_size(px(12.))
            .text_color(rgb(theme.text_muted))
            .when_else(
                bar.recent.is_empty(),
                |row| {
                    row.child(
                        div()
                            .px_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("WHERE"),
                    )
                },
                |row| row.child(bar.history.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(24.))
                    .child(bar.input.clone()),
            )
            .child(
                ui::icon_button(
                    "where-apply",
                    "icons/play.svg",
                    theme.brand,
                    24.,
                    22.,
                    false,
                    theme,
                    cx.listener(|this, _, _, cx| this.submit_where(false, cx)),
                )
                .tooltip(ui::text_tooltip(t!("grid.apply").to_string())),
            )
            .child(
                ui::icon_button(
                    "where-clear",
                    "icons/cross.svg",
                    theme.text_muted,
                    22.,
                    22.,
                    false,
                    theme,
                    cx.listener(|this, _, _, cx| this.submit_where(true, cx)),
                )
                .tooltip(ui::text_tooltip(t!("grid.filter_clear").to_string())),
            )
            .child(ui::toolbar_separator(theme))
            .child(
                div()
                    .id("where-sort")
                    .max_w(relative(0.3))
                    .truncate()
                    .cursor_pointer()
                    .text_color(rgb(if order.is_empty() {
                        theme.text_muted
                    } else {
                        theme.brand
                    }))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sort_panel(cx)))
                    .child(format!("ORDER BY  {order}")),
            )
            .child(ui::toolbar_separator(theme))
            .child(self.grid_tool_button(
                "where-editor",
                "icons/new_query.svg",
                "SQL".into(),
                theme.brand,
                ready,
                false,
                false,
                None,
                cx.listener(|this, _, _, cx| this.edit_grid_sql(cx)),
            ))
            .into_any_element()
    }
}
