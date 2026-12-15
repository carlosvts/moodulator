// src/log.rs
//! Mensagens da lib no stderr, sempre no mesmo formato (D-32):
//! `MOODULATOR[WARN]: ...` e `MOODULATOR[ERR]: ...`, sem emoji.
//!
//! São macros (e não funções) para aceitar formatação igual ao `eprintln!`:
//! `warn!("volume {v} fora da faixa")`. Nunca usar dentro do callback de áudio.

macro_rules! warn {
    ($($arg:tt)*) => {
        eprintln!("MOODULATOR[WARN]: {}", format_args!($($arg)*))
    };
}

macro_rules! error {
    ($($arg:tt)*) => {
        eprintln!("MOODULATOR[ERR]: {}", format_args!($($arg)*))
    };
}
