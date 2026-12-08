use crate::{
    audio::Audio,
    devices::{DeviceList, Direction, InputMeter},
    storage::{self, Clip, Collection, CollectionType, Kind, Library, Settings, OCEAN},
};
use eframe::egui::Color32;
use std::{collections::HashMap, path::PathBuf};
#[path = "app_view.rs"]
mod view;

const THEMES: [(&str, [[u8; 3]; 4]); 5] = [
    ("Ocean", OCEAN),
    (
        "Forest",
        [[16, 31, 27], [32, 52, 43], [54, 85, 72], [165, 214, 167]],
    ),
    (
        "Lavender",
        [[25, 21, 43], [48, 38, 65], [84, 69, 104], [201, 182, 242]],
    ),
    (
        "Ember",
        [[36, 25, 27], [59, 41, 41], [103, 70, 65], [255, 180, 134]],
    ),
    (
        "Graphite",
        [[21, 23, 26], [36, 40, 46], [68, 75, 85], [182, 206, 223]],
    ),
];
fn color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
fn label(k: CollectionType) -> &'static str {
    match k {
        CollectionType::Sounds => "Sounds only",
        CollectionType::Tracks => "Tracks only",
        CollectionType::Both => "Sounds & tracks",
    }
}
fn kind_label(k: Kind) -> &'static str {
    if k == Kind::Sound {
        "Sounds"
    } else {
        "Tracks"
    }
}
#[derive(Clone)]
enum Dialog {
    Collection {
        target: Option<String>,
        name: String,
        kind: CollectionType,
    },
    Clip(Clip),
    DeleteCollection(String),
    DeleteClip(String),
    Move(Clip),
}

