//! Manual transactions on a table grid: saves stay uncommitted until Commit or Rollback.
use super::*;
use rustgrid_core::Transaction;

/// The transaction a grid holds open. Dropping it (its tab or connection closes) rolls back.
pub(super) struct GridTransaction {
    transaction: Arc<dyn Transaction>,
    connection: Arc<dyn Connection>,
    runtime: Arc<Runtime>,
    /// How many saves and deletes wait for the commit.
    writes: usize,
    ended: bool,
}

impl GridTransaction {
    fn new(transaction: Arc<dyn Transaction>, runtime: Arc<Runtime>) -> Self {
        Self {
            connection: transaction.connection(),
            transaction,
            runtime,
            writes: 0,
            ended: false,
        }
    }
}

impl Drop for GridTransaction {
    fn drop(&mut self) {
        // The session must be released on the tokio runtime, never on gpui's thread.
        let transaction = self.transaction.clone();
        let ended = self.ended;
        self.runtime.spawn(async move {
            if !ended {
                let _ = transaction.rollback().await;
            }
        });
    }
}

impl GridView {
    /// The connection for this grid's rows: the open transaction's, so the grid shows its own
    /// uncommitted saves. `state.connection` stays the connection's identity for everything else.
    pub(super) fn data_connection(&self) -> Arc<dyn Connection> {
        match &self.transaction {
            Some(open) => open.connection.clone(),
            None => self.state.connection.clone(),
        }
    }

    /// Saves that closing the grid would roll back.
    pub(super) fn uncommitted_writes(&self) -> usize {
        self.transaction.as_ref().map_or(0, |open| open.writes)
    }

    pub(super) fn note_transaction_write(&mut self) {
        if let Some(open) = &mut self.transaction {
            open.writes += 1;
        }
    }

    /// Explain an error that ended the transaction: the raw one only names a closed socket.
    pub(super) fn transaction_error(&self, message: String) -> String {
        match &self.transaction {
            Some(open) if !open.transaction.is_open() => {
                format!("{}\n\n{message}", t!("grid.transaction.lost"))
            }
            _ => message,
        }
    }

    fn can_hold_transaction(&self, cx: &App) -> bool {
        self.state.editable
            && self.state.sql.is_none()
            && self.state.key_status.is_none()
            && self.app.upgrade().is_some_and(|app| {
                let app = app.read(cx);
                app.connection_index_of(&self.state.connection)
                    .is_some_and(|index| app.driver_supports(index, DriverCapability::Transactions))
            })
    }

