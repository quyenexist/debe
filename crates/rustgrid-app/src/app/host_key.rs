//! Asking the user about an SSH tunnel server's host key: the main window's dialog and the
//! connection window's strip. The tunnel refuses an unknown or changed key before sending
//! anything (`Error::SshHostKey`); trusting it here records the fingerprint and connects again.

use super::*;
use gpui_kit::base::SelectableText;
use gpui_kit::component::WindowExt;
use gpui_kit::component::dialog::DialogButtonProps;
use rustgrid_core::{SshHostKey, SshHostKeyIssue};

/// A host key waiting for the user's decision.
#[derive(Clone)]
pub(super) struct HostKeyPrompt {
    pub(super) issue: SshHostKeyIssue,
    /// The user ticked "I have verified the new key". Only a changed key asks for it.
    verified: bool,
    pub(super) retry: HostKeyRetry,
}

/// What to do again once the key is trusted.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum HostKeyRetry {
    /// Open the saved connection with this profile id.
    Connect(String),
    /// The connection window's 测试连接.
    TestForm,
    /// The connection window's 保存并连接.
    SaveForm,
}

impl HostKeyPrompt {
    pub(super) fn new(issue: SshHostKeyIssue, retry: HostKeyRetry) -> Self {
        Self {
            issue,
            verified: false,
            retry,
        }
    }

    fn changed(&self) -> bool {
        self.issue.trusted.is_some()
    }

    /// A first key can be trusted straight away; replacing one needs the extra confirmation.
    fn can_trust(&self) -> bool {
        !self.changed() || self.verified
    }

    fn title(&self) -> String {
        if self.changed() {
            t!("ssh_host.changed_title").to_string()
        } else {
            t!("ssh_host.unknown_title").to_string()
        }
    }

    fn trust_label(&self) -> String {
        if self.changed() {
            t!("ssh_host.replace").to_string()
        } else {
            t!("ssh_host.trust").to_string()
        }
    }
}

/// The localized one-line form of an issue, for places that can only show text.
pub(super) fn host_key_text(issue: &SshHostKeyIssue) -> String {
    let key = if issue.trusted.is_some() {
        "ssh_host.changed_error"
    } else {
        "ssh_host.unknown_error"
    };
    t!(key, host = issue.host, key = issue.offered.to_string()).to_string()
}

impl AppView {
    /// Queue a question about a saved connection's server. Several connections can be opened at
    /// once, and each one's server is asked about in turn.
    pub(super) fn ask_host_key(&mut self, profile_id: String, issue: SshHostKeyIssue) {
        let retry = HostKeyRetry::Connect(profile_id);
        self.host_key_prompts.retain(|prompt| prompt.retry != retry);
        self.host_key_prompts
            .push_back(HostKeyPrompt::new(issue, retry));
    }

    /// The prompt on screen in the connection window (`form`) or in the main window's dialog.
    fn host_key_prompt_mut(&mut self, form: bool) -> Option<&mut HostKeyPrompt> {
        if form {
            match &mut self.test_status {
                TestStatus::HostKey(prompt) => Some(prompt),
                _ => None,
            }
        } else {
            self.host_key_prompts.front_mut()
        }
    }

    fn toggle_host_key_verified(&mut self, form: bool, cx: &mut Context<'_, Self>) {
        if let Some(prompt) = self.host_key_prompt_mut(form) {
            prompt.verified = !prompt.verified;
            cx.notify();
        }
    }

    fn dismiss_host_key(&mut self, form: bool, cx: &mut Context<'_, Self>) {
        if form {
            self.test_status = TestStatus::Idle;
        } else {
            self.host_key_prompts.pop_front();
        }
        cx.notify();
    }

