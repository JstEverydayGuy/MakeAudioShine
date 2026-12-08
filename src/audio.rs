use crate::{
    devices::{self, Direction, MicInput},
    storage::{Clip, DeviceChoice, Kind, Settings},
};
use cpal::traits::DeviceTrait;
use rodio::{source::SineWave, Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use std::{
    fs::File,
    io::BufReader,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};

struct Output {
    name: String,
    stream: OutputStream,
    failed: Arc<AtomicBool>,
}

impl Output {
    fn open(device: cpal::Device) -> Result<Self, String> {
        let name = device.name().map_err(|error| error.to_string())?;
        let failed = Arc::new(AtomicBool::new(false));
        let callback = Arc::clone(&failed);
        let mut stream = OutputStreamBuilder::from_device(device)
            .and_then(|builder| {
                builder
                    .with_error_callback(move |_| callback.store(true, Relaxed))
                    .open_stream()
            })
            .map_err(|error| format!("Could not open {name}: {error}"))?;
        stream.log_on_drop(false);
        Ok(Self {
            name,
            stream,
            failed,
        })
    }

    fn sink(&self) -> Sink {
        Sink::connect_new(self.stream.mixer())
    }
}

struct Voice {
    id: String,
    name: String,
    kind: Kind,
    gain: f32,
    duration: Option<Duration>,
    monitor: Option<Sink>,
    send: Option<Sink>,
}

impl Voice {
    fn sinks(&self) -> impl Iterator<Item = &Sink> {
        self.monitor.iter().chain(&self.send)
    }

    fn active(&self) -> bool {
        self.sinks().any(|sink| !sink.empty())
    }

    fn primary(&self) -> Option<&Sink> {
        self.sinks().find(|sink| !sink.empty())
    }

    fn set_paused(&self, paused: bool) {
        for sink in self.sinks() {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }

    fn set_levels(&self, settings: &Settings, muted: bool) {
        let category = match self.kind {
            Kind::Sound => settings.sounds,
            Kind::Track => settings.tracks,
        };
        let gain = category * self.gain;
        if let Some(sink) = &self.monitor {
            sink.set_volume(if muted { 0.0 } else { gain * settings.master });
        }
        if let Some(sink) = &self.send {
            sink.set_volume(gain * settings.send_volume);
        }
    }
}

pub struct Audio {
    monitor: Option<Output>,
    send: Option<Output>,
    mic: Option<(MicInput, Sink)>,
    output_test: Option<Sink>,
    voices: Vec<Voice>,
}

impl Audio {
    pub fn new() -> Self {
        Self {
            monitor: None,
            send: None,
            mic: None,
            output_test: None,
            voices: Vec::new(),
        }
    }

    pub fn device_error(&mut self) -> Option<String> {
        let mut error = None;
        if self
            .monitor
            .as_ref()
            .is_some_and(|output| output.failed.load(Relaxed))
        {
            self.monitor = None;
            self.output_test = None;
            for voice in &mut self.voices {
                voice.monitor = None;
            }
            error = Some("Monitor output disconnected. Check Settings → Audio.".into());
        }
        if self
            .send
            .as_ref()
            .is_some_and(|output| output.failed.load(Relaxed))
        {
            self.disconnect_send();
            error = Some("Mic send disconnected. Check Settings → Audio.".into());
        }
        if self.mic.as_ref().is_some_and(|(mic, _)| mic.interrupted()) {
            self.stop_mic();
            error = Some(
                "Microphone disconnected. Restart voice passthrough in Audio settings.".into(),
            );
        }
        if error.is_some() {
            self.voices
                .retain(|voice| voice.monitor.is_some() || voice.send.is_some());
        }
        error
    }

    pub fn cleanup(&mut self) -> Option<String> {
        let finished = self
            .voices
            .iter()
            .find(|voice| voice.kind == Kind::Track && !voice.active())
            .map(|voice| voice.id.clone());
        self.voices.retain(Voice::active);
        if self.output_test.as_ref().is_some_and(Sink::empty) {
            self.output_test = None;
        }
        if self.output_test.is_none() && !self.voices.iter().any(|voice| voice.monitor.is_some()) {
            self.monitor = None;
        }
        if self.mic.is_none() && !self.voices.iter().any(|voice| voice.send.is_some()) {
            self.send = None;
        }
        finished
    }

    fn track_voice(&self) -> Option<&Voice> {
        self.voices
            .iter()
            .find(|voice| voice.kind == Kind::Track && voice.active())
    }

    pub fn track_id(&self) -> Option<&str> {
        self.track_voice().map(|voice| voice.id.as_str())
    }

    pub fn track_name(&self) -> Option<&str> {
        self.track_voice().map(|voice| voice.name.as_str())
    }

    pub fn track_duration(&self) -> Option<Duration> {
        self.track_voice()?.duration
    }

    pub fn latest_sound(&self) -> Option<&str> {
        self.voices
            .iter()
            .rev()
            .find(|voice| voice.kind == Kind::Sound && voice.active())
            .map(|voice| voice.name.as_str())
    }

    pub fn probe(path: &Path) -> Result<Option<Duration>, String> {
        let mut decoder = decode(path)?;
        let duration = duration(path, &decoder);
        catch_unwind(AssertUnwindSafe(|| decoder.next()))
            .map_err(|_| "The decoder could not read this audio file.".to_owned())?
            .ok_or_else(|| "This file contains no playable audio.".to_owned())?;
        Ok(duration)
    }

    pub fn active(&self, id: &str) -> bool {
        self.voices
            .iter()
            .any(|voice| voice.id == id && voice.active())
    }

    pub fn busy(&self) -> bool {
        self.output_test.is_some()
            || self.mic.is_some()
            || self
                .voices
                .iter()
                .flat_map(Voice::sinks)
                .any(|sink| !sink.empty() && !sink.is_paused())
    }

    pub fn stop_all(&mut self) {
        self.voices.clear();
        self.output_test = None;
    }

    pub fn stop(&mut self, id: &str) {
        self.voices.retain(|voice| voice.id != id);
    }

    pub fn disconnect_send(&mut self) {
        self.stop_mic();
        for voice in &mut self.voices {
            voice.send = None;
        }
        self.voices.retain(|voice| voice.monitor.is_some());
        self.send = None;
    }

    pub fn change_output(
        &mut self,
        monitor: Option<&DeviceChoice>,
        _settings: &Settings,
    ) -> Result<(), String> {
        let device = monitor_device(monitor)?;
        let output = Output::open(device)?;
        self.stop_all();
        self.monitor = Some(output);
        Ok(())
    }

    pub fn change_send(
        &mut self,
        send: Option<&DeviceChoice>,
        settings: &Settings,
    ) -> Result<(), String> {
        let Some(choice) = send else {
            self.disconnect_send();
            return Ok(());
        };
        let output = open_send(choice, settings)?;
        self.stop_all();
        self.stop_mic();
        self.send = Some(output);
        Ok(())
    }

    fn monitor_output(&mut self, settings: &Settings) -> Result<&Output, String> {
        if self.monitor.is_none() {
            let device = monitor_device(settings.output_device.as_ref())?;
            self.monitor = Some(Output::open(device)?);
        }
        Ok(self.monitor.as_ref().expect("opened monitor output"))
    }

    fn send_output(&mut self, settings: &Settings) -> Result<&Output, String> {
        if self.send.is_none() {
            let choice = settings
                .send_device
                .as_ref()
                .ok_or("Choose a Mic send device first.")?;
            self.send = Some(open_send(choice, settings)?);
        }
        let output = self.send.as_ref().expect("opened send output");
        if let Some(monitor) = &self.monitor {
            check_different_outputs(&output.name, &monitor.name)?;
        }
        Ok(output)
    }

    pub fn start_mic(&mut self, settings: &Settings) -> Result<(), String> {
        let choice = settings
            .send_device
            .as_ref()
            .ok_or("Choose a Mic send device first.")?;
        let input = Direction::Input.resolve(settings.input_device.as_ref())?;
        let name = input.name().map_err(|error| error.to_string())?;
        if devices::is_vb_cable_output(&name) || devices::same_cable(&name, &choice.name) {
            return Err(
                "Choose your physical microphone as Input device to avoid an audio loop.".into(),
            );
        }
        let sink = self.send_output(settings)?.sink();
        let (mic, source) = MicInput::start(input)?;
        sink.set_volume(self.mic_level(settings));
        sink.append(source);
        self.mic = Some((mic, sink));
        Ok(())
    }

    pub fn stop_mic(&mut self) {
        self.mic = None;
    }

    pub fn mic_active(&self) -> bool {
        self.mic.is_some()
    }

    pub fn mic_muted_for_playback(&self, settings: &Settings) -> bool {
        settings.mute_mic_during_playback
            && self
                .voices
                .iter()
                .flat_map(Voice::sinks)
                .any(|sink| !sink.empty() && !sink.is_paused())
    }

    fn mic_level(&self, settings: &Settings) -> f32 {
        if settings.mic_muted || self.mic_muted_for_playback(settings) {
            0.0
        } else {
            settings.mic_volume.clamp(0.0, 1.0)
        }
    }

    pub fn update_mic_level(&self, settings: &Settings) {
        if let Some((_, sink)) = &self.mic {
            sink.set_volume(self.mic_level(settings));
        }
    }

    fn silence_mic_before_playback(&self, settings: &Settings) {
        if settings.mute_mic_during_playback {
            if let Some((_, sink)) = &self.mic {
                sink.set_volume(0.0);
            }
        }
    }

    pub fn test_output(&mut self, settings: &Settings) -> Result<(), String> {
        let sink = self.monitor_output(settings)?.sink();
        sink.set_volume(settings.master.clamp(0.0, 1.0) * 0.18);
        sink.append(
            SineWave::new(440.0)
                .take_duration(Duration::from_millis(350))
                .fade_in(Duration::from_millis(20)),
        );
        self.output_test = Some(sink);
        Ok(())
    }

    pub fn play(
        &mut self,
        clip: &Clip,
        path: &Path,
        settings: &Settings,
        muted: bool,
    ) -> Result<Option<String>, String> {
        if let Some(voice) = self.track_voice().filter(|voice| voice.id == clip.id) {
            let paused = !voice.primary().is_some_and(Sink::is_paused);
            if !paused {
                self.silence_mic_before_playback(settings);
            }
            voice.set_paused(paused);
            self.update_mic_level(settings);
            return Ok(None);
        }
        if clip.kind == Kind::Sound && !settings.overlap {
            self.stop(&clip.id);
        }
        if clip.kind == Kind::Sound
            && self
                .voices
                .iter()
                .filter(|voice| voice.kind == Kind::Sound && voice.active())
                .count()
                >= settings.max_voices
        {
            return Err("Sound voice limit reached".into());
        }
        let decoder = decode(path)?;
        let duration = duration(path, &decoder);
        let mut monitor_error = None;
        let monitor = match self.monitor_output(settings) {
            Ok(output) => Some(output.sink()),
            Err(error) => {
                monitor_error = Some(error);
                None
            }
        };
        let mut send_error = None;
        let send = if settings.send_device.is_some() {
            match self.send_output(settings) {
                Ok(output) => Some(output.sink()),
                Err(error) => {
                    send_error = Some(error);
                    None
                }
            }
        } else {
            None
        };
        if monitor.is_none() && send.is_none() {
            return Err(send_error
                .or(monitor_error)
                .unwrap_or_else(|| "No audio output is available.".into()));
        }
        let second = if monitor.is_some() && send.is_some() {
            Some(decode(path)?)
        } else {
            None
        };
        let voice = Voice {
            id: clip.id.clone(),
            name: clip.name.clone(),
            kind: clip.kind,
            gain: clip.volume,
            duration,
            monitor,
            send,
        };
        voice.set_levels(settings, muted);
        voice.set_paused(true);
        if let Some(sink) = &voice.monitor {
            append(sink, decoder, clip.looping);
        } else if let Some(sink) = &voice.send {
            append(sink, decoder, clip.looping);
        }
        if let (Some(sink), Some(decoder)) = (&voice.send, second) {
            append(sink, decoder, clip.looping);
        }
        if clip.kind == Kind::Track {
            self.voices.retain(|voice| voice.kind != Kind::Track);
        }
        self.silence_mic_before_playback(settings);
        voice.set_paused(false);
        self.voices.push(voice);
        Ok(send_error.or(monitor_error))
    }

    pub fn update_volume(&self, settings: &Settings, muted: bool) {
        self.update_mic_level(settings);
        if let Some(test) = &self.output_test {
            test.set_volume(if muted {
                0.0
            } else {
                settings.master.clamp(0.0, 1.0) * 0.18
            });
        }
        for voice in &self.voices {
            voice.set_levels(settings, muted);
        }
    }

    pub fn track(&self) -> Option<(Duration, bool)> {
        let sink = self.track_voice()?.primary()?;
        Some((sink.get_pos(), sink.is_paused()))
    }

    pub fn toggle_track(&self, settings: &Settings) {
        if let Some(voice) = self.track_voice() {
            let paused = !voice.primary().is_some_and(Sink::is_paused);
            if !paused {
                self.silence_mic_before_playback(settings);
            }
            voice.set_paused(paused);
            self.update_mic_level(settings);
        }
    }

    pub fn seek(&self, pos: Duration) -> Result<(), String> {
        let Some(voice) = self.track_voice() else {
            return Ok(());
        };
        let mut error = None;
        for sink in voice.sinks().filter(|sink| !sink.empty()) {
            if let Err(failure) = sink.try_seek(pos) {
                error = Some(failure.to_string());
            }
        }
        error.map_or(Ok(()), Err)
    }
}

type FileDecoder = Decoder<BufReader<File>>;

fn decode(path: &Path) -> Result<FileDecoder, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    // The File constructor supplies the size and seekability Symphonia needs for MP4/M4A.
    catch_unwind(AssertUnwindSafe(|| Decoder::try_from(file)))
        .map_err(|_| "The decoder could not open this audio file.".to_owned())?
        .map_err(|error| error.to_string())
}

fn duration(path: &Path, decoder: &FileDecoder) -> Option<Duration> {
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
    {
        if let Ok(wav) = hound::WavReader::open(path) {
            let rate = wav.spec().sample_rate;
            if rate != 0 {
                return Some(Duration::from_secs_f64(
                    f64::from(wav.duration()) / f64::from(rate),
                ));
            }
        }
    }
    decoder.total_duration()
}

fn append(sink: &Sink, decoder: FileDecoder, looping: bool) {
    if looping {
        sink.append(decoder.repeat_infinite());
    } else {
        sink.append(decoder);
    }
}

fn open_send(choice: &DeviceChoice, settings: &Settings) -> Result<Output, String> {
    if !devices::is_vb_cable_input(&choice.name) {
        return Err("Choose a VB-Cable playback device for mic send.".into());
    }
    if let Ok(monitor) = monitor_device(settings.output_device.as_ref()) {
        check_different_outputs(
            &choice.name,
            &monitor.name().map_err(|error| error.to_string())?,
        )?;
    }
    Output::open(Direction::Output.resolve(Some(choice))?)
}

fn monitor_device(selection: Option<&DeviceChoice>) -> Result<cpal::Device, String> {
    let device = Direction::Output.resolve(selection)?;
    let name = device.name().map_err(|error| error.to_string())?;
    if devices::is_vb_cable_input(&name) {
        return Err("Choose speakers or headphones for Monitor output. VB-Cable sends audio to the voice app.".into());
    }
    Ok(device)
}

fn check_different_outputs(send: &str, monitor: &str) -> Result<(), String> {
    if send == monitor {
        return Err("Choose different devices for Monitor output and Mic send.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_mute_restores_gain_after_pause_and_respects_manual_mute() {
        let mut audio = Audio::new();
        let (send, _queue) = Sink::new();
        send.append(SineWave::new(440.0));
        audio.voices.push(Voice {
            id: "track".into(),
            name: "Test track".into(),
            kind: Kind::Track,
            gain: 1.0,
            duration: None,
            monitor: None,
            send: Some(send),
        });
        let mut settings = Settings {
            mic_volume: 0.4,
            mute_mic_during_playback: true,
            ..Settings::default()
        };
        assert_eq!(audio.mic_level(&settings), 0.0);
        audio.toggle_track(&settings);
        assert_eq!(audio.mic_level(&settings), 0.4);
        audio.toggle_track(&settings);
        assert_eq!(audio.mic_level(&settings), 0.0);
        settings.mic_muted = true;
        audio.stop_all();
        assert_eq!(audio.mic_level(&settings), 0.0);
        settings.mic_muted = false;
        assert_eq!(audio.mic_level(&settings), 0.4);
    }

    #[test]
    fn muting_monitor_preserves_mic_send_level() {
        let (monitor, _monitor_queue) = Sink::new();
        let (send, _send_queue) = Sink::new();
        let voice = Voice {
            id: "clip".into(),
            name: "Test".into(),
            kind: Kind::Sound,
            gain: 0.5,
            duration: None,
            monitor: Some(monitor),
            send: Some(send),
        };
        let settings = Settings {
            master: 0.5,
            send_volume: 0.25,
            ..Settings::default()
        };
        voice.set_levels(&settings, false);
        assert_eq!(voice.monitor.as_ref().unwrap().volume(), 0.25);
        assert_eq!(voice.send.as_ref().unwrap().volume(), 0.125);
        voice.set_levels(&settings, true);
        assert_eq!(voice.monitor.as_ref().unwrap().volume(), 0.0);
        assert_eq!(voice.send.as_ref().unwrap().volume(), 0.125);
    }

    #[test]
    fn unreadable_audio_returns_an_error() {
        let path = std::env::temp_dir().join(format!("mas-{}.m4a", crate::storage::id()));
        std::fs::write(&path, b"not an audio container").unwrap();
        let result = Audio::probe(&path);
        std::fs::remove_file(&path).unwrap();
        assert!(result.is_err());
    }
}
