//! Workspace navigation uses the same actions and loaded catalog as the object browser.
use super::*;
use gpui_kit::component::WindowExt;

pub(super) struct Search {
    input: Entity<TextInput>,
    results: Vec<(String, &'static str, Target)>,
    selected: usize,
}

#[derive(Clone)]
enum Target {
    Query,
    History,
    Options,
    Inspector,
    Section(MainTab),
    Table(String, String, String, bool),
    Tree(String),
}

impl AppView {
    pub(super) fn toggle_inspector(&mut self, cx: &mut Context<Self>) {
        if self.info_open {
            self.set_info_open(false, cx);
        } else if self.form_open
            || self
                .active_grid
                .and_then(|i| self.grids.get(i))
                .is_some_and(|g| g.read(cx).has_form_row())
        {
            self.toggle_form(cx);
            self.notify_grids(cx);
        } else {
            self.set_info_open(true, cx);
        }
    }

    pub(super) fn workspace_status(&self, cx: &App) -> Option<AnyElement> {
        let index = self.active_connection_index(cx)?;
        let node = self.connections.get(index)?;
        let theme = self.theme;
        let mut path = vec![node.profile.name.clone()];
        if let Some(g) = self.active_grid.and_then(|i| self.grids.get(i)) {
            let state = &g.read(cx).state;
            path.extend([state.database.clone(), state.table.clone()]);
        } else if let Some(q) = self.active_query.and_then(|i| self.queries.get(i)) {
            path.extend(q.database.clone());
        } else if let Some(d) = self.active_design.and_then(|i| self.designs.get(i)) {
            path.push(d.read(cx).database.clone());
        }
        path.retain(|s| !s.is_empty());
        let color = self
            .connection_color(index)
            .map(|v| v.accent(theme))
            .unwrap_or(theme.text_muted);
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .max_w(relative(0.55))
                .text_color(rgb(theme.text_muted))
                .child(tree_icon("icons/new_connection.svg", color))
                .child(div().min_w(px(0.)).truncate().child(path.join("  ›  ")))
                .into_any_element(),
        )
    }

    pub(super) fn show_workspace_search(&mut self, cx: &mut Context<Self>) {
        if self.opened_dialog.is_some() || self.workspace_search.is_some() {
            return;
        }
        self.connect_menu_open = false;
        self.theme_menu_open = false;
        let theme = self.theme;
        let change = cx.weak_entity();
        let submit = change.clone();
        let cancel = change.clone();
        let arrow = change.clone();
        let input = cx.new(move |cx| {
            TextInput::new(
                theme,
                "",
                TextInputOptions {
                    icon: Some("icons/search.svg"),
                    placeholder: t!("workspace.search").to_string().into(),
                    ..Default::default()
                },
                cx,
            )
            .on_change(Rc::new(move |text, _, cx| {
                let _ = change.update(cx, |app, cx| app.search_workspace(&text, cx));
            }))
            .on_arrow(Rc::new(move |down, _, cx| {
                let _ = arrow.update(cx, |app, cx| {
                    if let Some(search) = &mut app.workspace_search {
                        let n = search.results.len().max(1);
                        search.selected = (search.selected + if down { 1 } else { n - 1 }) % n;
                        cx.notify();
                    }
                });
            }))
            .on_submit(Rc::new(move |_, cx| {
                let _ = submit.update(cx, |app, cx| app.choose_result(None, cx));
            }))
            .on_cancel(Rc::new(move |_, cx| {
                let _ = cancel.update(cx, |app, cx| {
                    app.workspace_search = None;
                    cx.notify();
                });
            }))
        });
        self.workspace_search = Some(Search {
            input,
            results: vec![],
            selected: 0,
        });
        self.search_workspace("", cx);
    }