    /// Record exactly the key that was shown, then repeat the attempt. If the server presents yet
    /// another key by then, the tunnel refuses it and asks again.
    fn trust_host_key(&mut self, form: bool, cx: &mut Context<'_, Self>) {
        let Some(prompt) = self
            .host_key_prompt_mut(form)
            .filter(|prompt| prompt.can_trust())
            .cloned()
        else {
            return;
        };
        self.dismiss_host_key(form, cx);
        let issue = &prompt.issue;
        if let Err(error) = self.config.trust_ssh_host_key(&issue.host, &issue.offered) {
            let message = format!("{}: {error}", self.config.ssh_hosts_path().display());
            if form {
                self.test_status = TestStatus::Failed(message);
            } else {
                self.error_dialog = Some(message);
            }
            return;
        }
        match prompt.retry {
            HostKeyRetry::TestForm => self.test_form(cx),
            HostKeyRetry::SaveForm => self.save_form(cx),
            HostKeyRetry::Connect(id) => {
                // The connection may have been deleted while the question was open.
                let index = self
                    .connections
                    .iter()
                    .position(|node| node.profile.id == id);
                if let Some(index) = index {
                    self.connect(index, cx);
                }
            }
        }
    }

    pub(super) fn open_host_key_dialog(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _window, cx| {
            let Some(prompt) = app.read(cx).host_key_prompts.front().cloned() else {
                return dialog.title(String::new());
            };
            let theme = app.read(cx).theme;
            let title = match &prompt.retry {
                HostKeyRetry::Connect(id) => app
                    .read(cx)
                    .connections
                    .iter()
                    .find(|node| &node.profile.id == id)
                    .map(|node| format!("{}: {}", prompt.title(), node.profile.name)),
                _ => None,
            }
            .unwrap_or_else(|| prompt.title());
            let footer = host_key_buttons(&prompt, false, theme, app.downgrade());
            let body = app.downgrade();
            let on_cancel = app.downgrade();
            dialog
                .entrance(super::dialogs::DIALOG_ENTRANCE)
                .title(title)
                .w(px(520.0))
                .centered()
                .content(move |content, _window, _cx| {
                    content.child(host_key_body(&prompt, false, theme, body.clone()))
                })
                .footer(footer)
                // Enter must not trust a server, so only the button does. Dismissing answers this
                // question alone: `sync_dialog` closes the dialog once the queue is empty.
                .button_props(
                    DialogButtonProps::default()
                        .on_ok(|_, _, _| false)
                        .on_cancel(move |_, _, cx| {
                            let _ = on_cancel.update(cx, |app, cx| app.dismiss_host_key(false, cx));
                            false
                        }),
                )
        });
    }

    /// The connection window's version of the question, shown where its errors appear.
    pub(super) fn form_host_key_strip(
        &self,
        prompt: &HostKeyPrompt,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let app = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .w_full()
            .px_6()
            .py_3()
            .border_b_1()
            .border_color(rgb(theme.border))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(prompt.title()),
            )
            .child(host_key_body(prompt, true, theme, app.clone()))
            .child(host_key_buttons(prompt, true, theme, app))
            .into_any_element()
    }
}

/// The explanation, the server and its fingerprints, and a changed key's confirmation.
fn host_key_body(
    prompt: &HostKeyPrompt,
    form: bool,
    theme: Theme,
    app: WeakEntity<AppView>,
) -> AnyElement {
    let issue = &prompt.issue;
    let line = |id: &'static str, label: String, value: String| {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(theme.text_muted))
                    .child(label),
            )
            .child(div().cursor_text().child(SelectableText::new(id, value)))
    };
    let key_line =
        |id: &'static str, label: String, key: &SshHostKey| line(id, label, key.to_string());

    let mut body = div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .text_size(px(12.0))
        .child(if prompt.changed() {
            div()
                .text_color(rgb(theme.danger))
                .child(t!("ssh_host.changed_hint").to_string())
        } else {
            div().child(t!("ssh_host.unknown_hint").to_string())
        })
        .child(line(
            "host-key-server",
            t!("ssh_host.server").to_string(),
            issue.host.clone(),
        ));
    if let Some(trusted) = &issue.trusted {
        body = body.child(key_line(
            "host-key-trusted",
            t!("ssh_host.trusted_key").to_string(),
            trusted,
        ));
    }
    body = body.child(key_line(
        "host-key-offered",
        t!("ssh_host.offered_key").to_string(),
        &issue.offered,
    ));
    if prompt.changed() {
        body = body.child(
            div()
                .id("host-key-verified")
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .on_click(move |_event, _window, cx| {
                    let _ = app.update(cx, |app, cx| app.toggle_host_key_verified(form, cx));
                })
                .child(ui::checkbox_box(prompt.verified, theme))
                .child(t!("ssh_host.verified").to_string()),
        );
    }
    body.into_any_element()
}

