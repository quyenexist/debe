//! Desktop actions edit local authorization only. No SQL or agent runs in the GUI.
use super::*;

impl AppView {
    pub(super) fn mcp_item(
        &self,
        node: &ConnectionNode,
        cx: &mut Context<'_, Self>,
    ) -> PopupMenuItem {
        let id = node.profile.id.clone();
        let name = node.profile.name.clone();
        let Ok(allowed) = self.config.mcp_allowed() else {
            return self.context_item_disabled("ctx-mcp", t!("mcp.unavailable").to_string());
        };
        let enabled = allowed.contains(&id);
        let label = if enabled {
            t!("mcp.disable")
        } else {
            t!("mcp.enable")
        };
        self.context_item(
            "ctx-mcp",
            label.to_string(),
            cx.listener(move |app, _, _, cx| {
                app.context_menu = None;
                if enabled {
                    app.change_mcp(&id, false, cx);
                } else if !app
                    .connections
                    .iter()
                    .any(|n| n.profile.id == id && n.password_saved)
                {
                    app.error_dialog = Some(t!("mcp.password").to_string());
                } else {
                    app.delete_confirm = Some(DeleteConfirm::EnableMcp {
                        id: id.clone(),
                        name: name.clone(),
                    });
                }
                cx.notify();
            }),
        )
    }

    pub(super) fn change_mcp(&mut self, id: &str, enable: bool, cx: &mut Context<'_, Self>) {
        let saved = match self.config.load_secrets() {
            Ok(secrets) => !enable || secrets.contains_key(id),
            Err(error) if enable => {
                self.error_dialog = Some(options::key_error_message(&error));
                cx.notify();
                return;
            }
            // Revoking access never depends on the passwords.
            Err(_) => true,
        };
        if !saved {
            self.error_dialog = Some(t!("mcp.password").to_string());
        } else if self.config.set_mcp_access(id, enable).is_err() {
            self.error_dialog = Some(t!("mcp.unavailable").to_string());
        } else {
            let message = if enable {
                t!("mcp.enabled")
            } else {
                t!("mcp.disabled")
            };
            self.toast(ToastKind::Success, message.to_string(), cx);
        }
        cx.notify();
    }
}

#[cfg(unix)]
use rustgrid_mcp::{Tool, bridge::Prompt};

#[cfg(unix)]
pub(super) struct Review {
    request: Prompt,
    name: String,
    snapshot: Option<String>,
}

#[cfg(unix)]
impl Review {
    pub(super) fn labels(&self) -> (String, String, String) {
        if let Some(data) = &self.snapshot {
            let kind = match self.request.input.as_str() {
                "active_database" => t!("mcp.database"),
                "selected_sql" => t!("mcp.sql"),
                "selected_rows" => t!("mcp.rows"),
                _ => t!("mcp.json"),
            };
            (
                t!("mcp.share").to_string(),
                t!(
                    "mcp.share_message",
                    name = self.name.clone(),
                    kind = kind.to_string(),
                    size = data.len()
                )
                .to_string(),
                t!("mcp.once").to_string(),
            )
        } else {
            (
                t!("mcp.draft").to_string(),
                t!(
                    "mcp.draft_message",
                    name = self.name.clone(),
                    size = self.request.input.len()
                )
                .to_string(),
                t!("mcp.open").to_string(),
            )
        }
    }
}

