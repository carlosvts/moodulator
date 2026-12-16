// src/error.rs
//! Erros devolvidos pela lib (D-18). Valores de controle fora da faixa NÃO são
//! erros: são limitados e avisados no terminal.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum MoodError {
    /// Arquivo não existe ou não pôde ser aberto.
    FileNotFound(String),
    /// Formato ou codec não suportado.
    UnsupportedFormat(String),
    /// O arquivo não tem faixa de áudio.
    NoAudioTrack,
    /// Falha ao decodificar o áudio.
    Decode(String),
    /// Nenhum dispositivo de saída de áudio.
    NoOutputDevice,
    /// O dispositivo não aceita o sample rate / canais do arquivo.
    UnsupportedDeviceConfig,
    /// Falha ao criar ou iniciar o stream de áudio.
    Stream(String),
    /// `set_bpm` sem BPM original: não informado nas `PlayerOptions` e não
    /// detectado com confiança na abertura (012).
    BpmUnknown,
    /// Opção inválida em `PlayerOptions`.
    InvalidOption(String),
}

impl fmt::Display for MoodError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoodError::FileNotFound(p) => write!(f, "could not open file: {p}"),
            MoodError::UnsupportedFormat(m) => write!(f, "unsupported format: {m}"),
            MoodError::NoAudioTrack => write!(f, "file has no audio track"),
            MoodError::Decode(m) => write!(f, "decode error: {m}"),
            MoodError::NoOutputDevice => write!(f, "no audio output device available"),
            MoodError::UnsupportedDeviceConfig => {
                write!(
                    f,
                    "output device does not support the file's sample rate/channels"
                )
            }
            MoodError::Stream(m) => write!(f, "audio stream error: {m}"),
            MoodError::BpmUnknown => {
                write!(
                    f,
                    "original BPM unknown (not given and not detected with confidence): pass `bpm` in PlayerOptions to use set_bpm"
                )
            }
            MoodError::InvalidOption(m) => write!(f, "invalid option: {m}"),
        }
    }
}

impl std::error::Error for MoodError {}
