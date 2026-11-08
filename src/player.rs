// src/player.rs
use crate::decoder::{RawAudio, load_music};
use crate::stretch::{Speed, Wsola};
use cpal::{
    SampleFormat::F32,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::mpsc::channel;

pub fn play_file(path: &str) {
    play_file_with_speed(path, Speed::new(1.0));
}

/// Toca áudio já decodificado, na velocidade original.
pub fn play(audio: RawAudio) {
    play_with_speed(audio, Speed::new(1.0));
}

/// Decodifica e toca um arquivo; `speed` pode ser alterado de outra thread durante a reprodução.
pub fn play_file_with_speed(path: &str, speed: Speed) {
    let audio = load_music(path);
    play_with_speed(audio, speed);
}

/// Toca áudio já decodificado com time-stretch. Bloqueia até o fim.
pub fn play_with_speed(audio: RawAudio, speed: Speed) {
    // B2: dispositivo + config que casam com audio (sample rate e canais)
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .expect("[ERR] no output device available");
    let mut supported_configs_range = device
        .supported_output_configs()
        .expect("[ERR] error while querying configs");
    let supported_config = supported_configs_range
        .find(|cfg| {
            cfg.channels() == audio.channel_count as u16
                && cfg.contains_rate(audio.sample_rate)
                && cfg.sample_format() == F32
        })
        .expect("[ERR] no supported config?!")
        .with_sample_rate(audio.sample_rate);

    // B4: build_output_stream, callback consumindo os samples
    let config = supported_config.into();
    // Wsola aloca tudo aqui, fora do callback (D-14).
    let mut wsola = Wsola::new(audio, speed);

    let (sender, receiver) = channel();
    let mut notified = false;
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                for out in data.iter_mut() {
                    *out = wsola.next_sample();
                }
                if wsola.is_finished() && !notified {
                    sender.send(()).unwrap();
                    notified = true;
                }
            },
            |err| eprintln!("[ERR] error while streaming: {err}"),
            None,
        )
        .expect("[ERR] failed to build stream object");
    stream.play().expect("[ERR] unable to play stream");
    receiver
        .recv()
        .expect("[ERR] audio thread closed unexpectedly");
}
