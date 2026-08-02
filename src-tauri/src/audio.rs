use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, StreamConfig};
use rubato::{FftFixedIn, Resampler};
use thiserror::Error;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
pub const TARGET_CHANNELS: u16 = 1;

#[derive(Debug, Clone)]
pub struct CapturedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

#[derive(Error, Debug)]
pub enum AudioError {
    #[error("nenhum dispositivo de entrada encontrado")]
    NoInputDevice,
    #[error("erro de stream de áudio: {0}")]
    Stream(String),
    #[error("configuração de stream não suportada: {0}")]
    UnsupportedConfig(String),
    #[error("falha no resample: {0}")]
    Resample(String),
    #[error("worker thread panicked")]
    WorkerPanic,
}

pub struct RecordingSession {
    samples: Arc<Mutex<Vec<f32>>>,
    stop_flag: Arc<AtomicBool>,
    stream_err: Arc<Mutex<Option<String>>>,
    worker: Option<JoinHandle<Result<u32, AudioError>>>,
}

impl RecordingSession {
    pub fn start() -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or(AudioError::NoInputDevice)?;

        let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stream_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        let native_target = device
            .supported_input_configs()
            .map_err(|e| AudioError::UnsupportedConfig(e.to_string()))?
            .find(|c| {
                c.channels() == TARGET_CHANNELS
                    && c.min_sample_rate() <= TARGET_SAMPLE_RATE
                    && c.max_sample_rate() >= TARGET_SAMPLE_RATE
                    && c.sample_format() == SampleFormat::F32
            });

        if let Some(_cfg_range) = native_target {
            let config = StreamConfig {
                channels: TARGET_CHANNELS,
                sample_rate: TARGET_SAMPLE_RATE,
                buffer_size: BufferSize::Default,
            };
            let s = Arc::clone(&samples);
            let e = Arc::clone(&stream_err);
            let stream = device
                .build_input_stream(
                    config,
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        let mut buf = s.lock().expect("samples mutex envenenado");
                        buf.extend_from_slice(data);
                    },
                    move |err| {
                        *e.lock().expect("err mutex envenenado") = Some(err.to_string());
                    },
                    None,
                )
                .map_err(|e| AudioError::Stream(e.to_string()))?;
            stream
                .play()
                .map_err(|e| AudioError::Stream(e.to_string()))?;

            let stop = Arc::clone(&stop_flag);
            let worker = thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    thread::sleep(Duration::from_millis(100));
                }
                drop(stream);
                Ok(TARGET_SAMPLE_RATE)
            });

            Ok(Self {
                samples,
                stop_flag,
                stream_err,
                worker: Some(worker),
            })
        } else {
            let default_config = device
                .default_input_config()
                .map_err(|e| AudioError::UnsupportedConfig(e.to_string()))?;
            if default_config.sample_format() != SampleFormat::F32 {
                return Err(AudioError::UnsupportedConfig(format!(
                    "apenas f32 suportado neste PoC, device reportou {:?}",
                    default_config.sample_format()
                )));
            }
            let config: StreamConfig = default_config.into();
            let src_rate = config.sample_rate;
            let src_channels = config.channels;
            let s = Arc::clone(&samples);
            let e = Arc::clone(&stream_err);
            let ch = src_channels;
            let stream = device
                .build_input_stream(
                    config,
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        let mono: Vec<f32> = if ch == 1 {
                            data.to_vec()
                        } else {
                            data.chunks_exact(ch as usize)
                                .map(|frame| frame.iter().sum::<f32>() / ch as f32)
                                .collect()
                        };
                        s.lock()
                            .expect("samples mutex envenenado")
                            .extend(mono);
                    },
                    move |err| {
                        *e.lock().expect("err mutex envenenado") = Some(err.to_string());
                    },
                    None,
                )
                .map_err(|e| AudioError::Stream(e.to_string()))?;
            stream
                .play()
                .map_err(|e| AudioError::Stream(e.to_string()))?;

            let stop = Arc::clone(&stop_flag);
            let worker = thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    thread::sleep(Duration::from_millis(100));
                }
                drop(stream);
                Ok(src_rate)
            });

            Ok(Self {
                samples,
                stop_flag,
                stream_err,
                worker: Some(worker),
            })
        }
    }

    pub fn cancel(mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }

    pub fn stop(mut self) -> Result<CapturedAudio, AudioError> {
        self.stop_flag.store(true, Ordering::Release);
        let handle = self.worker.take().unwrap();
        let src_rate = handle
            .join()
            .map_err(|_| AudioError::WorkerPanic)??;
        check_err(&self.stream_err)?;
        let raw = self
            .samples
            .lock()
            .expect("samples mutex envenenado")
            .clone();
        let samples = if src_rate != TARGET_SAMPLE_RATE {
            resample_to_16k_mono(&raw, src_rate)?
        } else {
            raw
        };
        Ok(CapturedAudio {
            samples,
            sample_rate: TARGET_SAMPLE_RATE,
        })
    }
}

impl Drop for RecordingSession {
    fn drop(&mut self) {
        if let Some(handle) = self.worker.take() {
            self.stop_flag.store(true, Ordering::Release);
            let _ = handle.join();
        }
    }
}

pub fn record_for(duration: Duration) -> Result<CapturedAudio, AudioError> {
    let session = RecordingSession::start()?;
    std::thread::sleep(duration);
    session.stop()
}

fn check_err(stream_err: &Arc<Mutex<Option<String>>>) -> Result<(), AudioError> {
    if let Some(msg) = stream_err
        .lock()
        .expect("err mutex envenenado")
        .take()
    {
        return Err(AudioError::Stream(msg));
    }
    Ok(())
}

fn resample_to_16k_mono(samples: &[f32], src_rate: u32) -> Result<Vec<f32>, AudioError> {
    if src_rate == TARGET_SAMPLE_RATE {
        return Ok(samples.to_vec());
    }
    if src_rate == 0 {
        return Err(AudioError::Resample("sample rate de origem é zero".into()));
    }
    if samples.is_empty() {
        return Ok(Vec::new());
    }

    let chunk_size = 1024usize;
    let mut resampler = FftFixedIn::<f64>::new(
        src_rate as usize,
        TARGET_SAMPLE_RATE as usize,
        chunk_size,
        1,
        TARGET_CHANNELS as usize,
    )
    .map_err(|e| AudioError::Resample(e.to_string()))?;

    let mut out: Vec<f64> = Vec::new();
    let total = samples.len();
    let mut pos = 0usize;
    while pos + chunk_size <= total {
        let chunk_f64: Vec<f64> = samples[pos..pos + chunk_size]
            .iter()
            .map(|&s| s as f64)
            .collect();
        let waves_in: Vec<Vec<f64>> = vec![chunk_f64];
        let waves_out = resampler
            .process(&waves_in, None)
            .map_err(|e| AudioError::Resample(e.to_string()))?;
        for ch_out in waves_out {
            out.extend(ch_out);
        }
        pos += chunk_size;
    }
    if pos < total {
        let rest: Vec<f64> = samples[pos..].iter().map(|&s| s as f64).collect();
        let waves_in: Vec<Vec<f64>> = vec![rest];
        let waves_out = resampler
            .process_partial(Some(&waves_in), None)
            .map_err(|e| AudioError::Resample(e.to_string()))?;
        for ch_out in waves_out {
            out.extend(ch_out);
        }
    }

    Ok(out.iter().map(|&s| s as f32).collect())
}