fn host_key_buttons(
    prompt: &HostKeyPrompt,
    form: bool,
    theme: Theme,
    app: WeakEntity<AppView>,
) -> AnyElement {
    let kind = match (prompt.can_trust(), prompt.changed()) {
        (false, _) => ButtonKind::Disabled,
        (true, true) => ButtonKind::Danger,
        (true, false) => ButtonKind::Default,
    };
    let cancel = app.clone();
    div()
        .flex()
        .flex_row()
        .justify_end()
        .gap_2()
        .w_full()
        .child(ui::button(
            "host-key-cancel",
            t!("form.cancel").to_string(),
            ButtonKind::Normal,
            theme,
            move |_event, _window, cx| {
                let _ = cancel.update(cx, |app, cx| app.dismiss_host_key(form, cx));
            },
        ))
        .child(ui::button(
            "host-key-trust",
            prompt.trust_label(),
            kind,
            theme,
            move |_event, _window, cx| {
                let _ = app.update(cx, |app, cx| app.trust_host_key(form, cx));
            },
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(fingerprint: &str) -> SshHostKey {
        SshHostKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint: fingerprint.into(),
        }
    }

    fn issue(host: &str, trusted: Option<SshHostKey>) -> SshHostKeyIssue {
        SshHostKeyIssue {
            host: host.into(),
            offered: key("SHA256:new"),
            trusted,
        }
    }

    #[gpui_kit::test]
    fn keys_are_asked_about_in_turn_and_a_changed_one_needs_verification(
        cx: &mut gpui::TestAppContext,
    ) {
        let path = std::env::temp_dir().join(format!(
            "rustgrid-host-key-{}-{}",
            std::process::id(),
            crate::form::now_nanos()
        ));
        let config = Arc::new(ConfigStore::with_root(&path));
        config
            .trust_ssh_host_key("changed:22", &key("SHA256:old"))
            .unwrap();
        let store = config.clone();
        let app = cx.update(|cx| {
            gpui_kit::init(cx);
            let registry = Arc::new(DriverRegistry::new());
            cx.new(|cx| AppView::new(registry, config, Arc::new(Runtime::new()), cx))
        });
        let view = app.clone();
        cx.add_window(|window, cx| gpui_kit::component::Root::new(view, window, cx));

        app.update(cx, |app, cx| {
            app.ask_host_key("a".into(), issue("unknown:22", None));
            app.ask_host_key("b".into(), issue("changed:22", Some(key("SHA256:old"))));
            // Another attempt on the same connection replaces its question.
            app.ask_host_key("a".into(), issue("changed:22", Some(key("SHA256:old"))));
            app.ask_host_key("b".into(), issue("unknown:22", None));
            assert_eq!(app.host_key_prompts.len(), 2);
            cx.notify();
        });
        cx.run_until_parked();

        app.update(cx, |app, cx| {
            assert!(app.opened_dialog == Some(DialogKind::HostKey));
            // The changed key is first; it is not replaced without the confirmation.
            app.trust_host_key(false, cx);
            assert_eq!(app.host_key_prompts.len(), 2);
            assert_eq!(
                store.ssh_host_key("changed:22").unwrap(),
                Some(key("SHA256:old"))
            );
            app.toggle_host_key_verified(false, cx);
            app.trust_host_key(false, cx);
            assert_eq!(
                store.ssh_host_key("changed:22").unwrap(),
                Some(key("SHA256:new"))
            );
            assert_eq!(app.host_key_prompts.len(), 1);
        });
        cx.run_until_parked();

        // Dismissing trusts nothing.
        app.update(cx, |app, cx| {
            assert!(app.opened_dialog == Some(DialogKind::HostKey));
            app.dismiss_host_key(false, cx);
            assert_eq!(store.ssh_host_key("unknown:22").unwrap(), None);
        });
        cx.run_until_parked();
        app.update(cx, |app, _| assert!(app.opened_dialog.is_none()));
        let _ = std::fs::remove_dir_all(path);
    }
}
