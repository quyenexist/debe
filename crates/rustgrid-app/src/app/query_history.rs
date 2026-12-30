//! The query history dialog: every run of the query editor, searchable, reopened in a new tab.
use super::*;
use gpui_kit::component::WindowExt;
use rustgrid_config::QueryHistoryEntry;

/// Rows painted at once; the search reaches the rest.
const RENDER_LIMIT: usize = 200;

pub(super) struct QueryHistory {
    input: Entity<TextInput>,
    entries: Vec<QueryHistoryEntry>,
    /// Indexes into `entries` that match the search, newest first.
    matches: Vec<usize>,
    selected: usize,
    scroll: ScrollHandle,
}

/// The entries every word of `text` occurs in (SQL, connection, database or schema).
fn search(entries: &[QueryHistoryEntry], text: &str) -> Vec<usize> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            let haystack = format!(
                "{} {} {} {}",
                entry.sql,
                entry.connection,
                entry.database.as_deref().unwrap_or_default(),
                entry.schema.as_deref().unwrap_or_default(),
            )
            .to_lowercase();
            words.iter().all(|word| haystack.contains(word))
        })
        .map(|(index, _)| index)
        .collect()
}

/// Where and when an entry ran, for its second line.
fn describe(entry: &QueryHistoryEntry) -> String {
    let mut parts = vec![entry.connection.clone()];
    parts.extend(entry.database.clone());
    parts.extend(entry.schema.clone());
    let place = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" › ");
    let time = chrono::DateTime::from_timestamp_millis(entry.at)
        .map(|at| {
            at.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_default();
    format!("{time}  ·  {place}  ·  {} ms", entry.elapsed_ms)
}

impl AppView {
    /// Remember a finished run. A history that cannot be written must not disturb the query.
    pub(super) fn record_query_run(&self, entry: QueryHistoryEntry) {
        let config = self.config.clone();
        self.runtime.spawn_blocking(move || {
            if let Err(error) = config.append_query_history(&entry) {
                tracing::warn!(%error, "could not record the query history");
            }
        });
    }

    pub(super) fn show_query_history(&mut self, cx: &mut Context<Self>) {
        // The workspace search opens this just after closing itself, while its dialog still shows.
        let other_dialog = self
            .opened_dialog
            .is_some_and(|kind| kind != DialogKind::WorkspaceSearch);
        if other_dialog || self.workspace_search.is_some() || self.query_history.is_some() {
            return;
        }
        let theme = self.theme;
        let app = cx.weak_entity();
        let (submit, cancel, arrow) = (app.clone(), app.clone(), app.clone());
        let input = cx.new(move |cx| {
            TextInput::new(
                theme,
                "",
                TextInputOptions {
                    icon: Some("icons/search.svg"),
                    placeholder: t!("history.search").to_string().into(),
                    ..Default::default()
                },
                cx,
            )
            .on_change(Rc::new(move |text, _, cx| {
                let _ = app.update(cx, |app, cx| {
                    if let Some(history) = &mut app.query_history {
                        history.matches = search(&history.entries, text);
                        history.selected = 0;
                        history.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                });
            }))
            .on_arrow(Rc::new(move |down, _, cx| {
                let _ = arrow.update(cx, |app, cx| {
                    if let Some(history) = &mut app.query_history {
                        let count = history.matches.len().clamp(1, RENDER_LIMIT);
                        history.selected =
                            (history.selected + if down { 1 } else { count - 1 }) % count;
                        history.scroll.scroll_to_item(history.selected);
                        cx.notify();
                    }
                });
            }))
            .on_submit(Rc::new(move |_, cx| {
                let _ = submit.update(cx, |app, cx| app.open_history_entry(None, cx));
            }))
            .on_cancel(Rc::new(move |_, cx| {
                let _ = cancel.update(cx, |app, cx| app.close_query_history(cx));
            }))
        });
        let entries = self.config.load_query_history();
        self.query_history = Some(QueryHistory {
            matches: (0..entries.len()).collect(),
            input,
            entries,
            selected: 0,
            scroll: ScrollHandle::new(),
        });
        cx.notify();
    }

    fn close_query_history(&mut self, cx: &mut Context<Self>) {
        self.query_history = None;
        cx.notify();
    }

    fn clear_query_history(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.config.clear_query_history() {
            self.toast(
                ToastKind::Error,
                t!(
                    "toast.persist_failed",
                    what = t!("history.title"),
                    error = error
                )
                .to_string(),
                cx,
            );
            return;
        }
        if let Some(history) = &mut self.query_history {
            history.entries.clear();
            history.matches.clear();
            history.selected = 0;
        }
        cx.notify();
    }

    /// Open match `position` (the highlighted one for `None`) in a new query tab where it ran.
    /// Nothing runs until the user presses Run.
    fn open_history_entry(&mut self, position: Option<usize>, cx: &mut Context<Self>) {
        let Some(history) = &self.query_history else {
            return;
        };
        let Some(entry) = history
            .matches
            .get(position.unwrap_or(history.selected))
            .and_then(|index| history.entries.get(*index))
            .cloned()
        else {
            return;
        };
        self.close_query_history(cx);
        let connection = self
            .connections
            .iter()
            .position(|node| node.profile.id == entry.connection_id);
        match (entry.group_id, connection) {
            (Some(group), _) if groups::find_group(&self.tree_layout, group).is_some() => {
                self.open_new_query_for_group(group, cx);
            }
            (_, Some(index)) => {
                self.open_query_with(Some(index), entry.database, entry.schema, cx);
                if !matches!(
                    self.connections[index].status,
                    ConnectionStatus::Connected(_)
                ) {
                    self.connect(index, cx);
                }
            }
            // The connection is gone: keep the SQL and let the user pick another one.
            _ => self.open_query_with(None, None, None, cx),
        }
        if let Some(active) = self.active_query {
            if let Some(tab) = self.queries.get_mut(active) {
                tab.baseline = entry.sql.clone();
                tab.sql = entry.sql;
                tab.caret = tab.sql.len();
                tab.anchor = tab.caret;
            }
            self.sync_query_editor_text(active, cx);
        }
    }

    pub(super) fn open_query_history_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let owner = app.clone();
            let theme = app.read(cx).theme;
            let (close, clear, done, open) = (
                app.downgrade(),
                app.downgrade(),
                app.downgrade(),
                app.downgrade(),
            );
            dialog
                .entrance(dialogs::DIALOG_ENTRANCE)
                .centered()
                .w(px(720.))
                .title(t!("history.title").to_string())
                .content(move |content, window, cx| {
                    owner.update(cx, |app, cx| {
                        let Some(history) = &app.query_history else {
                            return content;
                        };
                        if dialogs::take_dialog_focus(&mut app.dialog_focus_done) {
                            history
                                .input
                                .update(cx, |input, cx| input.focus_state(window, cx));
                        }
                        content
                            .child(div().flex_none().child(history.input.clone()))
                            .child(Self::render_history_list(history, theme, cx))
                    })
                })
                .footer(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .w_full()
                        .child(ui::button(
                            "history-clear",
                            t!("history.clear").to_string(),
                            ButtonKind::Danger,
                            theme,
                            move |_, _, cx| {
                                let _ = clear.update(cx, |app, cx| app.clear_query_history(cx));
                            },
                        ))
                        .child(ui::button(
                            "history-close",
                            t!("history.close").to_string(),
                            ButtonKind::Normal,
                            theme,
                            move |_, _, cx| {
                                let _ = done.update(cx, |app, cx| app.close_query_history(cx));
                            },
                        )),
                )
                // Enter reaches the dialog before the search box reports it, and would only close it.
                .on_ok(move |_, _, cx| {
                    let _ = open.update(cx, |app, cx| app.open_history_entry(None, cx));
                    false
                })
                .on_close(move |_, _, cx| {
                    let _ = close.update(cx, |app, cx| app.close_query_history(cx));
                })
        });
    }

    fn render_history_list(
        history: &QueryHistory,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = div()
            .id("query-history")
            .flex_none()
            .h(px(380.))
            .overflow_y_scroll()
            .track_scroll(&history.scroll);
        if history.matches.is_empty() {
            return list
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme.text_muted))
                .child(t!("history.empty").to_string())
                .into_any_element();
        }
        let rows = history.matches.iter().take(RENDER_LIMIT).enumerate();
        list.children(rows.map(|(position, index)| {
            let entry = &history.entries[*index];
            // Enough of the statement to recognise it, on one line and in the tooltip.
            let line: String = entry.sql.chars().take(300).collect();
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut full: String = entry.sql.chars().take(1500).collect();
            if full.len() < entry.sql.len() {
                full.push('…');
            }
            if let Some(error) = &entry.error {
                full = format!("{error}\n\n{full}");
            }
            div()
                .id(("history", position))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .h(px(42.))
                .cursor_pointer()
                .when(position == history.selected, |row| {
                    row.bg(rgb(theme.brand_muted))
                })
                .hover(move |row| row.bg(rgb(theme.tree_hover_bg)))
                .tooltip(ui::text_tooltip(full))
                .child(if entry.error.is_some() {
                    tree_icon("icons/cross.svg", theme.danger)
                } else {
                    tree_icon("icons/check.svg", theme.icon_connection)
                })
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(div().truncate().text_size(px(12.5)).child(line))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(rgb(theme.text_muted))
                                .child(describe(entry)),
                        ),
                )
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.open_history_entry(Some(position), cx);
                }))
        }))
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_search_word_must_match_the_sql_or_the_place() {
        let entry = |sql: &str, database: &str| QueryHistoryEntry {
            sql: sql.into(),
            connection: "Staging".into(),
            database: Some(database.into()),
            ..Default::default()
        };
        let entries = [
            entry("SELECT * FROM Orders", "shop"),
            entry("SELECT * FROM users", "crm"),
        ];
        assert_eq!(search(&entries, ""), [0, 1]);
        assert_eq!(search(&entries, "orders STAGING"), [0]);
        assert_eq!(search(&entries, "select crm"), [1]);
        assert!(search(&entries, "orders crm").is_empty());
    }
}
