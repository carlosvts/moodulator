use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, SampleRate};
use std::env;
use std::fmt::Write;
use std::fs::File;
use std::io::ErrorKind::UnexpectedEof;
use std::path::Path;
use symphonia::core::audio::conv::IntoSample;
use symphonia::core::audio::{
    Audio, AudioBuffer, Channels, GenericAudioBuffer, GenericAudioBufferRef, Position,
};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error::{self, IoError};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub struct RawAudio {
    samples: Vec<f32>,
    sample_rate: SampleRate,
    channel_count: usize,
}

impl RawAudio {
    fn new(samples: Vec<f32>, sample_rate: SampleRate, channel_count: usize) -> Self {
        Self {
            samples,
            sample_rate,
            channel_count,
        }
    }
}

fn load_music(path: &str) -> RawAudio {
    let f = File::open(path).expect("[ERR] failed to open file");

    let mss = MediaSourceStream::new(Box::new(f), Default::default());

    let mut hint = Hint::new();

    if let Some(os_ext) = Path::new(path).extension() {
        if let Some(ext) = os_ext.to_str() {
            hint.with_extension(ext);
            println!("{ext}");
        }
    }

    let metadata_opt: MetadataOptions = Default::default();
    let fmt_opt: FormatOptions = Default::default();

    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, fmt_opt, metadata_opt)
        .expect("[ERR] Unsupported format!");

    // track with a known decodable codec
    let track = format
        .default_track(TrackType::Audio)
        .expect("[ERR] no audio track!");
    let decoder_options: AudioDecoderOptions = Default::default();
    let audio_codec_params = track
        .codec_params
        .as_ref()
        .expect("[ERR] codec params are missing")
        .audio()
        .unwrap();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&audio_codec_params, &decoder_options)
        .expect("[ERR] unsupported codec");
    let track_id = track.id;

    let sample_rate = audio_codec_params
        .sample_rate
        .expect("[ERR] unable to get sample rate from audio");
    let channel_count = audio_codec_params
        .channels
        .as_ref()
        .expect("[ERR] unable to get number of channels from audio")
        .count();

    // decoding block
    let mut decoded_packet: Vec<f32> = Vec::new();
    let mut full_audio: Vec<f32> = Vec::new();
    loop {
        // get next packet
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => {
                // end of stream
                break;
            }
            Err(Error::ResetRequired) => {
                unimplemented!();
            }
            Err(Error::IoError(e)) => match e.kind() {
                UnexpectedEof => {
                    eprintln!("[WARN] Unexpected eof while reading packets");
                    break;
                }
                err_kind => {
                    panic!("[ERR] error while reading packet {}", err_kind);
                }
            },
            Err(err) => {
                panic!("[ERR] while reading packets: {}", err);
            }
        };

        // consume any new metadata since the last packet
        while !format.metadata().is_latest() {
            // pop the old metadata head from queue
            format.metadata().pop();
            // consume new metadata
        }

        // if packet is not from our current track
        if packet.track_id != track_id {
            continue;
        }

        // decode the package into samples

        match decoder.decode(&packet) {
            Ok(decoded) => {
                // Consume the decoded audio
                decoded.copy_to_vec_interleaved(&mut decoded_packet);
                full_audio.extend_from_slice(&decoded_packet);
            }
            Err(Error::IoError(_)) => {
                // packed failed for a io error
                continue;
            }
            Err(Error::DecodeError(_)) => {
                // packed failed for decode error
                continue;
            }
            Err(err) => {
                panic!("[ERR] unexpected error while decoding {}", err);
            }
        };
    }
    RawAudio::new(full_audio, sample_rate, channel_count)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).expect("[ERR] no path for music file");
    load_music(path);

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
