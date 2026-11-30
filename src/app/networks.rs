use gpui_kit::component::{
    ActiveTheme, Disableable as _, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    label::Label,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n;
use crate::wslc::CreateNetworkRequest;

use super::state::ConfirmAction;
use super::widgets::{
    list_header, modal_panel, modal_scrim, resource_list, resource_row, row_actions, status_badge,
};
use super::AppView;

impl AppView {
    pub(crate) fn open_network_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sdk_locked() || self.ops_disabled() {
            return;
        }
        self.network_name_input.update(cx, |state, cx| state.set_value("", window, cx));
        self.network_subnet_input.update(cx, |state, cx| state.set_value("", window, cx));
        self.network_gateway_input.update(cx, |state, cx| state.set_value("", window, cx));
        self.network_ipv6 = false;
        self.network_internal = false;
        self.network_modal_open = true;
        cx.notify();
    }

    pub(crate) fn dismiss_network_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.network_modal_open = false;
        self.network_name_input.update(cx, |state, cx| state.set_value("", window, cx));
        self.network_subnet_input.update(cx, |state, cx| state.set_value("", window, cx));
        self.network_gateway_input.update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub(crate) fn submit_create_network(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.sdk_locked() || self.busy {
            return;
        }
        let t = self.t();
        let name = self.network_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.set_status(t.network_name_empty, cx);
            return;
        }
        let request = CreateNetworkRequest {
            name,
            ipv6: self.network_ipv6,
            internal: self.network_internal,
            ipv4_subnet: self.network_subnet_input.read(cx).value().trim().to_string(),
            ipv4_gateway: self.network_gateway_input.read(cx).value().trim().to_string(),
        };
        let template = t.created_network;
        self.network_modal_open = false;
        self.with_busy(cx, move |client| {
            let info = client.create_network(request)?;
            Ok(i18n::fmt1(template, "name", &info.name))
        });
    }

    pub(crate) fn render_networks(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.t();
        v_flex()
            .size_full()
            .gap_3()
            .child(list_header(
                self.muted_count(
                    i18n::fmt1(t.networks_count, "count", self.networks.len().to_string()),
                    cx,
                ),
                Button::new("open-network-modal")
                    .small()
                    .primary()
                    .label(t.create)
                    .icon(IconName::Plus)
                    .disabled(self.ops_disabled())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_network_modal(window, cx);
                    })),
            ))
            .child(
                resource_list("network-list").child({
                    if self.networks.is_empty() {
                        v_flex().gap_1().w_full().child(self.empty_state(
                            t.no_networks_title,
                            t.no_networks_detail,
                            cx,
                        ))
                    } else {
                        v_flex().gap_1().w_full().children(
                            self.networks
                                .iter()
                                .enumerate()
                                .map(|(index, net)| {
                                    let name = net.name.clone();
                                    let flags = net.flags.clone();
                                    let meta = format!(
                                        "{} · {} · {} · {}",
                                        net.id.chars().take(12).collect::<String>(),
                                        net.driver,
                                        net.subnet,
                                        net.gateway
                                    );
                                    let ops_off = self.ops_disabled();
                                    resource_row(("network-row", index), self.selected_network == Some(index), cx)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.selected_network = Some(index);
                                            cx.notify();
                                        }))
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .font_medium()
                                                                .text_sm()
                                                                .truncate()
                                                                .child(name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .truncate()
                                                                .child(meta),
                                                        ),
                                                )
                                                .child(status_badge(flags, cx.theme().blue, cx))
                                                .child(
                                                    row_actions().child(
                                                        Button::new(("network-remove", index))
                                                            .small()
                                                            .danger()
                                                            .icon(IconName::Delete)
                                                            .tooltip(t.remove)
                                                            .disabled(ops_off)
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.selected_network = Some(index);
                                                                this.request_confirm(
                                                                    ConfirmAction::RemoveNetwork {
                                                                        name: name.clone(),
                                                                    },
                                                                    cx,
                                                                );
                                                            })),
                                                    ),
                                                ),
                                        )
                                })
                                .collect::<Vec<_>>(),
                        )
                    }
                }),
            )
    }

    pub(crate) fn render_network_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.t();
        let creating = self.busy && self.network_modal_open;
        modal_scrim(
            "create-network-modal",
            cx,
            modal_panel(cx)
                .child(div().font_semibold().text_base().child(t.create_network_title))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(t.create_network_intro),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(Label::new(t.network_name_label))
                        .child(Input::new(&self.network_name_input)),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(Label::new(t.network_subnet_label))
                        .child(Input::new(&self.network_subnet_input))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(t.network_subnet_hint),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(Label::new(t.network_gateway_label))
                        .child(Input::new(&self.network_gateway_input)),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("network-ipv6")
                                .small()
                                .label(t.network_ipv6)
                                .when(self.network_ipv6, |b| b.primary())
                                .disabled(creating)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.network_ipv6 = !this.network_ipv6;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("network-internal")
                                .small()
                                .label(t.network_internal)
                                .when(self.network_internal, |b| b.primary())
                                .disabled(creating)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.network_internal = !this.network_internal;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            Button::new("network-modal-cancel")
                                .label(t.close)
                                .disabled(creating)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.dismiss_network_modal(window, cx);
                                })),
                        )
                        .child(
                            Button::new("network-modal-submit")
                                .primary()
                                .label(if creating { t.working } else { t.create })
                                .icon(IconName::Plus)
                                .disabled(self.sdk_locked() || creating)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_create_network(window, cx);
                                })),
                        ),
                ),
        )
    }
}
