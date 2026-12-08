use crate::storage::DeviceChoice;
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Arc,
    },
};

#[derive(Clone, Copy)]
pub enum Direction {
    Input,
    Output,
}

impl Direction {
    fn default_device(self, host: &cpal::Host) -> Option<Device> {
        match self {
            Self::Input => host.default_input_device(),
            Self::Output => host.default_output_device(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
        }
    }

    fn enumerate(self, host: &cpal::Host) -> Result<Vec<(DeviceChoice, Device)>, String> {
        let devices = match self {
            Self::Input => host.input_devices(),
            Self::Output => host.output_devices(),
        }
        .map_err(|error| format!("Could not list {} devices: {error}", self.name()))?;
        let mut counts = HashMap::new();
        Ok(devices
            .filter_map(|device| {
                let name = device.name().ok()?;
                let ordinal = counts.entry(name.clone()).or_insert(0);
                let choice = DeviceChoice {
                    name,
                    ordinal: *ordinal,
                };
                *ordinal += 1;
                Some((choice, device))
            })
            .collect())
    }

    pub fn resolve(self, selection: Option<&DeviceChoice>) -> Result<Device, String> {
        let host = cpal::default_host();
        match selection {
            Some(choice) => self
                .enumerate(&host)?
                .into_iter()
                .find_map(|(id, device)| (id == *choice).then_some(device))
                .ok_or_else(|| {
                    format!(
                        "{} is unavailable. Reconnect it or choose another {} device.",
                        choice.label(),
                        self.name()
                    )
                }),
            None => self
                .default_device(&host)
                .ok_or_else(|| format!("No system default {} device is available.", self.name())),
        }
    }
}

#[derive(Clone)]
pub struct DeviceList {
    pub default_name: Option<String>,
    pub choices: Result<Vec<DeviceChoice>, String>,
}

impl DeviceList {
    pub fn scan(direction: Direction) -> Self {
        let host = cpal::default_host();
        Self {
            default_name: direction
                .default_device(&host)
                .and_then(|device| device.name().ok()),
            choices: direction
                .enumerate(&host)
                .map(|devices| devices.into_iter().map(|(choice, _)| choice).collect()),
        }
    }

    pub fn default_label(&self) -> String {
        match &self.default_name {
            Some(name) => format!("System default ({name})"),
            None => "System default (unavailable)".into(),
        }
    }

    pub fn label(&self, choice: Option<&DeviceChoice>) -> String {
        match choice {
            None => self.default_label(),
            Some(choice)
                if self
                    .choices
                    .as_ref()
                    .is_ok_and(|list| !list.contains(choice)) =>
            {
                format!("{} (unavailable)", choice.label())
            }
            Some(choice) => choice.label(),
        }
    }
}

pub fn same_cable(input: &str, output: &str) -> bool {
    let input = input.to_ascii_lowercase();
    let output = output.to_ascii_lowercase();
    input == output || input.replace(" output ", " input ") == output
}

pub fn is_vb_cable_input(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("cable input (vb-audio virtual cable")
        || name.starts_with("cable in 16ch (vb-audio virtual cable")
}

pub fn is_vb_cable_output(name: &str) -> bool {
    name.to_ascii_lowercase()
        .starts_with("cable output (vb-audio virtual cable")
}

#[cfg(windows)]
pub fn vb_cable_available() -> bool {
    DeviceList::scan(Direction::Output)
        .choices
        .is_ok_and(|list| list.iter().any(|device| is_vb_cable_input(&device.name)))
        && DeviceList::scan(Direction::Input)
            .choices
            .is_ok_and(|list| list.iter().any(|device| is_vb_cable_output(&device.name)))
}

enum Capture {
    Meter(Arc<AtomicU32>),
    Relay(rtrb::Producer<f32>),
}

struct InputConfig {
    device: Device,
    format: SampleFormat,
    config: StreamConfig,
}

impl InputConfig {
    fn new(device: Device) -> Result<Self, String> {
        let supported = device
            .default_input_config()
            .map_err(|error| format!("Could not read the input format: {error}"))?;
        Ok(Self {
            device,
            format: supported.sample_format(),
            config: supported.config(),
        })
    }

