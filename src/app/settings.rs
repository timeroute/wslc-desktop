use std::sync::mpsc;
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use smol::Timer;

use crate::i18n::{self, Locale};
use crate::wslc::{
    APP_VERSION, CloseBehavior, GITHUB_REPO_URL, HOMEPAGE_URL, SessionPrefs, ThemePref,
    UpdateStatus, WslcClient, check_latest, open_url, releases_url,
};

use super::state::UpdateCheckPhase;
use super::widgets::settings_card_section;
use super::AppView;

const CPU_CHOICES: [u32; 5] = [1, 2, 4, 6, 8];
const MEMORY_CHOICES_MB: [u32; 5] = [1024, 2048, 4096, 8192, 16384];
/// WeChat ID used to invite users into the community group.
const WECHAT_ID: &str = "JavaScript2";

impl AppView {
    fn copy_wechat_id(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(WECHAT_ID.to_string()));
        self.set_status(self.t().settings_community_copied, cx);
    }

    fn save_host_loopback(&mut self, cx: &mut Context<Self>) {
        let value = self.host_loopback_input.read(cx).value().trim().to_string();
        self.session_prefs.host_loopback = if value.is_empty() { None } else { Some(value) };
        self.save_session_prefs(cx);
    }

    pub(crate) fn save_session_prefs(&mut self, cx: &mut Context<Self>) {
        let prefs = self.session_prefs.clone().clamp();
        self.session_prefs = prefs.clone();
        match WslcClient::save_session_prefs(prefs) {
            Ok(()) => self.set_status(self.t().settings_prefs_saved, cx),
            Err(err) => {
                let msg = i18n::fmt1(self.t().error_prefix, "err", err.to_string());
                self.set_status(msg, cx);
            }
        }
    }

    /// Open Settings and kick off a GitHub release check if needed.
    pub(crate) fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.section = super::state::Section::Settings;
        self.ensure_update_check(cx);
        cx.notify();
    }

    /// Start a release check when idle / after a previous failure.
    pub(crate) fn ensure_update_check(&mut self, cx: &mut Context<Self>) {
        match &self.update_check {
            UpdateCheckPhase::Idle | UpdateCheckPhase::Failed { .. } => {
                self.begin_update_check(cx);
            }
            UpdateCheckPhase::Checking
            | UpdateCheckPhase::UpToDate { .. }
            | UpdateCheckPhase::Available { .. } => {}
        }
    }

    /// Check for a new app version on startup without showing any progress.
    pub(crate) fn begin_silent_update_check(&mut self, cx: &mut Context<Self>) {
        self.start_update_check(true, cx);
    }

    pub(crate) fn begin_update_check(&mut self, cx: &mut Context<Self>) {
        self.start_update_check(false, cx);
    }

    fn start_update_check(&mut self, silent: bool, cx: &mut Context<Self>) {
        if matches!(self.update_check, UpdateCheckPhase::Checking) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("wslc-update-check".into())
            .spawn(move || {
                let _ = tx.send(check_latest(APP_VERSION));
            })
            .expect("spawn update-check thread");

        // A silent check never enters `Checking`, so no UI is shown for it.
        if !silent {
            self.update_check = UpdateCheckPhase::Checking;
        }
        self.update_check_poll_generation = self.update_check_poll_generation.wrapping_add(1);
        let generation = self.update_check_poll_generation;
        if !silent {
            cx.notify();
        }

        cx.spawn(async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(50)).await;
                let cont = this
                    .update(cx, |this, cx| {
                        if this.update_check_poll_generation != generation {
                            return false;
                        }
                        match rx.try_recv() {
                            Ok(Ok(UpdateStatus::UpToDate { latest })) => {
                                this.update_check = UpdateCheckPhase::UpToDate { latest };
                                this.update_check_done = true;
                                this.maybe_finish_startup(cx);
                                cx.notify();
                                false
                            }
                            Ok(Ok(UpdateStatus::Available { latest, url })) => {
                                this.update_check = UpdateCheckPhase::Available { latest, url };
                                this.update_check_done = true;
                                this.maybe_finish_startup(cx);
                                cx.notify();
                                false
                            }
                            Ok(Err(err)) => {
                                this.update_check = UpdateCheckPhase::Failed { message: err };
                                this.update_check_done = true;
                                this.maybe_finish_startup(cx);
                                cx.notify();
                                false
                            }
                            Err(mpsc::TryRecvError::Empty) => true,
                            Err(mpsc::TryRecvError::Disconnected) => {
                                this.update_check = UpdateCheckPhase::Failed {
                                    message: this.t().op_channel_disconnected.to_string(),
                                };
                                this.update_check_done = true;
                                this.maybe_finish_startup(cx);
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn open_external_url(&mut self, url: &str, cx: &mut Context<Self>) {
        match open_url(url) {
            Ok(()) => {}
            Err(err) => {
                let msg = i18n::fmt1(self.t().settings_about_open_failed, "err", err);
                self.set_status(msg, cx);
            }
        }
    }

    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.t();
        let locale = self.locale;
        let theme_pref = self.theme_pref;
        let cpu = self.session_prefs.cpu_count;
        let memory = self.session_prefs.memory_mb;
        let close_behavior = self.session_prefs.close_behavior;
        let update_status_line = match &self.update_check {
            UpdateCheckPhase::Idle => String::new(),
            UpdateCheckPhase::Checking => t.settings_about_checking.to_string(),
            UpdateCheckPhase::UpToDate { latest } => {
                i18n::fmt1(t.settings_about_up_to_date, "version", latest.clone())
            }
            UpdateCheckPhase::Available { latest, .. } => {
                i18n::fmt1(t.settings_about_update_available, "version", latest.clone())
            }
            UpdateCheckPhase::Failed { message } => {
                i18n::fmt1(t.settings_about_check_failed, "err", message.clone())
            }
        };
        let update_available_url = match &self.update_check {
            UpdateCheckPhase::Available { url, .. } => Some(url.clone()),
            _ => None,
        };
        let checking = matches!(self.update_check, UpdateCheckPhase::Checking);

        div()
            .id("settings-panel")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .gap_6()
                    .max_w(px(560.))
                    .pb_6()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(t.settings_intro),
                    )
                    .child(
                        settings_card_section(t.language, t.language_hint, cx).child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        Button::new("lang-zh")
                                            .small()
                                            .label(Locale::Zh.label())
                                            .when(locale == Locale::Zh, |b| b.primary())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.apply_locale(Locale::Zh, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("lang-en")
                                            .small()
                                            .label(Locale::En.label())
                                            .when(locale == Locale::En, |b| b.primary())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.apply_locale(Locale::En, window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        settings_card_section(t.theme, t.theme_hint, cx).child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        Button::new("theme-system")
                                            .small()
                                            .label(t.theme_system)
                                            .when(theme_pref == ThemePref::System, |b| b.primary())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.apply_theme(ThemePref::System, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("theme-dark")
                                            .small()
                                            .label(t.theme_dark)
                                            .when(theme_pref == ThemePref::Dark, |b| b.primary())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.apply_theme(ThemePref::Dark, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("theme-light")
                                            .small()
                                            .label(t.theme_light)
                                            .when(theme_pref == ThemePref::Light, |b| b.primary())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.apply_theme(ThemePref::Light, window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        settings_card_section(t.settings_close, t.settings_close_hint, cx).child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        Button::new("close-ask")
                                            .small()
                                            .label(t.settings_close_ask)
                                            .when(close_behavior == CloseBehavior::Ask, |b| {
                                                b.primary()
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_close_behavior(CloseBehavior::Ask, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("close-minimize")
                                            .small()
                                            .label(t.settings_close_minimize)
                                            .when(
                                                close_behavior == CloseBehavior::MinimizeToTray,
                                                |b| b.primary(),
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_close_behavior(
                                                    CloseBehavior::MinimizeToTray,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("close-quit-stop")
                                            .small()
                                            .label(t.settings_close_quit_stop)
                                            .when(
                                                close_behavior
                                                    == CloseBehavior::QuitAndStopContainers,
                                                |b| b.primary(),
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_close_behavior(
                                                    CloseBehavior::QuitAndStopContainers,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        settings_card_section(t.settings_session, t.settings_session_hint, cx)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(t.settings_cpu),
                            )
                            .child(
                                h_flex().gap_2().children(CPU_CHOICES.into_iter().map(|n| {
                                    Button::new(("settings-cpu", n as usize))
                                        .small()
                                        .label(n.to_string())
                                        .when(cpu == n, |b| b.primary())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.session_prefs.cpu_count = n;
                                            this.save_session_prefs(cx);
                                        }))
                                        .into_any_element()
                                })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(t.settings_memory),
                            )
                            .child(
                                h_flex().gap_2().children(MEMORY_CHOICES_MB.into_iter().map(
                                    |mb| {
                                        Button::new(("settings-mem", mb as usize))
                                            .small()
                                            .label(i18n::fmt1(
                                                t.memory_mib,
                                                "mb",
                                                mb.to_string(),
                                            ))
                                            .when(memory == mb, |b| b.primary())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.session_prefs.memory_mb = mb;
                                                this.save_session_prefs(cx);
                                            }))
                                            .into_any_element()
                                    },
                                )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(t.host_loopback_label),
                            )
                            .child(Input::new(&self.host_loopback_input))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(t.host_loopback_hint),
                            )
                            .child(
                                Button::new("host-loopback-save")
                                    .small()
                                    .label(t.template_save_confirm)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_host_loopback(cx);
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(i18n::fmt2(
                                        &i18n::fmt1(
                                            t.settings_session_summary,
                                            "path",
                                            SessionPrefs::path().display().to_string(),
                                        ),
                                        "cpu",
                                        self.session_prefs.cpu_count.to_string(),
                                        "memory",
                                        self.session_prefs.memory_mb.to_string(),
                                    )),
                            ),
                    )
                    .child(
                        settings_card_section(t.settings_about, t.settings_about_hint, cx)
                            .child(
                                div().text_sm().child(format!(
                                    "{}  {}",
                                    t.settings_about_version, APP_VERSION
                                )),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        Button::new("about-github")
                                            .small()
                                            .label(t.settings_about_github)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_external_url(GITHUB_REPO_URL, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("about-homepage")
                                            .small()
                                            .label(t.settings_about_homepage)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_external_url(HOMEPAGE_URL, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("about-check")
                                            .small()
                                            .label(t.settings_about_check)
                                            .disabled(checking)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.begin_update_check(cx);
                                            })),
                                    )
                                    .when_some(update_available_url.clone(), |row, url| {
                                        row.child(
                                            Button::new("about-open-release")
                                                .small()
                                                .primary()
                                                .label(t.settings_about_open_release)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_external_url(&url, cx);
                                                })),
                                        )
                                    }),
                            )
                            .when(!update_status_line.is_empty(), |card| {
                                let accent = match &self.update_check {
                                    UpdateCheckPhase::Available { .. } => cx.theme().foreground,
                                    UpdateCheckPhase::Failed { .. } => cx.theme().red,
                                    UpdateCheckPhase::UpToDate { .. } => cx.theme().green,
                                    _ => cx.theme().muted_foreground,
                                };
                                card.child(
                                    div()
                                        .text_xs()
                                        .text_color(accent)
                                        .child(update_status_line),
                                )
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(releases_url()),
                            ),
                    )
                    .child(
                        settings_card_section(t.settings_community, t.settings_community_hint, cx)
                            .child(
                                div().text_sm().child(i18n::fmt1(
                                    t.settings_community_intro,
                                    "id",
                                    WECHAT_ID,
                                )),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        div().text_sm().child(format!(
                                            "{}  {}",
                                            t.settings_community_wechat_id, WECHAT_ID
                                        )),
                                    )
                                    .child(
                                        Button::new("community-copy-wechat")
                                            .small()
                                            .label(t.settings_community_copy)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.copy_wechat_id(cx);
                                            })),
                                    ),
                            ),
                    ),
            )
    }
}
