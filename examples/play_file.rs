use moodulator::decoder::{RawAudio, load_music};
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).expect("[ERR] no path for music file");
    let music: RawAudio  = load_music(path); 
    
    println!("Samplerate: {} \n Channels {} \n Sample lenght {}", music.sample_rate, music.channel_count, music.samples.len());

    // provide access to available audio devices
    let host = cpal::default_host();
    // audio device
    let device = host
        .default_output_device()
        .expect("[ERR] no output device available!");

    let mut supported_configs_range = device
        .supported_output_configs()
        .expect("[ERR] error while querying configs");

    let supported_config = supported_configs_range
        .next()
        .expect("[ERR] no supported configs!")
        .with_max_sample_rate();

    // println!("{:?}", supported_config);
    // let stream = device.build_output_stream(
}