#[cfg(unix)]
impl AppView {
    pub(super) fn start_mcp(runtime: &Runtime, cx: &mut Context<'_, Self>) {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        runtime.spawn(async move {
            if let Ok(store) = ConfigStore::new()
                && let Err(e) = rustgrid_mcp::bridge::desktop(store, tx).await
            {
                tracing::warn!("MCP desktop service unavailable: {e}");
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some(request) = rx.recv().await {
                if this
                    .update(cx, |app, cx| app.review_mcp(request, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn review_mcp(&mut self, request: Prompt, cx: &mut Context<'_, Self>) {
        if self.opened_dialog.is_some()
            || self.delete_confirm.is_some()
            || self.connection_window.is_some()
        {
            let _ = request
                .reply
                .send(Err("Close the current DeBe dialog first".into()));
            return;
        }
        let Some(index) = self
            .connections
            .iter()
            .position(|n| n.profile.id == request.id)
        else {
            return;
        };
        let name = self.connections[index].profile.name.clone();
        let snapshot = if matches!(request.tool, Tool::GetContext) {
            match self.mcp_snapshot(index, &request.input, cx) {
                Some(data) if data.len() <= 65536 => Some(data),
                _ => {
                    let _ = request
                        .reply
                        .send(Err("Select matching data in DeBe (up to 64 KiB)".into()));
                    return;
                }
            }
        } else {
            None
        };
        self.delete_confirm = Some(DeleteConfirm::Mcp(Box::new(Review {
            request,
            name,
            snapshot,
        })));
        self.pending_activate = true;
        cx.notify();
        cx.spawn(async move|this,cx|{
            cx.background_executor().timer(Duration::from_secs(51)).await;
            let _=this.update(cx,|app,cx|{
                if matches!(&app.delete_confirm,Some(DeleteConfirm::Mcp(r)) if r.request.reply.is_closed()){
                    app.cancel_delete(cx);
                }
            });
        }).detach();
    }

    pub(super) fn accept_mcp(&mut self, review: Review, cx: &mut Context<'_, Self>) {
        let Review {
            request, snapshot, ..
        } = review;
        if request.reply.is_closed()
            || !self
                .config
                .mcp_allowed()
                .is_ok_and(|ids| ids.contains(&request.id))
        {
            return;
        }
        let Some(index) = self
            .connections
            .iter()
            .position(|n| n.profile.id == request.id)
        else {
            return;
        };
        let result = if let Some(data) = snapshot {
            data
        } else {
            let db = request
                .database
                .or_else(|| self.connections[index].profile.database.clone());
            self.open_query_with_sql(index, db, None, request.input, cx);
            serde_json::json!({"opened":true,"executed":false}).to_string()
        };
        let _ = request.reply.send(Ok(result));
    }

    fn mcp_snapshot(&self, index: usize, kind: &str, cx: &App) -> Option<String> {
        use serde_json::json;
        let tab = self.active_query.and_then(|n| self.queries.get(n));
        if kind == "selected_sql" {
            let tab = tab.filter(|t| t.connection_index == Some(index))?;
            let editor = self
                .query_editors
                .get(self.active_query?)?
                .as_ref()?
                .read(cx);
            let (start, end) = editor.selected_range(cx);
            if end <= start || end - start > 65536 {
                return None;
            }
            let text = editor.live_text(cx);
            return Some(json!({"database":tab.database,"sql":text.get(start..end)?}).to_string());
        }
        if kind == "active_database"
            && let Some(tab) = tab
        {
            return (tab.connection_index == Some(index))
                .then(|| json!({"database":tab.database,"schema":tab.schema}).to_string());
        }
        let grid = if let Some(tab) = tab {
            if tab.connection_index != Some(index) || tab.active_result == 0 {
                return None;
            }
            let id = (*tab.result_grids.get(tab.active_result - 1)?)?;
            self.grids.iter().find(|g| g.read(cx).state.id == id)?
        } else {
            self.grids.get(self.active_grid?)?
        }
        .read(cx);
        if self.connection_index_of(&grid.state.connection) != Some(index) {
            return None;
        }
        let db = &grid.state.database;
        if kind == "active_database" {
            return Some(json!({"database":db}).to_string());
        }
        let selection = grid.state.selection.as_ref()?;
        if kind == "json_cell" && selection.is_single_cell() {
            let (row, col) = selection.active_cursor();
            let text = grid.cell_edit_value(row, col)?;
            if text.len() > 65536 {
                return None;
            }
            let parsed: serde_json::Value = serde_json::from_str(&text).ok()?;
            return Some(json!({"value":parsed}).to_string());
        }
        let (first, last) = selection.rows();
        let (left, right) = selection.cols();
        if kind != "selected_rows" || last - first >= 50 || right - left >= 64 {
            return None;
        }
        let mut rows = Vec::new();
        let mut budget = 65536usize;
        for row in first..=last {
            let mut cells = Vec::new();
            for col in left..=right {
                if col >= grid.state.visible_columns || !selection.contains(row, col) {
                    continue;
                }
                let value = grid.cell_edit_value(row, col);
                let name = &grid.state.columns.get(col)?.name;
                budget = budget.checked_sub(name.len() + value.as_ref().map_or(0, String::len))?;
                cells.push(json!({"column":name,"value":value}));
            }
            if !cells.is_empty() {
                rows.push(cells);
            }
        }
        if rows.is_empty() {
            return None;
        }
        Some(json!({"database":db,"rows":rows}).to_string())
    }
}
