use crate::storage::GlobalHotkeyModifiers;
use eframe::egui;
use std::{
    collections::BTreeSet,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL,
            MOD_NOREPEAT, MOD_SHIFT,
        },
        WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY},
    },
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Binding {
    pub key: u8,
    modifiers: GlobalHotkeyModifiers,
}

impl Binding {
    pub fn new(shortcut: &str, modifiers: GlobalHotkeyModifiers) -> Option<Self> {
        if !(modifiers.ctrl || modifiers.alt || modifiers.shift) {
            return None;
        }
        match shortcut.as_bytes() {
            [key] if key.is_ascii_digit() || key.is_ascii_uppercase() => Some(Self {
                key: *key,
                modifiers,
            }),
            _ => None,
        }
    }

    fn flags(self) -> HOT_KEY_MODIFIERS {
        HOT_KEY_MODIFIERS(
            MOD_CONTROL.0 * u32::from(self.modifiers.ctrl)
                | MOD_ALT.0 * u32::from(self.modifiers.alt)
                | MOD_SHIFT.0 * u32::from(self.modifiers.shift),
        )
    }

    fn id(self) -> i32 {
        ((self.flags().0 << 8) | u32::from(self.key)) as i32
    }

    pub fn label(self) -> String {
        format!("{}+{}", self.modifiers.prefix(), char::from(self.key))
    }
}

pub enum Event {
    Pressed(Binding),
    Registration {
        requested: BTreeSet<Binding>,
        unavailable: Vec<Binding>,
    },
}

pub struct Hotkeys {
    commands: Option<Sender<BTreeSet<Binding>>>,
    events: Receiver<Event>,
    worker: Option<JoinHandle<()>>,
}

impl Hotkeys {
    pub fn spawn(ctx: egui::Context) -> std::io::Result<Self> {
        let (commands, requests) = mpsc::channel();
        let (report, events) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("global-hotkeys".into())
            .spawn(move || {
                listen(requests, |event| {
                    if report.send(event).is_ok() {
                        ctx.request_repaint();
                    }
                });
            })?;
        Ok(Self {
            commands: Some(commands),
            events,
            worker: Some(worker),
        })
    }

    pub fn register(&self, keys: BTreeSet<Binding>) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(keys);
        }
    }

    pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
        self.events.try_iter()
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.commands.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn listen(requests: Receiver<BTreeSet<Binding>>, report: impl Fn(Event)) {
    let hwnd = HWND::default();
    let mut message = MSG::default();
    // Thread-owned hotkeys post WM_HOTKEY to this message queue.
    unsafe { PeekMessageW(&mut message, hwnd, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) };
    let mut registered = BTreeSet::new();
    loop {
        let request = if registered.is_empty() {
            requests.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            requests.recv_timeout(Duration::from_millis(16))
        };
        match request {
            Ok(mut requested) => {
                requested = requests.try_iter().last().unwrap_or(requested);
                for &binding in registered.difference(&requested) {
                    unsafe {
                        let _ = UnregisterHotKey(hwnd, binding.id());
                    }
                }
                registered.retain(|key| requested.contains(key));
                let mut unavailable = Vec::new();
                for &binding in &requested {
                    if registered.contains(&binding) {
                        continue;
                    }
                    let result = unsafe {
                        RegisterHotKey(
                            hwnd,
                            binding.id(),
                            binding.flags() | MOD_NOREPEAT,
                            u32::from(binding.key),
                        )
                    };
                    if result.is_ok() {
                        registered.insert(binding);
                    } else {
                        unavailable.push(binding);
                    }
                }
                report(Event::Registration {
                    requested,
                    unavailable,
                });
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        while unsafe { PeekMessageW(&mut message, hwnd, WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool() }
        {
            if let Some(&binding) = registered
                .iter()
                .find(|binding| binding.id() as usize == message.wParam.0)
            {
                report(Event::Pressed(binding));
            }
        }
    }
    for binding in registered {
        unsafe {
            let _ = UnregisterHotKey(hwnd, binding.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_modifiers_change_the_registered_combination() {
        let legacy = Binding::new("J", GlobalHotkeyModifiers::default()).unwrap();
        let configured: GlobalHotkeyModifiers =
            serde_json::from_str(r#"{"ctrl":true,"alt":false,"shift":false}"#).unwrap();
        let changed = Binding::new("J", configured).unwrap();
        assert_eq!(legacy.label(), "Ctrl+Alt+Shift+J");
        assert_eq!(changed.label(), "Ctrl+J");
        assert_ne!(legacy.id(), changed.id());
        assert!(Binding::new(
            "J",
            GlobalHotkeyModifiers {
                ctrl: false,
                alt: false,
                shift: false
            },
        )
        .is_none());
    }
}
