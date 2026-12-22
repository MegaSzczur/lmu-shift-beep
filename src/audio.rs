use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GLASS_WAV: &[u8] = include_bytes!("../assets/sounds/shift-studio-glass.wav");
const VELVET_WAV: &[u8] = include_bytes!("../assets/sounds/shift-studio-velvet.wav");
const PULSE_WAV: &[u8] = include_bytes!("../assets/sounds/shift-studio-pulse.wav");
const DEVICE_RETRY_COOLDOWN: Duration = Duration::from_secs(2);

#[derive(Debug, Clone)]
pub struct SoundEntry {
    pub id: String,
    pub display_name: String,
    pub is_built_in: bool,
}

#[derive(Clone)]
struct DecodedSound {
    channels: u16,
    sample_rate: u32,
    samples: Arc<[f32]>,
}

/// `rodio::Source` backed by a shared `Arc<[f32]>` buffer to avoid cloning on playback.
struct SharedSamplesSource {
    channels: u16,
    sample_rate: u32,
    samples: Arc<[f32]>,
    index: usize,
}

impl Iterator for SharedSamplesSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.samples.get(self.index).copied()?;
        self.index += 1;
        Some(sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.samples.len().saturating_sub(self.index);
        (rem, Some(rem))
    }
}

impl Source for SharedSamplesSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        let frames = self.samples.len() as u64 / u64::from(self.channels.max(1));
        Some(Duration::from_nanos(
            frames.saturating_mul(1_000_000_000) / u64::from(self.sample_rate.max(1)),
        ))
    }
}

pub struct AudioEngine {
    custom_dir: PathBuf,
    init_device: bool,
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    last_device_retry: Option<Instant>,
    buffers: HashMap<String, DecodedSound>,
}

impl AudioEngine {
    pub fn new(custom_dir: PathBuf, init_device: bool) -> Self {
        let _ = fs::create_dir_all(&custom_dir);

        let (stream, handle) = if init_device {
            open_default_device()
        } else {
            (None, None)
        };

        let mut engine = Self {
            custom_dir,
            init_device,
            _stream: stream,
            handle,
            last_device_retry: if init_device {
                Some(Instant::now())
            } else {
                None
            },
            buffers: HashMap::new(),
        };

        engine.load_built_in("glass", GLASS_WAV);
        engine.load_built_in("velvet", VELVET_WAV);
        engine.load_built_in("pulse", PULSE_WAV);
        engine.load_custom_from_disk();
        engine
    }

    pub fn has_device(&self) -> bool {
        self.handle.is_some()
    }

    fn try_reconnect_device(&mut self, force: bool) -> bool {
        if !self.init_device {
            return false;
        }
        if !force {
            if let Some(last) = self.last_device_retry {
                if last.elapsed() < DEVICE_RETRY_COOLDOWN {
                    return false;
                }
            }
        }
        self.last_device_retry = Some(Instant::now());
        let (stream, handle) = open_default_device();
        let ok = handle.is_some();
        self._stream = stream;
        self.handle = handle;
        ok
    }

    pub fn list_sounds(&self) -> Vec<SoundEntry> {
        let mut items = vec![
            SoundEntry {
                id: "glass".into(),
                display_name: "Studio Glass".into(),
                is_built_in: true,
            },
            SoundEntry {
                id: "velvet".into(),
                display_name: "Studio Velvet".into(),
                is_built_in: true,
            },
            SoundEntry {
                id: "pulse".into(),
                display_name: "Studio Pulse".into(),
                is_built_in: true,
            },
        ];

        if let Ok(entries) = fs::read_dir(&self.custom_dir) {
            let mut custom: Vec<SoundEntry> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| is_supported_audio(p))
                .filter_map(|p| {
                    let file_name = p.file_name()?.to_string_lossy().to_string();
                    let display = p.file_stem()?.to_string_lossy().to_string();
                    Some(SoundEntry {
                        id: format!("custom:{file_name}"),
                        display_name: display,
                        is_built_in: false,
                    })
                })
                .collect();
            custom.sort_by_key(|a| a.display_name.to_lowercase());
            items.extend(custom);
        }

