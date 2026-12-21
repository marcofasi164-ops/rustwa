use std::sync::Arc;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use nokhwa::Camera;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
use whatsapp_rust::async_channel::{Receiver, Sender};
use whatsapp_rust::wacore::voip_control::ports::VideoFrame;
use whatsapp_rust::wacore::voip_control::ports::{VideoSink, VideoSource};

pub fn encode_rgb_frame(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return Err("invalid dimensions".to_string());
    }
    if rgb.len() < width * height * 3 {
        return Err("rgb buffer too small".to_string());
    }
    let slice = &rgb[..width * height * 3];
    let rgb_slice = openh264::formats::RgbSliceU8::new(slice, (width, height));
    let yuv = openh264::formats::YUVBuffer::from_rgb8_source(rgb_slice);
    let mut encoder = openh264::encoder::Encoder::new().map_err(|e| e.to_string())?;
    let bitstream = encoder.encode(&yuv).map_err(|e| e.to_string())?;
    let mut nal_bytes = Vec::new();
    for n in 0..bitstream.num_layers() {
        if let Some(layer) = bitstream.layer(n) {
            for i in 0..layer.nal_count() {
                if let Some(nal) = layer.nal_unit(i) {
                    nal_bytes.extend_from_slice(nal);
                }
            }
        }
    }
    if nal_bytes.is_empty() {
        return Err("empty encoded frame".to_string());
    }
    Ok(nal_bytes)
}

pub fn decode_h264_frame(data: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut decoder = openh264::decoder::Decoder::new().ok()?;
    let yuv = decoder.decode(data).ok()??;
    let (w, h) = (yuv.dimensions_uv().0 * 2, yuv.dimensions_uv().1 * 2);
    let mut rgba = vec![0u8; w * h * 4];
    yuv.write_rgba8(&mut rgba);
    Some((w, h, rgba))
}

pub struct CameraVideoSource {
    rx: Receiver<Vec<u8>>,
}

impl VideoSource for CameraVideoSource {
    fn frames(&self) -> Receiver<Vec<u8>> {
        self.rx.clone()
    }
}

pub fn new_camera_source() -> Result<CameraVideoSource, String> {
    let (tx, rx) = whatsapp_rust::async_channel::bounded::<Vec<u8>>(4);
    thread::spawn(move || {
        let mut cam = match Camera::new(
            CameraIndex::Index(0),
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestResolution),
        ) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("camera open failed: {e}");
                return;
            }
        };
        let _ = cam.open_stream();
        loop {
            let frame = match cam.frame() {
                Ok(f) => f,
                Err(_) => {
                    thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
            let img = match frame.decode_image::<RgbFormat>() {
                Ok(i) => i,
                Err(_) => continue,
            };
            let w = img.width() as usize;
            let h = img.height() as usize;
            let raw = img.into_raw();
            let w = w & !1;
            let h = h & !1;
            if w == 0 || h == 0 {
                continue;
            }
            let need = w * h * 3;
            if raw.len() < need {
                continue;
            }
            let slice = &raw[..need];
            if let Ok(nal_bytes) = encode_rgb_frame(slice, w, h) {
                let _ = tx.try_send(nal_bytes);
            }
            thread::sleep(Duration::from_millis(66));
        }
    });
    Ok(CameraVideoSource { rx })
}

pub type RgbaFrameHandle = std::sync::Arc<std::sync::Mutex<Option<(usize, usize, Vec<u8>)>>>;

pub struct RemoteVideoSink {
    tx: Sender<VideoFrame>,
    pub latest: RgbaFrameHandle,
}

impl VideoSink for RemoteVideoSink {
    fn playout(&self) -> Sender<VideoFrame> {
        self.tx.clone()
    }
}

pub fn new_remote_sink() -> RemoteVideoSink {
    let (tx, rx) = whatsapp_rust::async_channel::bounded::<VideoFrame>(4);
    let latest = Arc::new(Mutex::new(None));
    let latest2 = latest.clone();
    thread::spawn(move || {
        while let Ok(frame) = rx.recv_blocking() {
            if let Some((w, h, rgba)) = decode_h264_frame(&frame.data) {
                *latest2.lock().unwrap() = Some((w, h, rgba));
            }
        }
    });
    RemoteVideoSink { tx, latest }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        let w = 64usize;
        let h = 64usize;
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                rgb[i] = (x * 4) as u8;
                rgb[i + 1] = (y * 4) as u8;
                rgb[i + 2] = 128;
            }
        }
        let encoded = encode_rgb_frame(&rgb, w, h).expect("encode should succeed");
        assert!(!encoded.is_empty());
        let (dw, dh, rgba) = decode_h264_frame(&encoded).expect("decode should succeed");
        assert_eq!(dw, w);
        assert_eq!(dh, h);
        assert_eq!(rgba.len(), w * h * 4);
    }

    #[test]
    fn encode_rejects_bad_dimensions() {
        let rgb = vec![0u8; 16];
        assert!(encode_rgb_frame(&rgb, 2, 2).is_err());
        assert!(encode_rgb_frame(&rgb, 0, 4).is_err());
    }
}
