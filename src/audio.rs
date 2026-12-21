//! In-app voice message and sticker audio playback.
//!
//! WhatsApp audio is Ogg/Opus. `opus-pure` decodes it to PCM samples.
//! On Windows `rodio` plays the samples in the app. On Linux the samples are
//! written to a temporary WAV file and played by an installed system player,
//! so the app has no ALSA build dependency and works on older hardware.

#[cfg(not(target_os = "windows"))]
use std::io::Write;
use std::path::Path;
#[cfg(not(target_os = "windows"))]
use std::path::PathBuf;
use std::time::{Duration, Instant};

use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, Trim};

#[cfg(target_os = "windows")]
use std::num::NonZero;

#[cfg(target_os = "windows")]
use rodio::buffer::SamplesBuffer;
#[cfg(target_os = "windows")]
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};

#[cfg(target_os = "windows")]
pub struct AudioPlayer {
    sink: Option<MixerDeviceSink>,
    player: Option<Player>,
    playing_key: Option<String>,
    ends_at: Option<Instant>,
    started_at: Option<Instant>,
    total: Option<Duration>,
}

#[cfg(not(target_os = "windows"))]
pub struct AudioPlayer {
    child: Option<std::process::Child>,
    temp_file: Option<PathBuf>,
    playing_key: Option<String>,
    ends_at: Option<Instant>,
    started_at: Option<Instant>,
    total: Option<Duration>,
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioPlayer {
    pub fn new() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self {
                sink: None,
                player: None,
                playing_key: None,
                ends_at: None,
                started_at: None,
                total: None,
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self {
                child: None,
                temp_file: None,
                playing_key: None,
                ends_at: None,
                started_at: None,
                total: None,
            }
        }
    }

    pub fn is_playing(&self, key: &str) -> bool {
        self.playing_key.as_deref() == Some(key)
            && self.ends_at.is_some_and(|end| Instant::now() < end)
    }

    pub fn stop(&mut self) {
        #[cfg(target_os = "windows")]
        if let Some(player) = self.player.take() {
            player.stop();
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(mut child) = self.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Some(path) = self.temp_file.take() {
                let _ = std::fs::remove_file(path);
            }
        }
        self.playing_key = None;
        self.ends_at = None;
        self.started_at = None;
        self.total = None;
    }

    /// Current playback position and total duration for a playing key.
    pub fn progress(&self, key: &str) -> Option<(Duration, Duration)> {
        if self.playing_key.as_deref() != Some(key) {
            return None;
        }
        if self.ends_at.is_some_and(|end| Instant::now() >= end) {
            return None;
        }
        let total = self.total?;
        #[cfg(target_os = "windows")]
        let pos = self
            .player
            .as_ref()
            .map(|p| p.get_pos())
            .unwrap_or_default();
        #[cfg(not(target_os = "windows"))]
        let pos = self.started_at.map(|s| s.elapsed()).unwrap_or_default();
        Some((pos.min(total), total))
    }

    /// Decode an Ogg/Opus file and start playing it. Returns the duration.
    pub fn play_file(&mut self, key: &str, path: &Path) -> Result<Duration, String> {
        let bytes =
            std::fs::read(path).map_err(|err| format!("Could not read the audio file: {err}"))?;
        let (channels, samples) = decode_ogg_opus(&bytes)?;
        if samples.is_empty() {
            return Err("The audio file is empty.".to_string());
        }
        let duration =
            Duration::from_secs_f32(samples.len() as f32 / channels.max(1) as f32 / 48_000.0);
        self.stop();

        #[cfg(target_os = "windows")]
        {
            if self.sink.is_none() {
                let sink = DeviceSinkBuilder::open_default_sink()
                    .map_err(|err| format!("Could not open the audio output: {err}"))?;
                self.sink = Some(sink);
            }
            let Some(sink) = &self.sink else {
                return Err("Could not open the audio output.".to_string());
            };
            let player = Player::connect_new(&sink.mixer());
            let source = SamplesBuffer::new(
                NonZero::new(channels.max(1) as u16).unwrap_or(NonZero::new(1).unwrap()),
                NonZero::new(48_000u32).unwrap_or(NonZero::new(48_000).unwrap()),
                samples,
            );
            player.append(source);
            self.player = Some(player);
            self.playing_key = Some(key.to_string());
            self.ends_at = Some(Instant::now() + duration + Duration::from_millis(120));
            self.started_at = Some(Instant::now());
            self.total = Some(duration);
            Ok(duration)
        }

        #[cfg(not(target_os = "windows"))]
        {
            let wav = encode_wav(&samples, channels.max(1) as u16, 48_000);
            let mut hash: u64 = 0xcbf29ce484222325;
            for byte in key.as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
            let file = std::env::temp_dir().join(format!(
                "rustwa-audio-{}-{hash:016x}.wav",
                std::process::id()
            ));
            std::fs::write(&file, &wav)
                .map_err(|err| format!("Could not prepare the audio file: {err}"))?;
            let candidates: [(&str, Vec<&str>); 5] = [
                ("paplay", vec![]),
                ("pw-play", vec![]),
                ("ffplay", vec!["-nodisp", "-autoexit", "-loglevel", "quiet"]),
                ("mpv", vec!["--really-quiet", "--no-video"]),
                ("aplay", vec!["-q"]),
            ];
            let mut last_error = String::new();
            for (program, args) in candidates {
                match std::process::Command::new(program)
                    .args(args)
                    .arg(&file)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    Ok(child) => {
                        self.child = Some(child);
                        self.temp_file = Some(file);
                        self.playing_key = Some(key.to_string());
                        self.ends_at = Some(Instant::now() + duration + Duration::from_millis(350));
                        self.started_at = Some(Instant::now());
                        self.total = Some(duration);
                        return Ok(duration);
                    }
                    Err(err) => last_error = format!("{program}: {err}"),
                }
            }
            let _ = std::fs::remove_file(&file);
            Err(format!(
                "No audio player found on this system ({last_error})."
            ))
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn encode_wav(samples: &[f32], channels: u16, sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
        let _ = out.write_all(&value.to_le_bytes());
    }
    out
}

/// Decode an Ogg/Opus stream to interleaved f32 samples at 48 kHz.
fn decode_ogg_opus(bytes: &[u8]) -> Result<(usize, Vec<f32>), String> {
    let mut reader = OggOpusReader::new(std::io::Cursor::new(bytes))
        .map_err(|err| format!("Could not read the voice message: {err}"))?;
    let head = reader.head().clone();
    let channels = (head.channel_count as usize).max(1);
    let mut decoder = head
        .decoder(48_000)
        .map_err(|err| format!("Could not start the audio decoder: {err}"))?;
    let mut trim = Trim::new(&head, 48_000, channels)
        .map_err(|err| format!("Could not prepare the audio decoder: {err}"))?;
    let mut block = vec![0.0f32; MAX_PACKET_SAMPLES * channels];
    let mut out: Vec<f32> = Vec::new();
    for packet in reader.packets() {
        let packet = packet.map_err(|err| format!("Could not read the voice message: {err}"))?;
        let n = decoder
            .decode(&packet.data, MAX_PACKET_SAMPLES, &mut block)
            .map_err(|err| format!("Could not decode the voice message: {err}"))?;
        out.extend_from_slice(trim.keep(&packet, &block[..n * channels]));
    }
    Ok((channels, out))
}
