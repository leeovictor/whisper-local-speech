//! Captura de áudio via cpal (WASAPI no Windows).
//!
//! Produz samples 16 kHz mono f32 prontos para o whisper.cpp. Se o dispositivo
//! default não suportar 16k/mono nativo, captura no config default e resampleia
//! com `rubato` (FftFixedIn), fazendo downmix de canais adicionais por média.
//!
//! Módulo reutilizado pelas próximas USs (hotkey/injeção só orquestram isto).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, SampleRate, StreamConfig};
use rubato::{FftFixedIn, Resampler};
use thiserror::Error;

/// Sample rate alvo exigido pelo whisper.cpp (16 kHz).
pub const TARGET_SAMPLE_RATE: u32 = 16_000;
/// Canais alvo (mono).
pub const TARGET_CHANNELS: u16 = 1;

/// Áudio capturado normalizado para 16 kHz mono f32.
#[derive(Debug, Clone)]
pub struct CapturedAudio {
    /// Samples intercalados (mono, então 1 valor por frame). Prontos para `WhisperState::full`.
    pub samples: Vec<f32>,
    /// Sempre `16_000`.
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
}

/// Grava `duration` segundos do dispositivo de entrada default e retorna
/// samples 16 kHz mono f32. Bloqueia a thread chamadora (mantém o
/// `cpal::Stream` vivo no mesmo thread — compatível com WASAPI).
pub fn record_for(duration: Duration) -> Result<CapturedAudio, AudioError> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or(AudioError::NoInputDevice)?;

    // Buffer compartilhado com o callback (samples raw no formato do device).
    let raw_samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    // Sinalização de erro de stream (ex.: device desconectado mid-record).
    let stream_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    // Procura config suportada em 16k/mono/f32 nativo.
    let native_target = device
        .supported_input_configs()
        .map_err(|e| AudioError::UnsupportedConfig(e.to_string()))?
        .find(|c| {
            c.channels() == TARGET_CHANNELS
                && c.min_sample_rate().0 <= TARGET_SAMPLE_RATE
                && c.max_sample_rate().0 >= TARGET_SAMPLE_RATE
                && c.sample_format() == SampleFormat::F32
        });

    if let Some(cfg_range) = native_target {
        // ===== Caminho nativo 16k mono f32 (sem resample) =====
        let config = StreamConfig {
            channels: TARGET_CHANNELS,
            sample_rate: SampleRate(TARGET_SAMPLE_RATE),
            buffer_size: BufferSize::Default,
        };
        let _ = cfg_range; // faixa válida; usamos config fixo
        let samples_cb = Arc::clone(&raw_samples);
        let err_cb = Arc::clone(&stream_err);
        let stream = device
            .build_input_stream(
                config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    let mut buf = samples_cb.lock().expect("buffer mutex envenenado");
                    buf.extend_from_slice(data);
                },
                move |err| {
                    let mut e = err_cb.lock().expect("err mutex envenenado");
                    *e = Some(err.to_string());
                },
                None,
            )
            .map_err(|e| AudioError::Stream(e.to_string()))?;
        stream
            .play()
            .map_err(|e| AudioError::Stream(e.to_string()))?;
        std::thread::sleep(duration);
        drop(stream);

        check_err(&stream_err)?;
        let samples = raw_samples.lock().expect("buffer mutex envenenado").clone();
        Ok(CapturedAudio {
            samples,
            sample_rate: TARGET_SAMPLE_RATE,
        })
    } else {
        // ===== Caminho com resample (device não suporta 16k/mono nativo) =====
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
        let src_rate = config.sample_rate.0;
        let src_channels = config.channels;

        let samples_cb = Arc::clone(&raw_samples);
        let err_cb = Arc::clone(&stream_err);
        let ch = src_channels;
        let stream = device
            .build_input_stream(
                config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    // Downmix para mono por média. Para ch==1 é só copiar.
                    let mono: Vec<f32> = if ch == 1 {
                        data.to_vec()
                    } else {
                        data.chunks_exact(ch as usize)
                            .map(|frame| frame.iter().sum::<f32>() / ch as f32)
                            .collect()
                    };
                    let mut buf = samples_cb.lock().expect("buffer mutex envenenado");
                    buf.extend(mono);
                },
                move |err| {
                    let mut e = err_cb.lock().expect("err mutex envenenado");
                    *e = Some(err.to_string());
                },
                None,
            )
            .map_err(|e| AudioError::Stream(e.to_string()))?;
        stream
            .play()
            .map_err(|e| AudioError::Stream(e.to_string()))?;
        std::thread::sleep(duration);
        drop(stream);

        check_err(&stream_err)?;
        let raw = raw_samples.lock().expect("buffer mutex envenenado").clone();
        let samples = resample_to_16k_mono(&raw, src_rate)?;
        Ok(CapturedAudio {
            samples,
            sample_rate: TARGET_SAMPLE_RATE,
        })
    }
}

fn check_err(stream_err: &Arc<Mutex<Option<String>>>) -> Result<(), AudioError> {
    if let Some(msg) = stream_err.lock().expect("err mutex envenenado").take() {
        return Err(AudioError::Stream(msg));
    }
    Ok(())
}

/// Resampleia `samples` (mono) de `src_rate` para 16 kHz via `rubato::FftFixedIn`.
/// Processa em chunks do tamanho configurado e drena o restante com
/// `process_partial` para não perder samples do final.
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

    // Chunk size em frames de entrada. 1024 é punho razoável entre latência e
    // overhead de FFT. `sub_chunks=1` para processamento direto.
    let chunk_size = 1024usize;
    let mut resampler = FftFixedIn::<f64>::new(
        src_rate as usize,
        TARGET_SAMPLE_RATE as usize,
        chunk_size,
        1,
        TARGET_CHANNELS as usize,
    )
    .map_err(|e| AudioError::Resample(e.to_string()))?;

    // rubato trabalha com f64 por.channel. Como já estamos em mono, só 1 channel.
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
    // Drena o restante (menos de um chunk) com process_partial.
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
    // Drena frames retidos no delay line do resampler (sem input novo).
    loop {
        let remaining = resampler.output_frames_next();
        if remaining == 0 {
            break;
        }
        let waves_out = resampler
            .process_partial(None::<&[Vec<f64>]>, None)
            .map_err(|e| AudioError::Resample(format!("dreno final: {e}")))?;
        if waves_out.is_empty() || waves_out[0].is_empty() {
            break;
        }
        for ch_out in waves_out {
            out.extend(ch_out);
        }
    }

    Ok(out.iter().map(|&s| s as f32).collect())
}
