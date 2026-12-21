use std::sync::Arc;
use std::sync::Mutex;

use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use whatsapp_rust::async_channel::{Receiver, Sender};
use whatsapp_rust::wacore::voip_control::ports::{AudioSink, AudioSource};

const TARGET_RATE: u32 = 16000;
const FRAME_SAMPLES: usize = 960;

pub struct CallAudio {
    mic_rx: Receiver<Vec<i16>>,
    mic_tx: Sender<Vec<i16>>,
    spk_tx: Sender<Vec<i16>>,
    spk_rx: Receiver<Vec<i16>>,
    _streams: Mutex<Option<(cpal::Stream, cpal::Stream)>>,
}

impl AudioSource for CallAudio {
    fn frames(&self) -> Receiver<Vec<i16>> {
        self.mic_rx.clone()
    }
}

impl AudioSink for CallAudio {
    fn playout(&self) -> Sender<Vec<i16>> {
        self.spk_tx.clone()
    }
}
pub struct CallAudioSource(pub Arc<CallAudio>);
pub struct CallAudioSink(pub Arc<CallAudio>);

impl AudioSource for CallAudioSource {
    fn frames(&self) -> Receiver<Vec<i16>> {
        self.0.frames()
    }
}

impl AudioSink for CallAudioSink {
    fn playout(&self) -> Sender<Vec<i16>> {
        self.0.playout()
    }
}

impl CallAudio {
    pub fn new() -> Result<Arc<Self>, String> {
        let (mic_tx, mic_rx) = whatsapp_rust::async_channel::bounded::<Vec<i16>>(32);
        let (spk_tx, spk_rx) = whatsapp_rust::async_channel::bounded::<Vec<i16>>(32);

        let audio = Arc::new(Self {
            mic_rx,
            mic_tx: mic_tx.clone(),
            spk_tx: spk_tx.clone(),
            spk_rx: spk_rx.clone(),
            _streams: Mutex::new(None),
        });

        let host = cpal::default_host();
        let in_dev = host.default_input_device().ok_or("No input audio device")?;
        let out_dev = host
            .default_output_device()
            .ok_or("No output audio device")?;

        let in_cfg = in_dev.default_input_config().map_err(|e| e.to_string())?;
        let out_cfg = out_dev.default_output_config().map_err(|e| e.to_string())?;

        let in_sr = in_cfg.sample_rate();
        let in_ch = in_cfg.channels() as usize;
        let in_format = in_cfg.sample_format();

        let out_sr = out_cfg.sample_rate();
        let out_ch = out_cfg.channels() as usize;

        let mic_tx_cb = mic_tx.clone();
        let mut in_buf: Vec<f32> = Vec::new();
        let input_stream = match in_format {
            SampleFormat::F32 => in_dev.build_input_stream(
                in_cfg.config(),
                move |data: &[f32], _| {
                    for chunk in data.chunks(in_ch.max(1)) {
                        let mut sum = 0.0f32;
                        for &s in chunk {
                            sum += s;
                        }
                        in_buf.push(sum / chunk.len().max(1) as f32);
                    }
                    let needed =
                        ((960.0f64) * (in_sr as f64) / (TARGET_RATE as f64)).ceil() as usize;
                    let needed = needed.max(1);
                    while in_buf.len() >= needed {
                        let chunk: Vec<f32> = in_buf.drain(..needed).collect();
                        let mut frame = vec![0i16; FRAME_SAMPLES];
                        for i in 0..FRAME_SAMPLES {
                            let src_idx =
                                (i as f64 * (chunk.len() as f64) / (FRAME_SAMPLES as f64)) as usize;
                            let src_idx = src_idx.min(chunk.len().saturating_sub(1));
                            let v = chunk[src_idx].clamp(-1.0, 1.0);
                            frame[i] = (v * i16::MAX as f32) as i16;
                        }
                        let _ = mic_tx_cb.try_send(frame);
                    }
                },
                |e| eprintln!("input stream error: {e}"),
                None,
            ),
            _ => {
                return Err("Unsupported input sample format".to_string());
            }
        }
        .map_err(|e| e.to_string())?;

        let spk_rx_cb = spk_rx.clone();
        let mut out_buf: Vec<i16> = Vec::new();
        let output_stream = out_dev
            .build_output_stream(
                out_cfg.config(),
                move |data: &mut [f32], _| {
                    while out_buf.len() < (data.len() / out_ch.max(1)) + FRAME_SAMPLES {
                        match spk_rx_cb.try_recv() {
                            Ok(f) => {
                                let needed_out =
                                    ((f.len() as f64) * (out_sr as f64) / (TARGET_RATE as f64))
                                        .ceil() as usize;
                                let needed_out = needed_out.max(1);
                                let mut resampled = vec![0i16; needed_out];
                                for i in 0..resampled.len() {
                                    let src_idx = (i as f64 * (f.len() as f64)
                                        / (resampled.len() as f64))
                                        as usize;
                                    let src_idx = src_idx.min(f.len().saturating_sub(1));
                                    resampled[i] = f[src_idx];
                                }
                                out_buf.extend_from_slice(&resampled);
                            }
                            Err(_) => break,
                        }
                    }
                    let mut idx = 0usize;
                    for frame in data.chunks_mut(out_ch.max(1)) {
                        let sample = if idx < out_buf.len() {
                            let v = out_buf[idx];
                            idx += 1;
                            v
                        } else {
                            0
                        };
                        let f = sample as f32 / i16::MAX as f32;
                        for s in frame.iter_mut() {
                            *s = f;
                        }
                    }
                    if idx > 0 && idx <= out_buf.len() {
                        out_buf.drain(..idx);
                    }
                },
                |e| eprintln!("output stream error: {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;

        input_stream.play().map_err(|e| e.to_string())?;
        output_stream.play().map_err(|e| e.to_string())?;

        *audio._streams.lock().unwrap() = Some((input_stream, output_stream));

        Ok(audio)
    }
}