    fn search_workspace(&mut self, text: &str, cx: &mut Context<Self>) {
        let needle = text.trim().to_lowercase();
        let matches = |s: &str| s.to_lowercase().contains(&needle);
        let mut results = vec![];
        if !needle.is_empty() {
            'catalog: for node in &self.connections {
                let Loadable::Loaded(dbs) = &node.databases else {
                    continue;
                };
                for db in dbs {
                    let Loadable::Loaded(tables) = &db.tables else {
                        continue;
                    };
                    for table in tables.iter().filter(|t| matches(&t.name)) {
                        let view = matches!(table.kind, rustgrid_core::ObjectKind::View);
                        results.push((
                            format!("{}   ·   {} / {}", table.name, node.profile.name, db.name),
                            if view {
                                "icons/views.svg"
                            } else {
                                "icons/tables.svg"
                            },
                            Target::Table(
                                node.profile.id.clone(),
                                db.name.clone(),
                                table.name.clone(),
                                view,
                            ),
                        ));
                        if results.len() == 6 {
                            break 'catalog;
                        }
                    }
                }
            }
        }
        let commands = [
            (
                t!("main.new_query").to_string(),
                "icons/new_query.svg",
                Target::Query,
            ),
            (
                t!("history.title").to_string(),
                "icons/clock.svg",
                Target::History,
            ),
            (
                t!("options.title").to_string(),
                "icons/gear.svg",
                Target::Options,
            ),
            (
                t!("object.object_info").to_string(),
                "icons/panel-right.svg",
                Target::Inspector,
            ),
        ];
        results.extend(
            commands
                .into_iter()
                .chain(
                    self.workspace_sections(cx)
                        .into_iter()
                        .map(|(tab, icon, label)| (label, icon, Target::Section(tab))),
                )
                .filter(|(label, _, _)| matches(label)),
        );
        results.push((
            format!("{}  {}", t!("sidebar.search"), text.trim()),
            "icons/search.svg",
            Target::Tree(text.trim().into()),
        ));
        if let Some(search) = &mut self.workspace_search {
            search.results = results;
            search.selected = 0;
            cx.notify();
        }
    }

    fn choose_result(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let Some(search) = self.workspace_search.take() else {
            return;
        };
        cx.notify();
        let Some((_, _, target)) = search.results.get(index.unwrap_or(search.selected)) else {
            return;
        };
        match target.clone() {
            Target::Query => self.open_new_query(cx),
            Target::History => self.show_query_history(cx),
            Target::Options => self.open_options(cx),
            Target::Inspector => self.toggle_inspector(cx),
            Target::Section(tab) => self.select_main_tab(tab, cx),
            Target::Table(id, db, name, view) => {
                if let Some(i) = self.connections.iter().position(|n| n.profile.id == id) {
                    self.select_table(i, db, name, view, cx);
                }
            }
            Target::Tree(text) => {
                self.sidebar_open = true;
                self.tree_search_input
                    .update(cx, |input, cx| input.set_text(text.clone(), cx));
                self.set_tree_search(text, cx);
            }
        }
    }

    pub(super) fn open_workspace_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = app.clone();
            let close = app.downgrade();
            let choose = app.downgrade();
            dialog
                .entrance(dialogs::DIALOG_ENTRANCE)
                .centered()
                .w(px(510.))
                .title(t!("workspace.search").to_string())
                .content(move |content, window, cx| {
                    owner.update(cx, |app, cx| {
                        let Some(search) = &app.workspace_search else {
                            return content;
                        };
                        if dialogs::take_dialog_focus(&mut app.dialog_focus_done) {
                            search.input.update(cx, |v, cx| v.focus_state(window, cx));
                        }
                        let theme = app.theme;
                        let mut list = div()
                            .id("workspace-results")
                            .max_h(px(360.))
                            .overflow_y_scroll();
                        for (i, (label, icon, _)) in search.results.iter().enumerate() {
                            list = list.child(
                                div()
                                    .id(("result", i))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .h(px(30.))
                                    .cursor_pointer()
                                    .when(i == search.selected, |row| {
                                        row.bg(rgb(theme.brand_muted))
                                    })
                                    .hover(move |row| row.bg(rgb(theme.tree_hover_bg)))
                                    .child(tree_icon(icon, theme.text_muted))
                                    .child(div().truncate().child(label.clone()))
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.choose_result(Some(i), cx)
                                    })),
                            );
                        }
                        content.child(search.input.clone()).child(list)
                    })
                })
                // Enter reaches the dialog before the search box reports it, and would only close it.
                .on_ok(move |_, _, cx| {
                    let _ = choose.update(cx, |app, cx| app.choose_result(None, cx));
                    false
                })
                .on_close(move |_, _, cx| {
                    let _ = close.update(cx, |app, cx| {
                        app.workspace_search = None;
                        cx.notify();
                    });
                })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::VisualTestContext;

    #[gpui::test]
    fn enter_runs_the_highlighted_result(cx: &mut gpui::TestAppContext) {
        let root = std::env::temp_dir().join(format!(
            "rustgrid-search-{}-{}",
            std::process::id(),
            crate::form::now_nanos()
        ));
        let app = cx.update(|cx| {
            gpui_kit::init(cx);
            let config = Arc::new(ConfigStore::with_root(&root));
            let registry = Arc::new(DriverRegistry::new());
            cx.new(|cx| AppView::new(registry, config, Arc::new(Runtime::new()), cx))
        });
        let (handle, app) =
            crate::app::open_test_window(cx, gpui::size(px(1000.), px(700.)), app.clone());
        let mut cx = VisualTestContext::from_window(handle, cx);
        app.update(&mut cx, |app, cx| app.show_workspace_search(cx));
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
        }
        cx.simulate_input(&t!("history.title"));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        app.update(&mut cx, |app, _| {
            assert!(app.workspace_search.is_none());
            assert!(app.query_history.is_some());
            assert!(app.opened_dialog == Some(DialogKind::QueryHistory));
        });
        let _ = std::fs::remove_dir_all(&root);
    }
}
