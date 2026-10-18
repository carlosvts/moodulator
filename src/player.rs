// src/player.rs
use crate::decoder::{load_music, RawAudio};
use cpal::{SampleFormat::F32, traits::{DeviceTrait, HostTrait, StreamTrait}};
use std::thread;
use std::sync::mpsc::channel;

pub fn play_file(path: &str) {
    let audio = load_music(path);
    play(audio);
}

/// Toca áudio já decodificado.
pub fn play(audio: RawAudio) {
    // B2: dispositivo + config que casam com audio (sample rate e canais)
    let host = cpal::default_host();
    let device = host.default_output_device().expect("[ERR] no output device available");
    let mut supported_configs_range = device.supported_output_configs()
        .expect("[ERR] error while querying configs");
    let supported_config = supported_configs_range
        .find(|cfg| cfg.channels() == audio.channel_count as u16 && cfg.contains_rate(audio.sample_rate) && cfg.sample_format() == F32)
        .expect("[ERR] no supported config?!")
        .with_sample_rate(audio.sample_rate);
    
    // B4: build_output_stream, callback consumindo os samples
    let config = supported_config.into();
    let mut pos: usize = 0;
    let samples = audio.samples;

    let (sender, receiver) = channel();
    let mut notified = false;
    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _:  &cpal::OutputCallbackInfo| {
            for out in data.iter_mut()
            {
                match samples.get(pos) {
                    Some(&s) => {
                        *out = s;
                        pos += 1;
                    }
                    None => {
                        *out = 0.0;
                        if !notified { sender.send(()).unwrap(); notified = true; }
                    }
                }
            }
        }, 
        |err| eprintln!("[ERR] error while streaming: {err}"),
        None,
    ).expect("[ERR] failed to build stream object");
    stream.play().expect("[ERR] unable to play stream");
    receiver.recv().expect("[ERR] audio thread closed unexpectedly");
}
