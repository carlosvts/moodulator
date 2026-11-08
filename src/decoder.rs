use crate::error::MoodError;
use cpal::SampleRate;
use std::fs::File;
use std::io::ErrorKind::UnexpectedEof;
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error::{self};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub(crate) struct RawAudio {
    pub samples: Vec<f32>,
    pub sample_rate: SampleRate,
    pub channel_count: usize,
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

pub(crate) fn load_music(path: &str) -> Result<RawAudio, MoodError> {
    let f = File::open(path).map_err(|e| MoodError::FileNotFound(format!("{path}: {e}")))?;

    let mss = MediaSourceStream::new(Box::new(f), Default::default());

    let mut hint = Hint::new();

    if let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let metadata_opt: MetadataOptions = Default::default();
    let fmt_opt: FormatOptions = Default::default();

    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, fmt_opt, metadata_opt)
        .map_err(|e| MoodError::UnsupportedFormat(e.to_string()))?;

    // track with a known decodable codec
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(MoodError::NoAudioTrack)?;
    let decoder_options: AudioDecoderOptions = Default::default();
    let audio_codec_params = track
        .codec_params
        .as_ref()
        .ok_or_else(|| MoodError::UnsupportedFormat("codec params are missing".into()))?
        .audio()
        .ok_or(MoodError::NoAudioTrack)?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_codec_params, &decoder_options)
        .map_err(|e| MoodError::UnsupportedFormat(e.to_string()))?;
    let track_id = track.id;

    let sample_rate = audio_codec_params
        .sample_rate
        .ok_or_else(|| MoodError::Decode("unable to get sample rate".into()))?;
    let channel_count = audio_codec_params
        .channels
        .as_ref()
        .ok_or_else(|| MoodError::Decode("unable to get number of channels".into()))?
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
                return Err(MoodError::Decode(
                    "stream reset required (unsupported)".into(),
                ));
            }
            Err(Error::IoError(e)) => match e.kind() {
                UnexpectedEof => {
                    eprintln!("[WARN] Unexpected eof while reading packets");
                    break;
                }
                err_kind => {
                    return Err(MoodError::Decode(format!("reading packet: {err_kind}")));
                }
            },
            Err(err) => {
                return Err(MoodError::Decode(format!("reading packets: {err}")));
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
                return Err(MoodError::Decode(format!("decoding: {err}")));
            }
        };
    }
    Ok(RawAudio::new(full_audio, sample_rate, channel_count))
}