        items
    }

    pub fn import_custom_sound(&mut self, source: &Path) -> Result<SoundEntry, String> {
        if !source.exists() {
            return Err("File not found".into());
        }
        if !is_supported_audio(source) {
            return Err("Only .wav and .mp3 files are supported".into());
        }
        fs::create_dir_all(&self.custom_dir).map_err(|e| e.to_string())?;

        let file_name = source
            .file_name()
            .ok_or_else(|| "Invalid filename".to_string())?
            .to_string_lossy()
            .to_string();
        let dest = self.custom_dir.join(&file_name);

        let same_file = match (fs::canonicalize(source), fs::canonicalize(&dest)) {
            (Ok(a), Ok(b)) => a == b,
            _ => dest == source,
        };
        if !same_file {
            fs::copy(source, &dest).map_err(|e| e.to_string())?;
        }

        let bytes = fs::read(&dest).map_err(|e| e.to_string())?;
        let decoded = decode_reader(Cursor::new(bytes))?;
        let id = format!("custom:{file_name}");
        self.buffers.insert(id.clone(), decoded);

        let display_name = dest
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| file_name.clone());

        Ok(SoundEntry {
            id,
            display_name,
            is_built_in: false,
        })
    }

    pub fn delete_custom_sound(&mut self, sound_id: &str) -> bool {
        let Some(raw_name) = sound_id.strip_prefix("custom:") else {
            return false;
        };
        let Some(file_name) = Path::new(raw_name).file_name() else {
            return false;
        };
        let path = self.custom_dir.join(file_name);
        self.buffers.remove(sound_id);
        fs::remove_file(path).is_ok()
    }

    pub fn play(&mut self, sound_id: &str, volume: f32) -> bool {
        let gain = volume.clamp(0.0, 1.0);
        if gain <= 0.0001 {
            return false;
        }
        let Some(sound) = self
            .buffers
            .get(sound_id)
            .or_else(|| self.buffers.get("glass"))
            .cloned()
        else {
            return false;
        };

        if self.handle.is_none() && !self.try_reconnect_device(false) {
            return false;
        }

        if self.play_on_current_device(&sound, gain) {
            return true;
        }

        // Retry once if the output device changed (e.g. USB headset unplugged).
        if self.try_reconnect_device(true) {
            return self.play_on_current_device(&sound, gain);
        }
        false
    }

    fn play_on_current_device(&self, sound: &DecodedSound, gain: f32) -> bool {
        let Some(handle) = &self.handle else {
            return false;
        };
        let Ok(sink) = Sink::try_new(handle) else {
            return false;
        };
        sink.set_volume(gain);
        let source = SharedSamplesSource {
            channels: sound.channels,
            sample_rate: sound.sample_rate,
            samples: Arc::clone(&sound.samples),
            index: 0,
        };
        sink.append(source);
        sink.detach();
        true
    }

    fn load_built_in(&mut self, id: &str, bytes: &'static [u8]) {
        if let Ok(decoded) = decode_reader(Cursor::new(bytes)) {
            self.buffers.insert(id.to_string(), decoded);
        }
    }

    fn load_custom_from_disk(&mut self) {
        let Ok(entries) = fs::read_dir(&self.custom_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_supported_audio(&path) {
                continue;
            }
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(decoded) = decode_reader(Cursor::new(bytes)) {
                    if let Some(name) = path.file_name() {
                        let id = format!("custom:{}", name.to_string_lossy());
                        self.buffers.insert(id, decoded);
                    }
                }
            }
        }
    }
}

fn open_default_device() -> (Option<OutputStream>, Option<OutputStreamHandle>) {
    match OutputStream::try_default() {
        Ok((s, h)) => (Some(s), Some(h)),
        Err(_) => (None, None),
    }
}

fn decode_reader<R>(reader: R) -> Result<DecodedSound, String>
where
    R: Read + Seek + Send + Sync + 'static,
{
    let decoder = Decoder::new(reader).map_err(|e| format!("Decode error: {e}"))?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let samples: Vec<f32> = decoder.convert_samples::<f32>().collect();
    if samples.is_empty() {
        return Err("Audio file contains no samples".into());
    }
    Ok(DecodedSound {
        channels,
        sample_rate,
        samples: Arc::from(samples),
    })
}

fn is_supported_audio(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("wav") | Some("mp3")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_three_embedded_chimes_headless() {
        let dir = std::env::temp_dir().join(format!("lmu_shift_audio_test_{}", std::process::id()));
        let audio = AudioEngine::new(dir.clone(), false);
        let list = audio.list_sounds();
        assert!(list.iter().any(|s| s.id == "glass" && s.is_built_in));
        assert!(list.iter().any(|s| s.id == "velvet" && s.is_built_in));
        assert!(list.iter().any(|s| s.id == "pulse" && s.is_built_in));
        let glass = audio.buffers.get("glass").unwrap();
        assert_eq!(glass.sample_rate, 48000);
        assert_eq!(audio.buffers.get("velvet").unwrap().channels, 2);

        let src = SharedSamplesSource {
            channels: glass.channels,
            sample_rate: glass.sample_rate,
            samples: Arc::clone(&glass.samples),
            index: 0,
        };
        assert_eq!(src.size_hint().0, glass.samples.len());
        assert!(src.total_duration().unwrap() > Duration::from_millis(50));
        assert_eq!(src.count(), glass.samples.len());

        let _ = fs::remove_dir_all(dir);
    }
}
