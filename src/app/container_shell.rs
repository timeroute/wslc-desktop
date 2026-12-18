//! In-app interactive shell via vendored `gpui_xterm` + ConPTY/`portable-pty`.

use std::sync::{Arc, Mutex};

use gpui_kit::component::{
    ActiveTheme, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::InteractiveElement as _;
use gpui_kit::*;
use gpui_xterm::{TerminalConfig, TerminalView};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, NativePtySystem, PtySize, PtySystem};

use crate::i18n;
use crate::wslc::cli::{self, SESSION_NAME};

use super::widgets::{modal_panel, modal_scrim};
use super::AppView;

const TERM_COLS: u16 = 100;
const TERM_ROWS: u16 = 30;

/// Keeps the PTY child alive for the life of the shell modal.
pub(crate) struct ShellSession {
    pub view: Entity<TerminalView>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    _master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
}

impl Drop for ShellSession {
    fn drop(&mut self) {
        let _ = self.killer.kill();
        let _ = self.child.wait();
    }
}

impl AppView {
    pub(crate) fn open_container_shell(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ops_disabled() {
            return;
        }
        let Some(item) = self.containers.get(index) else {
            return;
        };
        if !item.is_running() {
            return;
        }
        let key = Self::container_key(item);
        match spawn_interactive_shell(&key, cx) {
            Ok(session) => {
                let term = session.view.clone();
                self.shell_target_key = key.into();
                self.shell_session = Some(session);
                // Focus after paint — early focus loses to chrome / close button.
                cx.on_next_frame(window, move |_this, window, cx| {
                    term.update(cx, |term, cx| {
                        term.focus_handle(cx).focus(window, cx);
                    });
                });
                cx.notify();
            }
            Err(err) => {
                let msg = i18n::fmt1(self.t().container_shell_failed, "err", err.to_string());
                self.set_status(msg, cx);
            }
        }
    }

    pub(crate) fn dismiss_shell_modal(&mut self, cx: &mut Context<Self>) {
        self.shell_session = None;
        self.shell_target_key = SharedString::default();
        cx.notify();
    }

    pub(crate) fn render_shell_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.t();
        let title = i18n::fmt1(
            t.container_shell_heading,
            "name",
            self.shell_target_key.as_ref(),
        );
        let term = self
            .shell_session
            .as_ref()
            .map(|s| s.view.clone())
            .expect("shell modal requires an open session");

        modal_scrim(
            "shell-modal",
            cx,
            modal_panel(cx)
                .w(relative(0.92))
                .h(relative(0.82))
                .p_0()
                .gap_0()
                .overflow_hidden()
                .child(
                    v_flex().size_full().child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .px_4()
                            .py_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(div().font_semibold().text_sm().child(title))
                            .child(
                                Button::new("shell-close")
                                    .small()
                                    .ghost()
                                    .tab_stop(false)
                                    .icon(IconName::Close)
                                    .tooltip(t.close)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dismiss_shell_modal(cx);
                                    })),
                            ),
                    ).child(
                        div()
                            .id("container-shell-term")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_hidden()
                            .child(term),
                    ),
                ),
        )
    }
}

fn spawn_interactive_shell(
    container_key: &str,
    cx: &mut Context<AppView>,
) -> anyhow::Result<ShellSession> {
    let pty_system = NativePtySystem::default();
    let pair = pty_system.openpty(PtySize {
        rows: TERM_ROWS,
        cols: TERM_COLS,
        pixel_width: 0,
        pixel_height: 0,
    })?;

    let mut cmd = CommandBuilder::new(cli::wslc_program());
    cmd.arg("--session");
    cmd.arg(SESSION_NAME);
    cmd.arg("exec");
    cmd.arg("-it");
    cmd.arg(container_key);
    cmd.arg("/bin/sh");
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");

    let child = pair.slave.spawn_command(cmd)?;
    let killer = child.clone_killer();

    let writer = pair.master.take_writer()?;
    let reader = pair.master.try_clone_reader()?;
    let master = Arc::new(Mutex::new(pair.master));
    let master_for_resize = master.clone();

    let config = TerminalConfig {
        cols: TERM_COLS as usize,
        rows: TERM_ROWS as usize,
        font_family: "Consolas".into(),
        font_size: px(13.0),
        scrollback: 10_000,
        line_height_multiplier: 1.15,
        ..TerminalConfig::default()
    };

    let app = cx.weak_entity();
    let view = cx.new(|cx| {
        TerminalView::new(writer, reader, config, cx)
            .with_resize_callback(move |cols, rows| {
                let cols = cols.clamp(1, u16::MAX as usize) as u16;
                let rows = rows.clamp(1, u16::MAX as usize) as u16;
                if let Ok(master) = master_for_resize.lock() {
                    let _ = master.resize(PtySize {
                        cols,
                        rows,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                }
            })
            .with_exit_callback(move |_window, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.dismiss_shell_modal(cx);
                });
            })
    });

    Ok(ShellSession {
        view,
        child,
        killer,
        _master: master,
    })
}
