use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::vte::ansi::Rgb;
use parking_lot::Mutex;
use std::io::Write;
use std::sync::mpsc::Sender;
use std::sync::Arc;

#[derive(Clone)]
pub enum TerminalEvent {
    Wakeup,

    Bell,

    Title(String),

    ClipboardStore(String),

    /// OSC 52 paste request — formatter wraps clipboard text as an escape sequence.
    ClipboardLoad(Arc<dyn Fn(&str) -> String + Sync + Send + 'static>),

    /// Write bytes produced by the emulator (DSR replies, mode reports, …) to the PTY.
    PtyWrite(String),

    ColorRequest(usize, Arc<dyn Fn(Rgb) -> String + Sync + Send + 'static>),

    TextAreaSizeRequest(Arc<dyn Fn(WindowSize) -> String + Sync + Send + 'static>),

    Exit,
}

pub struct GpuiEventProxy {
    tx: Sender<TerminalEvent>,
    /// When set, `PtyWrite` is flushed to the PTY immediately (no wait for next frame).
    stdin_writer: Option<Arc<Mutex<Box<dyn Write + Send>>>>,
}

impl GpuiEventProxy {
    pub fn new(tx: Sender<TerminalEvent>) -> Self {
        Self {
            tx,
            stdin_writer: None,
        }
    }

    pub fn with_stdin_writer(
        tx: Sender<TerminalEvent>,
        stdin_writer: Arc<Mutex<Box<dyn Write + Send>>>,
    ) -> Self {
        Self {
            tx,
            stdin_writer: Some(stdin_writer),
        }
    }

    fn send(&self, event: TerminalEvent) {
        let _ = self.tx.send(event);
    }

    fn write_pty(&self, data: &str) {
        if let Some(writer) = &self.stdin_writer {
            let mut writer = writer.lock();
            let _ = writer.write_all(data.as_bytes());
            let _ = writer.flush();
        } else {
            self.send(TerminalEvent::PtyWrite(data.to_string()));
        }
    }
}

impl EventListener for GpuiEventProxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => {
                self.send(TerminalEvent::Wakeup);
            }
            Event::Bell => {
                self.send(TerminalEvent::Bell);
            }
            Event::Title(title) => {
                self.send(TerminalEvent::Title(title));
            }
            Event::ClipboardStore(_clipboard_type, data) => {
                self.send(TerminalEvent::ClipboardStore(data));
            }
            Event::ClipboardLoad(_clipboard_type, format) => {
                self.send(TerminalEvent::ClipboardLoad(format));
            }
            Event::Exit => {
                self.send(TerminalEvent::Exit);
            }
            Event::MouseCursorDirty => {}
            Event::PtyWrite(data) => {
                self.write_pty(&data);
            }
            Event::ColorRequest(index, format) => {
                self.send(TerminalEvent::ColorRequest(index, format));
            }
            Event::TextAreaSizeRequest(format) => {
                self.send(TerminalEvent::TextAreaSizeRequest(format));
            }
            Event::CursorBlinkingChange => {}
            Event::ResetTitle => {
                self.send(TerminalEvent::Title(String::new()));
            }
            Event::ChildExit(_exit_code) => {
                self.send(TerminalEvent::Exit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::mpsc::channel;

    #[test]
    fn test_event_proxy_creation() {
        let (tx, _rx) = channel();
        let _proxy = GpuiEventProxy::new(tx);
    }

    #[test]
    fn test_wakeup_event() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::Wakeup);

        let event = rx.recv().unwrap();
        assert!(matches!(event, TerminalEvent::Wakeup));
    }

    #[test]
    fn test_bell_event() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::Bell);

        let event = rx.recv().unwrap();
        assert!(matches!(event, TerminalEvent::Bell));
    }

    #[test]
    fn test_title_event() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::Title("Test Title".to_string()));

        let event = rx.recv().unwrap();
        match event {
            TerminalEvent::Title(title) => assert_eq!(title, "Test Title"),
            _ => panic!("Expected Title event"),
        }
    }

    #[test]
    fn test_clipboard_store_event() {
        use alacritty_terminal::term::ClipboardType;

        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::ClipboardStore(
            ClipboardType::Clipboard,
            "clipboard data".to_string(),
        ));

        let event = rx.recv().unwrap();
        match event {
            TerminalEvent::ClipboardStore(data) => assert_eq!(data, "clipboard data"),
            _ => panic!("Expected ClipboardStore event"),
        }
    }

    #[test]
    fn test_clipboard_load_event() {
        use alacritty_terminal::term::ClipboardType;
        use std::sync::Arc;

        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        let callback = Arc::new(|s: &str| s.to_string());
        proxy.send_event(Event::ClipboardLoad(ClipboardType::Clipboard, callback));

        let event = rx.recv().unwrap();
        assert!(matches!(event, TerminalEvent::ClipboardLoad(_)));
    }

    #[test]
    fn test_pty_write_sync() {
        let (tx, rx) = channel();
        let buf = Arc::new(Mutex::new(Cursor::new(Vec::<u8>::new())));
        let writer: Arc<Mutex<Box<dyn Write + Send>>> =
            Arc::new(Mutex::new(Box::new(SharedCursor(buf.clone()))));
        let proxy = GpuiEventProxy::with_stdin_writer(tx, writer);

        proxy.send_event(Event::PtyWrite("\x1b[1;1R".into()));

        assert!(rx.try_recv().is_err(), "PtyWrite should not go through channel");
        let data = buf.lock().get_ref().clone();
        assert_eq!(data, b"\x1b[1;1R");
    }

    struct SharedCursor(Arc<Mutex<Cursor<Vec<u8>>>>);

    impl Write for SharedCursor {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.lock().flush()
        }
    }

    #[test]
    fn test_exit_event() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::Exit);

        let event = rx.recv().unwrap();
        assert!(matches!(event, TerminalEvent::Exit));
    }

    #[test]
    fn test_reset_title_event() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::ResetTitle);

        let event = rx.recv().unwrap();
        match event {
            TerminalEvent::Title(title) => assert!(title.is_empty()),
            _ => panic!("Expected Title event"),
        }
    }

    #[test]
    fn test_ignored_events() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        proxy.send_event(Event::MouseCursorDirty);
        proxy.send_event(Event::CursorBlinkingChange);

        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn test_disconnected_channel() {
        let (tx, rx) = channel();
        let proxy = GpuiEventProxy::new(tx);

        drop(rx);

        proxy.send_event(Event::Wakeup);
    }
}