    fn open(&self, capture: Capture, interrupted: Arc<AtomicBool>) -> Result<Stream, String> {
        let build = match self.format {
            SampleFormat::I8 => input_stream::<i8>,
            SampleFormat::I16 => input_stream::<i16>,
            SampleFormat::I32 => input_stream::<i32>,
            SampleFormat::I64 => input_stream::<i64>,
            SampleFormat::U8 => input_stream::<u8>,
            SampleFormat::U16 => input_stream::<u16>,
            SampleFormat::U32 => input_stream::<u32>,
            SampleFormat::U64 => input_stream::<u64>,
            SampleFormat::F32 => input_stream::<f32>,
            SampleFormat::F64 => input_stream::<f64>,
            format => return Err(format!("Unsupported input format: {format}")),
        };
        let stream = build(&self.device, &self.config, capture, interrupted)
            .map_err(|error| format!("Could not open the microphone: {error}"))?;
        stream
            .play()
            .map_err(|error| format!("Could not start the microphone: {error}"))?;
        Ok(stream)
    }
}

pub struct InputMeter {
    _stream: Stream,
    peak: Arc<AtomicU32>,
    interrupted: Arc<AtomicBool>,
}

impl InputMeter {
    pub fn start(selection: Option<&DeviceChoice>) -> Result<Self, String> {
        let input = InputConfig::new(Direction::Input.resolve(selection)?)?;
        let peak = Arc::new(AtomicU32::new(0));
        let interrupted = Arc::new(AtomicBool::new(false));
        let stream = input.open(Capture::Meter(Arc::clone(&peak)), Arc::clone(&interrupted))?;
        Ok(Self {
            _stream: stream,
            peak,
            interrupted,
        })
    }

    pub fn interrupted(&self) -> bool {
        self.interrupted.load(Relaxed)
    }

    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Relaxed))
    }
}

pub struct MicInput {
    _stream: Stream,
    interrupted: Arc<AtomicBool>,
}

impl MicInput {
    pub fn start(device: Device) -> Result<(Self, MicSource), String> {
        let input = InputConfig::new(device)?;
        let rate = input.config.sample_rate.0;
        // Hold at most 60 ms of voice. An output that falls behind cannot accumulate audio.
        let (producer, consumer) = rtrb::RingBuffer::new(((rate * 60) / 1000).max(1) as usize);
        let interrupted = Arc::new(AtomicBool::new(false));
        let stream = input.open(Capture::Relay(producer), Arc::clone(&interrupted))?;
        Ok((
            Self {
                _stream: stream,
                interrupted,
            },
            MicSource { consumer, rate },
        ))
    }

    pub fn interrupted(&self) -> bool {
        self.interrupted.load(Relaxed)
    }
}

pub struct MicSource {
    consumer: rtrb::Consumer<f32>,
    rate: u32,
}

impl Iterator for MicSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        Some(self.consumer.pop().unwrap_or(0.0))
    }
}

impl rodio::Source for MicSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

fn input_stream<T>(
    device: &Device,
    config: &StreamConfig,
    mut capture: Capture,
    interrupted: Arc<AtomicBool>,
) -> Result<Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    device.build_input_stream(
        config,
        move |samples: &[T], _| match &mut capture {
            Capture::Meter(meter) => {
                let peak = samples
                    .iter()
                    .copied()
                    .map(|sample| sample.to_sample::<f32>().abs())
                    .fold(0.0_f32, f32::max)
                    .min(1.0);
                meter.fetch_max(peak.to_bits(), Relaxed);
            }
            Capture::Relay(buffer) => {
                for frame in samples.chunks_exact(channels) {
                    let mono = frame
                        .iter()
                        .copied()
                        .map(|sample| sample.to_sample::<f32>())
                        .sum::<f32>()
                        / channels as f32;
                    if buffer.push(mono.clamp(-1.0, 1.0)).is_err() {
                        break;
                    }
                }
            }
        },
        move |_| interrupted.store(true, Relaxed),
        None,
    )
}
