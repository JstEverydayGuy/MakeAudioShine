use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Kind {
    Sound,
    Track,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum CollectionType {
    Sounds,
    Tracks,
    Both,
}
impl CollectionType {
    pub fn accepts(self, k: Kind) -> bool {
        match self {
            Self::Both => true,
            Self::Sounds => k == Kind::Sound,
            Self::Tracks => k == Kind::Track,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub file: String,
    pub kind: Kind,
    pub volume: f32,
    pub looping: bool,
    pub shortcut: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub kind: CollectionType,
    pub clips: Vec<Clip>,
}
impl Collection {
    pub fn change_clip_kind(&mut self, id: &str, kind: Kind) -> bool {
        if !self.kind.accepts(kind) {
            return false;
        }
        let Some(clip) = self.clips.iter_mut().find(|clip| clip.id == id) else {
            return false;
        };
        if clip.kind == kind {
            return false;
        }
        clip.kind = kind;
        true
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Library {
    pub collections: Vec<Collection>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            collections: vec![Collection {
                id: id(),
                name: "Gaming".into(),
                kind: CollectionType::Both,
                clips: vec![],
            }],
        }
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceChoice {
    pub name: String,
    pub ordinal: usize,
}
impl DeviceChoice {
    pub fn label(&self) -> String {
        if self.ordinal == 0 {
            self.name.clone()
        } else {
            format!("{} ({})", self.name, self.ordinal + 1)
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub root: PathBuf,
    pub colors: [[u8; 3]; 4],
    pub split: bool,
    pub sound_tiles: bool,
    pub track_tiles: bool,
    pub master: f32,
    pub sounds: f32,
    pub tracks: f32,
    pub overlap: bool,
    pub max_voices: usize,
    pub hotkeys: bool,
    pub global_hotkey_modifiers: GlobalHotkeyModifiers,
    pub remember: bool,
    pub last: String,
    pub stop_on_switch: bool,
    pub confirm_delete: bool,
    pub repeat_tracks: bool,
    pub input_device: Option<DeviceChoice>,
    pub output_device: Option<DeviceChoice>,
    pub send_device: Option<DeviceChoice>,
    pub vb_cable_disabled: bool,
    pub send_volume: f32,
    pub voice_passthrough: bool,
    pub mic_volume: f32,
    pub mic_muted: bool,
    pub mute_mic_during_playback: bool,
    pub switch_windows_mic: bool,
}
pub const OCEAN: [[u8; 3]; 4] = [[11, 19, 43], [28, 37, 65], [58, 80, 107], [91, 192, 190]];
impl Default for Settings {
    fn default() -> Self {
        Self {
            root: PathBuf::new(),
            colors: OCEAN,
            split: false,
            sound_tiles: true,
            track_tiles: false,
            master: 0.7,
            sounds: 1.,
            tracks: 1.,
            overlap: true,
            max_voices: 16,
            hotkeys: true,
            global_hotkey_modifiers: GlobalHotkeyModifiers::default(),
            remember: true,
            last: String::new(),
            stop_on_switch: false,
            confirm_delete: true,
            repeat_tracks: false,
            input_device: None,
            output_device: None,
            send_device: None,
            vb_cable_disabled: false,
            send_volume: 0.65,
            voice_passthrough: true,
            mic_volume: 0.8,
            mic_muted: false,
            mute_mic_during_playback: false,
            switch_windows_mic: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalHotkeyModifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Default for GlobalHotkeyModifiers {
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: true,
        }
    }
}

#[cfg(windows)]
impl GlobalHotkeyModifiers {
    pub fn prefix(self) -> String {
        [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ]
        .into_iter()
        .filter_map(|(enabled, label)| enabled.then_some(label))
        .collect::<Vec<_>>()
        .join("+")
    }
}
pub fn id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}
pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}
#[cfg(windows)]
pub fn remove_installed_data() -> std::io::Result<()> {
    let executable = std::env::current_exe()?;
    let folder = executable.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Missing installation folder",
        )
    })?;
    if !folder.join("Uninstall.exe").is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Missing Make Audio Shine uninstaller",
        ));
    }
    // Windows remove_dir_all does not traverse directory symlinks or junctions.
    for result in [
        fs::remove_dir_all(folder.join("Collections")),
        fs::remove_file(folder.join("settings.json")),
    ] {
        if let Err(error) = result {
            if error.kind() != std::io::ErrorKind::NotFound {
                return Err(error);
            }
        }
    }
    Ok(())
}

