// `#[macro_use]` deixa warn!/error! visíveis nos módulos declarados depois deste.
#[macro_use]
mod log;

pub mod error;
pub mod player;

mod compressor;
mod decoder;
mod engine;
mod filter;
mod limiter;
mod resample;
mod reverb;
mod stretch;
mod tempo;
