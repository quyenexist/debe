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
        let saved = !enable || self.config.load_secrets().is_ok_and(|s| s.contains_key(id));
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