pub fn config_dir() -> PathBuf {
    let dir = app_dir();
    if writable(&dir) {
        return dir;
    }
    let fallback = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("LetMemeShine");
    let _ = fs::create_dir_all(&fallback);
    fallback
}
fn writable(dir: &Path) -> bool {
    let p = dir.join(format!(".write-test-{}", id()));
    match fs::OpenOptions::new().create_new(true).write(true).open(&p) {
        Ok(f) => {
            drop(f);
            let _ = fs::remove_file(p);
            true
        }
        Err(_) => false,
    }
}
pub fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    match fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.to_string()),
    }
}
pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let parent = path.parent().ok_or("Missing parent")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = parent.join(format!(".save-{}.tmp", id()));
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}
pub fn load_library(root: &Path) -> Result<Library, String> {
    fs::create_dir_all(root.join("audio")).map_err(|e| e.to_string())?;
    let mut l: Library = read(&root.join("library.json"))?;
    if l.collections.is_empty() {
        l = Library::default();
    }
    Ok(l)
}
pub fn import(root: &Path, path: &Path, kind: Kind) -> Result<Clip, String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !["wav", "mp3", "flac", "ogg", "m4a", "aac", "mp4"].contains(&ext.as_str()) {
        return Err("Unsupported audio extension".into());
    }
    let id = id();
    let file = format!("{id}.{ext}");
    fs::copy(path, root.join("audio").join(&file)).map_err(|e| e.to_string())?;
    Ok(Clip {
        id,
        name: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        file,
        kind,
        volume: 1.,
        looping: false,
        shortcut: String::new(),
    })
}
pub fn clip_path(root: &Path, clip: &Clip) -> Result<PathBuf, String> {
    let p = Path::new(&clip.file);
    if p.components().count() != 1
        || !matches!(p.components().next(), Some(std::path::Component::Normal(_)))
    {
        return Err("Invalid library file path".into());
    }
    Ok(root.join("audio").join(p))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn type_rules() {
        assert!(CollectionType::Both.accepts(Kind::Sound));
        assert!(!CollectionType::Sounds.accepts(Kind::Track));
        assert!(CollectionType::Tracks.accepts(Kind::Track));
    }
    #[test]
    fn settings_roundtrip() {
        let legacy: Settings = serde_json::from_str(r#"{"master":0.4}"#).unwrap();
        assert!(legacy.input_device.is_none());
        assert!(legacy.output_device.is_none());
        let s = Settings {
            output_device: Some(DeviceChoice {
                name: "USB headset".into(),
                ordinal: 1,
            }),
            ..legacy
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.colors, OCEAN);
        assert!(back.output_device == s.output_device);
    }

    #[test]
    fn reclassify_clip_preserves_the_audio_entry() {
        let clip = Clip {
            id: "clip-1".into(),
            name: "Bell".into(),
            file: "bell.wav".into(),
            kind: Kind::Sound,
            volume: 0.6,
            looping: true,
            shortcut: "B".into(),
        };
        let mut collection = Collection {
            id: "collection".into(),
            name: "Favorite clips".into(),
            kind: CollectionType::Sounds,
            clips: vec![clip],
        };
        assert!(!collection.change_clip_kind("clip-1", Kind::Track));
        collection.kind = CollectionType::Both;
        assert!(collection.change_clip_kind("clip-1", Kind::Track));
        assert!(!collection.change_clip_kind("clip-1", Kind::Track));
        assert_eq!(collection.clips[0].kind, Kind::Track);
        assert_eq!(collection.clips[0].file, "bell.wav");
        assert_eq!(collection.clips[0].shortcut, "B");
        assert_eq!(collection.clips[0].volume, 0.6);
        assert!(collection.clips[0].looping);
        assert!(collection.change_clip_kind("clip-1", Kind::Sound));
        assert_eq!(collection.clips[0].kind, Kind::Sound);
    }
}