pub struct App {
    settings: Settings,
    lib: Library,
    config: PathBuf,
    selected: String,
    audio: Audio,
    #[cfg(windows)]
    capture_defaults: crate::windows_input::CaptureDefaults,
    #[cfg(windows)]
    global_hotkeys: Option<crate::global_hotkeys::Hotkeys>,
    #[cfg(windows)]
    registered_shortcuts: std::collections::BTreeSet<crate::global_hotkeys::Binding>,
    #[cfg(windows)]
    hotkey_status: String,
    device_lists: Option<(DeviceList, DeviceList)>,
    input_meter: Option<InputMeter>,
    devices_status: String,
    clip_drag: Option<view::ClipDrag>,
    search: String,
    search_open: bool,
    muted: bool,
    last_clip: Option<String>,
    durations: HashMap<String, Option<std::time::Duration>>,
    settings_open: bool,
    tab: usize,
    dialog: Option<Dialog>,
    status: String,
    blocked: bool,
    dirty: bool,
    prefs_dirty: bool,
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let dir = storage::config_dir();
        let config = dir.join("settings.json");
        let first_run = !config.exists();
        let (mut settings, mut status, mut blocked) = match storage::read::<Settings>(&config) {
            Ok(s) => (s, String::new(), false),
            Err(e) => (Settings::default(), e, true),
        };
        if settings.root.as_os_str().is_empty() {
            settings.root = dir.join("Collections");
        }
        let lib = match storage::load_library(&settings.root) {
            Ok(l) => l,
            Err(e) => {
                status = e;
                blocked = true;
                Library::default()
            }
        };
        let selected = if settings.remember && lib.collections.iter().any(|c| c.id == settings.last)
        {
            settings.last.clone()
        } else {
            lib.collections[0].id.clone()
        };
        crate::design::install_fonts(&cc.egui_ctx);
        #[cfg(windows)]
        let (global_hotkeys, hotkey_status) =
            match crate::global_hotkeys::Hotkeys::spawn(cc.egui_ctx.clone()) {
                Ok(hotkeys) => (Some(hotkeys), String::new()),
                Err(error) => (None, format!("Could not start Windows hotkeys: {error}")),
            };
        let mut app = Self {
            settings,
            lib,
            config,
            selected,
            audio: Audio::new(),
            #[cfg(windows)]
            capture_defaults: Default::default(),
            #[cfg(windows)]
            global_hotkeys,
            #[cfg(windows)]
            registered_shortcuts: Default::default(),
            #[cfg(windows)]
            hotkey_status,
            device_lists: None,
            input_meter: None,
            devices_status: String::new(),
            clip_drag: None,
            search: String::new(),
            search_open: false,
            muted: false,
            last_clip: None,
            durations: HashMap::new(),
            settings_open: first_run && !blocked,
            tab: if first_run { 2 } else { 0 },
            dialog: None,
            status,
            blocked,
            dirty: false,
            prefs_dirty: first_run,
        };
        app.refresh_devices();
        if app.status.is_empty() && app.settings.switch_windows_mic {
            app.status.clone_from(&app.devices_status);
        }
        if app.status.is_empty() && !app.audio.mic_active() {
            app.status.clone_from(&app.devices_status);
        }
        app
    }

    fn connect_voice_passthrough(&mut self) {
        if self.settings.voice_passthrough
            && self.settings.send_device.is_some()
            && !self.audio.mic_active()
        {
            self.devices_status = match self.audio.start_mic(&self.settings) {
                Ok(()) => "Voice passthrough is active.".into(),
                Err(error) => error,
            };
        }
        #[cfg(windows)]
        if self.settings.switch_windows_mic && self.settings.send_device.is_some() {
            if self.settings.input_device.is_none() {
                let inputs = DeviceList::scan(Direction::Input);
                let physical = inputs.choices.ok().and_then(|choices| {
                    choices.into_iter().find(|choice| {
                        Some(choice.name.as_str()) == inputs.default_name.as_deref()
                            && !crate::devices::is_vb_cable_output(&choice.name)
                    })
                });
                let Some(physical) = physical else {
                    self.devices_status =
                        "Choose your physical microphone before enabling automatic switching."
                            .into();
                    return;
                };
                self.settings.input_device = Some(physical);
                self.prefs_dirty = true;
            }
            if let Err(error) = self.capture_defaults.switch() {
                self.devices_status = format!("Could not switch Windows microphone: {error}");
            }
        }
    }

    fn restore_windows_input(&mut self) {
        #[cfg(windows)]
        if let Err(error) = self.capture_defaults.restore() {
            self.devices_status =
                format!("Could not restore the previous Windows microphone: {error}");
            self.status.clone_from(&self.devices_status);
        }
    }
    fn current(&self) -> &Collection {
        self.lib
            .collections
            .iter()
            .find(|c| c.id == self.selected)
            .unwrap_or(&self.lib.collections[0])
    }
    fn current_mut(&mut self) -> &mut Collection {
        let i = self
            .lib
            .collections
            .iter()
            .position(|c| c.id == self.selected)
            .unwrap_or(0);
        &mut self.lib.collections[i]
    }
    fn select(&mut self, id: String) {
        if self.selected != id {
            if self.settings.stop_on_switch {
                self.audio.stop_all();
            }
            self.selected = id;
            self.clip_drag = None;
            self.search.clear();
            self.search_open = false;
            self.settings.last = self.selected.clone();
            self.prefs_dirty = true;
        }
    }
    fn save(&mut self) {
        if self.blocked {
            return;
        }
        if self.dirty {
            match storage::write(&self.settings.root.join("library.json"), &self.lib) {
                Ok(()) => self.dirty = false,
                Err(e) => {
                    self.status = format!("Library save failed: {e}");
                    self.dirty = false;
                }
            }
        }
        if self.prefs_dirty {
            match storage::write(&self.config, &self.settings) {
                Ok(()) => {}
                Err(e) => self.status = format!("Settings save failed: {e}"),
            };
            self.prefs_dirty = false;
        }
    }
    fn play(&mut self, c: &Clip) {
        let res = storage::clip_path(&self.settings.root, c)
            .and_then(|p| self.audio.play(c, &p, &self.settings, self.muted));
        match res {
            Ok(warning) => {
                self.status = warning.unwrap_or_default();
                self.last_clip = Some(c.id.clone());
            }
            Err(error) => self.status = error,
        }
    }
    fn change_clip_kind(&mut self, id: &str, kind: Kind) {
        if !self.blocked && self.current_mut().change_clip_kind(id, kind) {
            self.audio.stop(id);
            self.status.clear();
            self.dirty = true;
        }
    }

    fn refresh_devices(&mut self) {
        let input = DeviceList::scan(Direction::Input);
        let output = DeviceList::scan(Direction::Output);
        for (selection, devices, is_cable) in [
            (
                &mut self.settings.input_device,
                &input,
                crate::devices::is_vb_cable_output as fn(&str) -> bool,
            ),
            (
                &mut self.settings.output_device,
                &output,
                crate::devices::is_vb_cable_input,
            ),
        ] {
            let selected_name = selection
                .as_ref()
                .map(|choice| choice.name.as_str())
                .or(devices.default_name.as_deref());
            if selected_name.is_some_and(is_cable) {
                if let Some(physical) = devices
                    .choices
                    .as_ref()
                    .ok()
                    .and_then(|list| list.iter().find(|choice| !is_cable(&choice.name)))
                {
                    *selection = Some(physical.clone());
                    self.prefs_dirty = true;
                }
            }
        }
        if let Ok(choices) = &output.choices {
            let previous = self.settings.send_device.as_ref();
            let send = if self.settings.vb_cable_disabled {
                None
            } else {
                previous
                    .filter(|choice| {
                        crate::devices::is_vb_cable_input(&choice.name) && choices.contains(choice)
                    })
                    .or_else(|| {
                        choices
                            .iter()
                            .find(|choice| crate::devices::is_vb_cable_input(&choice.name))
                    })
                    .cloned()
            };
            if self.settings.send_device != send {
                self.restore_windows_input();
                self.audio.disconnect_send();
                self.settings.send_device = send;
                self.prefs_dirty = true;
            }
        }
        if self.settings.output_device.as_ref().is_some_and(|choice| {
            output
                .choices
                .as_ref()
                .is_ok_and(|list| !list.contains(choice))
        }) {
            self.audio.stop_all();
        }
        self.device_lists = Some((input, output));
        self.connect_voice_passthrough();
    }
    fn import_paths(&mut self, paths: Vec<PathBuf>, kind: Kind) {
        if self.blocked {
            return;
        }
        if !self.current().kind.accepts(kind) {
            self.status = "This collection does not accept that audio type.".into();
            return;
        }
        self.status.clear();
        let mut failure_count = 0;
        for path in paths {
            let imported = Audio::probe(&path).and_then(|duration| {
                storage::import(&self.settings.root, &path, kind).map(|clip| (clip, duration))
            });
            match imported {
                Ok((clip, duration)) => {
                    self.durations.insert(clip.file.clone(), duration);
                    self.current_mut().clips.push(clip);
                    self.dirty = true;
                }
                Err(error) => {
                    failure_count += 1;
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy();
                    self.status = format!("Could not import {name}: {error}");
                }
            }
        }
        if failure_count > 1 {
            self.status = format!(
                "{failure_count} files could not be imported. {}",
                self.status
            );
        }
    }
    fn import_dialog(&mut self, kind: Kind) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Audio", &["wav", "mp3", "flac", "ogg", "m4a", "aac", "mp4"])
            .pick_files()
        {
            self.import_paths(paths, kind);
        }
    }
    fn remove_clip(&mut self, id: &str) {
        self.audio.stop(id);
        for c in &mut self.lib.collections {
            c.clips.retain(|v| v.id != id);
        }
        self.dirty = true;
    }
    fn remove_collection(&mut self, id: &str) {
        if let Some(c) = self.lib.collections.iter().find(|c| c.id == id) {
            for v in &c.clips {
                self.audio.stop(&v.id);
            }
        }
        self.lib.collections.retain(|c| c.id != id);
        if self.lib.collections.is_empty() {
            self.lib = Library::default();
        }
        if self.selected == id {
            self.select(self.lib.collections[0].id.clone());
        }
        self.dirty = true;
    }
    fn open_root(&mut self, root: PathBuf) {
        if self.dirty {
            self.save();
        }
        match storage::load_library(&root) {
            Ok(lib) => {
                self.audio.stop_all();
                self.lib = lib;
                self.last_clip = None;
                self.durations.clear();
                self.settings.root = root;
                self.selected = self.lib.collections[0].id.clone();
                self.settings.last = self.selected.clone();
                self.blocked = false;
                self.dirty = true;
                self.prefs_dirty = true;
                self.status = "Library location changed. Previous library remains intact.".into();
            }
            Err(e) => self.status = e,
        }
    }
}
