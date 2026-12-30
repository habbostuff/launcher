#[cfg(not(target_family = "wasm"))]
#[path = "native.rs"]
mod host;
#[cfg(target_family = "wasm")]
#[path = "web.rs"]
mod host;

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};

pub(crate) use self::host::{Device, allowed, start};
use crate::output::Mixer;

fn name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|description| description.name().to_string())
}

pub fn names() -> Vec<String> {
    let devices = cpal::default_host().output_devices().map_err(|e| log::warn!("audio devices: {e}"));
    let mut found: Vec<String> = devices.into_iter().flatten().filter_map(|device| name(&device)).collect();
    found.dedup();
    found
}

fn build(mixer: Arc<Mutex<Mixer>>, wanted: Option<&str>, lost: impl Fn() + Send + 'static) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let chosen = wanted.and_then(|wanted| host.output_devices().ok()?.find(|device| name(device).as_deref() == Some(wanted)));
    let device = chosen.or_else(|| host.default_output_device()).ok_or("no default output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let config = supported.config();
    let rate = config.sample_rate;
    mixer.lock().unwrap_or_else(|e| e.into_inner()).set_rate(rate);
    let stream = match supported.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, config, mixer, lost),
        SampleFormat::I16 => stream::<i16>(&device, config, mixer, lost),
        SampleFormat::U16 => stream::<u16>(&device, config, mixer, lost),
        SampleFormat::I32 => stream::<i32>(&device, config, mixer, lost),
        other => Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    log::info!("audio output at {rate} Hz");
    Ok(stream)
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    lost: impl Fn() + Send + 'static,
) -> Result<cpal::Stream, String> {
    let channels = config.channels as usize;
    let mut scratch: Vec<f32> = Vec::new();
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], _| {
                scratch.resize(out.len(), 0.0);
                match mixer.lock() {
                    Ok(mut m) => m.render(&mut scratch, channels),
                    Err(_) => scratch.fill(0.0),
                }
                for (o, s) in out.iter_mut().zip(&scratch) {
                    *o = T::from_sample(*s);
                }
            },
            move |e| {
                log::warn!("audio stream: {e}");
                if matches!(e.kind(), ErrorKind::StreamInvalidated | ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable) {
                    lost();
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}
