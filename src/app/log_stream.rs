//! Streaming container logs via `wslc … container logs --follow`.
//!
//! Runs outside the SDK worker so follow does not block start/stop/list.

use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use gpui_kit::*;
use smol::Timer;

use crate::i18n;
use crate::wslc::cli;

use super::poll::recv_all;
use super::AppView;

pub(crate) enum LogStreamEvent {
    Line(String),
    Ended(Result<(), String>),
}

pub(crate) struct LogStream {
    pub rx: Receiver<LogStreamEvent>,
    child: Child,
}

impl LogStream {
    pub fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl AppView {
    pub(crate) fn open_container_logs(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.ops_disabled() {
            return;
        }
        let Some(item) = self.containers.get(index) else {
            return;
        };
        let key = Self::container_key(item);
        let title = key.clone();

        // Stop any previous follow before starting a new one.
        self.stop_log_stream();

        match spawn_log_follow(&key) {
            Ok(stream) => {
                self.logs_title = title.into();
                self.logs_text = SharedString::default();
                self.logs_modal_open = true;
                self.log_stream = Some(stream);
                self.log_stream_poll_generation =
                    self.log_stream_poll_generation.wrapping_add(1);
                let generation = self.log_stream_poll_generation;
                cx.spawn(async move |this, cx| {
                    loop {
                        Timer::after(Duration::from_millis(50)).await;
                        let cont = this
                            .update(cx, |this, cx| {
                                if this.log_stream_poll_generation != generation {
                                    return false;
                                }
                                this.poll_log_stream(cx)
                            })
                            .unwrap_or(false);
                        if !cont {
                            break;
                        }
                    }
                })
                .detach();
                cx.notify();
            }
            Err(err) => {
                let msg = i18n::fmt1(self.t().container_logs_failed, "err", err.to_string());
                self.set_status(msg, cx);
            }
        }
    }

    pub(crate) fn stop_log_stream(&mut self) {
        if let Some(stream) = self.log_stream.take() {
            stream.stop();
        }
        self.log_stream_poll_generation = self.log_stream_poll_generation.wrapping_add(1);
    }

    /// Returns whether polling should continue.
    pub(crate) fn poll_log_stream(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(stream) = self.log_stream.as_ref() else {
            return false;
        };
        let (events, disconnected) = recv_all(&stream.rx);
        for event in events {
            match event {
                LogStreamEvent::Line(line) => {
                    if self.logs_text.is_empty() {
                        self.logs_text = line.into();
                    } else {
                        let mut body = self.logs_text.to_string();
                        body.push('\n');
                        body.push_str(&line);
                        // Cap growth so a long follow does not unbounded-grow UI text.
                        const MAX: usize = 400_000;
                        if body.len() > MAX {
                            let keep = &body[body.len() - MAX..];
                            let start = keep.find('\n').map(|i| i + 1).unwrap_or(0);
                            body = keep[start..].to_string();
                        }
                        self.logs_text = body.into();
                    }
                }
                LogStreamEvent::Ended(Ok(())) => {
                    self.stop_log_stream();
                    cx.notify();
                    return false;
                }
                LogStreamEvent::Ended(Err(err)) => {
                    let msg = i18n::fmt1(self.t().container_logs_failed, "err", err);
                    if self.logs_text.is_empty() {
                        self.logs_text = msg.clone().into();
                    }
                    self.set_status(msg, cx);
                    self.stop_log_stream();
                    cx.notify();
                    return false;
                }
            }
        }
        if disconnected {
            self.stop_log_stream();
            cx.notify();
            return false;
        }
        cx.notify();
        true
    }
}

fn spawn_log_follow(container_key: &str) -> anyhow::Result<LogStream> {
    let mut child = cli::base_command()
        .args([
            "container",
            "logs",
            "--follow",
            "--tail",
            "500",
            "--timestamps",
            container_key,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| cli::map_spawn_err("spawn wslc logs", e))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("wslc logs: missing stdout"))?;
    let stderr = child.stderr.take();
    let (tx, rx): (Sender<LogStreamEvent>, Receiver<LogStreamEvent>) = mpsc::channel();

    thread::Builder::new()
        .name("wslc-log-follow".into())
        .spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if tx.send(LogStreamEvent::Line(line)).is_err() {
                            return;
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(LogStreamEvent::Ended(Err(err.to_string())));
                        return;
                    }
                }
            }
            if let Some(stderr) = stderr {
                let err = BufReader::new(stderr)
                    .lines()
                    .filter_map(Result::ok)
                    .collect::<Vec<_>>()
                    .join("\n");
                if !err.trim().is_empty() {
                    let _ = tx.send(LogStreamEvent::Line(err));
                }
            }
            let _ = tx.send(LogStreamEvent::Ended(Ok(())));
        })?;

    Ok(LogStream { rx, child })
}