    pub(super) fn begin_transaction(&mut self, cx: &mut Context<'_, Self>) {
        if self.transaction.is_some() || self.saving || self.busy.is_some() {
            return;
        }
        self.busy = Some(t!("grid.transaction.beginning").to_string());
        cx.notify();
        let connection = self.state.connection.clone();
        let database = self.state.database.clone();
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let owner = runtime.clone();
            // Wrapped on the runtime, so a tab closed meanwhile still rolls back.
            let result = runtime
                .spawn(async move {
                    let begun = connection.begin_transaction(&database).await?;
                    Ok::<_, Error>(begun.map(|begun| GridTransaction::new(begun, owner)))
                })
                .await
                .unwrap_or_else(|error| Err(Error::other(error)));
            let _ = this.update(cx, |grid, cx| {
                grid.busy = None;
                match result {
                    Ok(Some(open)) => grid.transaction = Some(open),
                    Ok(None) => grid.show_error(t!("grid.transaction.unsupported").to_string(), cx),
                    Err(error) => grid.show_error(error.to_string(), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Commit, writing staged edits first so nothing on screen is left behind.
    pub(super) fn commit_transaction(&mut self, cx: &mut Context<'_, Self>) {
        if self.transaction.is_none() || self.saving || self.busy.is_some() {
            return;
        }
        if self.cell_editor.is_some() {
            self.commit_editor(cx);
        }
        if self.has_pending_edits() {
            self.commit_after_save = true;
            self.save_grid(cx);
            return;
        }
        self.end_transaction(true, cx);
    }

    /// Undo every save since the transaction began, along with edits still staged.
    pub(super) fn rollback_transaction(&mut self, cx: &mut Context<'_, Self>) {
        if self.transaction.is_none() || self.saving || self.busy.is_some() {
            return;
        }
        self.cancel_edits(cx);
        self.end_transaction(false, cx);
    }

    pub(super) fn end_transaction(&mut self, commit: bool, cx: &mut Context<'_, Self>) {
        let Some(open) = &self.transaction else {
            return;
        };
        let transaction = open.transaction.clone();
        let label = if commit {
            t!("grid.transaction.committing")
        } else {
            t!("grid.transaction.rolling_back")
        };
        self.busy = Some(label.to_string());
        cx.notify();
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let result = runtime
                .spawn(async move {
                    if commit {
                        transaction.commit().await
                    } else {
                        transaction.rollback().await
                    }
                })
                .await
                .unwrap_or_else(|error| Err(Error::other(error)));
            let _ = this.update(cx, |grid, cx| {
                grid.busy = None;
                if let (true, Err(error)) = (commit, &result) {
                    // Still open for Rollback: the user must see that nothing was committed.
                    let message = grid.transaction_error(error.to_string());
                    grid.show_error(message, cx);
                    cx.notify();
                    return;
                }
                // A failed rollback also closed the session, so the server undoes the writes.
                if let Some(mut open) = grid.transaction.take() {
                    open.ended = true;
                }
                let message = if commit {
                    t!("grid.transaction.committed")
                } else {
                    t!("grid.transaction.rolled_back")
                };
                grid.show_toast(ToastKind::Success, message.to_string(), cx);
                grid.reload_after_write(cx);
            });
        })
        .detach();
    }

    /// The toolbar's Begin Transaction button, or Commit / Rollback while one is open.
    pub(super) fn transaction_tool_items(&self, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let idle = !self.saving && self.busy.is_none() && !self.state.loading;
        if self.transaction.is_some() {
            return vec![
                self.grid_tool_button(
                    "grid-transaction-commit",
                    "icons/check.svg",
                    t!("grid.transaction.commit", count = self.uncommitted_writes()).to_string(),
                    theme.icon_connection,
                    idle,
                    true,
                    false,
                    None,
                    cx.listener(|this, _event, _window, cx| this.commit_transaction(cx)),
                )
                .into_any_element(),
                self.grid_tool_button(
                    "grid-transaction-rollback",
                    "icons/undo.svg",
                    t!("grid.transaction.rollback").to_string(),
                    theme.danger,
                    idle,
                    false,
                    false,
                    None,
                    cx.listener(|this, _event, _window, cx| this.rollback_transaction(cx)),
                )
                .into_any_element(),
            ];
        }
        if !self.can_hold_transaction(cx) {
            return Vec::new();
        }
        vec![
            self.grid_tool_button(
                "grid-transaction-begin",
                "icons/transaction.svg",
                t!("grid.transaction.begin").to_string(),
                theme.text,
                idle,
                false,
                false,
                None,
                cx.listener(|this, _event, _window, cx| this.begin_transaction(cx)),
            )
            .into_any_element(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::GridFieldLayout;
    use rustgrid_core::{ConnectionConfig, Driver};

    fn wait_idle(grid: &Entity<GridView>, cx: &mut gpui::TestAppContext) {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            cx.run_until_parked();
            let idle = grid.update(cx, |grid, _| {
                !grid.state.loading && !grid.saving && grid.busy.is_none()
            });
            if idle {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "the grid stayed busy");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn shown_name(grid: &Entity<GridView>, cx: &mut gpui::TestAppContext) -> String {
        grid.update(cx, |grid, _| {
            grid.state.rows[0][1].as_edit_value().unwrap_or_default()
        })
    }

    /// Saves stay in the transaction: visible in the grid, invisible outside, undone by Rollback
    /// and kept by Commit, which also writes an edit that is still staged. Closing the tab asks.
    #[gpui::test]
    fn saves_wait_for_commit_or_rollback(cx: &mut gpui::TestAppContext) {
        cx.executor().allow_parking();
        let root = std::env::temp_dir().join(format!(
            "rustgrid-grid-tx-{}-{}",
            std::process::id(),
            crate::form::now_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create the test directory");
        let database = root.join("shop.db");
        std::fs::File::create(&database).expect("create the test database");
        let config = ConnectionConfig {
            driver: DriverId::new("sqlite"),
            host: String::new(),
            port: 0,
            username: String::new(),
            password: None,
            database: Some(database.to_string_lossy().into_owned()),
            options: Default::default(),
            settings: Default::default(),
        };
        let tokio = tokio::runtime::Runtime::new().expect("tokio runtime");
        let connection: Arc<dyn Connection> = tokio.block_on(async {
            let connection = rustgrid_sqlite::SqliteDriver::new()
                .connect(&config)
                .await
                .expect("connect");
            for sql in [
                "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT)",
                "INSERT INTO users VALUES (1, 'ann')",
            ] {
                connection.execute_query(None, sql).await.expect("set up");
            }
            Arc::from(connection)
        });
        let committed_name = || {
            let result = tokio
                .block_on(connection.execute_query(None, "SELECT name FROM users"))
                .expect("read outside the transaction");
            result.rows[0][0].as_edit_value().unwrap_or_default()
        };

        let runtime = Arc::new(Runtime::new());
        let app = cx.update(|cx| {
            gpui_kit::init(cx);
            let config = Arc::new(ConfigStore::with_root(root.join("config")));
            let registry = Arc::new(DriverRegistry::new());
            cx.new(|cx| AppView::new(registry, config, runtime.clone(), cx))
        });
        let state = GridState {
            id: 1,
            connection: connection.clone(),
            dialect: DriverDialect::Sqlite,
            connection_name: "test".to_string(),
            connection_id: "test".to_string(),
            database: "main".to_string(),
            table: "users".to_string(),
            is_view: false,
            key_status: None,
            documents: false,
            document_json: None,
            document_key: None,
            document_loading: false,
            document_error: None,
            document_edits: BTreeMap::new(),
            page_index: 0,
            page_size: 100,
            loading: false,
            error: None,
            columns: Vec::new(),
            all_columns: Vec::new(),
            field_layout: GridFieldLayout::default(),
            column_order: Vec::new(),
            visible_columns: 0,
            frozen_columns: Vec::new(),
            rows: Arc::new(Vec::new()),
            column_widths: Vec::new(),
            manual_column_widths: false,
            total_rows: None,
            selection: None,
            edits: BTreeMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            sql: None,
            show_toolbar: true,
            show_footer: true,
            editable: true,
            sort_rules: Vec::new(),
            sort_open: false,
            sort_draft: Vec::new(),
            filters: Vec::new(),
            filter_open: false,
            filter_draft: Vec::new(),
            elapsed: None,
            limit: None,
        };
        let grid = cx.update(|cx| {
            let grid = cx.new(|cx| {
                GridView::new(
                    state,
                    app.downgrade(),
                    runtime.clone(),
                    Theme::light(),
                    Rc::new(RefCell::new(GridClipboard {
                        block: None,
                        text: None,
                    })),
                    cx,
                )
            });
            app.update(cx, |app, _| {
                app.grids.push(grid.clone());
                app.active_grid = Some(0);
            });
            grid
        });
        grid.update(cx, |grid, cx| grid.load_page(cx));
        wait_idle(&grid, cx);

        grid.update(cx, |grid, cx| grid.begin_transaction(cx));
        wait_idle(&grid, cx);
        grid.update(cx, |grid, cx| {
            assert!(grid.transaction.is_some());
            grid.state.edits.insert((0, 1), Some("amy".to_string()));
            grid.save_grid(cx);
        });
        wait_idle(&grid, cx);
        assert_eq!(shown_name(&grid, cx), "amy");
        assert_eq!(committed_name(), "ann");

        app.update(cx, |app, cx| {
            assert!(app.has_unsaved_changes(cx));
            app.request_close_grid(0, cx);
            assert!(matches!(
                app.unsaved_confirm.take(),
                Some(PendingAction::CloseGrid { grid_id: 1 })
            ));
            assert_eq!(app.grids.len(), 1);
        });

        grid.update(cx, |grid, cx| grid.rollback_transaction(cx));
        wait_idle(&grid, cx);
        assert_eq!(shown_name(&grid, cx), "ann");
        app.update(cx, |app, cx| assert!(!app.has_unsaved_changes(cx)));

        grid.update(cx, |grid, cx| grid.begin_transaction(cx));
        wait_idle(&grid, cx);
        grid.update(cx, |grid, cx| {
            grid.state.edits.insert((0, 1), Some("ava".to_string()));
            grid.commit_transaction(cx);
        });
        wait_idle(&grid, cx);
        grid.update(cx, |grid, _| assert!(grid.transaction.is_none()));
        assert_eq!(shown_name(&grid, cx), "ava");
        assert_eq!(committed_name(), "ava");
        let _ = std::fs::remove_dir_all(&root);
    }
}
