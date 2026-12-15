use moodulator::player::{PlaybackState, Player, PlayerOptions};
use std::env;
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

// Uso: cargo run --release --example dynamics_sweep <arquivo>
//
// Ouve o limitador e a compressão (spec 009) sem câmera:
// 1. volume 1 e depois volume 2: o limitador segura os picos sem chiado de corte;
// 2. varre a compressão 0 → 1 → 0 a 30 Hz (como a demo);
// 3. compressão 1: pausa de 2 s e retomada; seek;
// 4. pedidos fora da faixa: um aviso só.
// Imprime o status 2x/s (com as reduções) e o pior tempo de chamada (SC-007: ≤ 1 ms).
fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args().nth(1).ok_or("usage: dynamics_sweep <file>")?;
    println!("ATENÇÃO: este exemplo toca com volume 2 (o limitador segura no máximo digital).");
    println!("Baixe o volume do sistema antes. Começa em 3 s...");
    sleep(Duration::from_secs(3));

    let player = Player::open_with(
        &path,
        PlayerOptions {
            max_volume: 2.0,
            ..Default::default()
        },
    )?;
    let mut worst = Duration::ZERO;

    player.play();
    println!("== volume 1, sem compressão");
    watch(&player, 4.0);

    println!("== volume 2: limitador agindo (limiter > 0 dB nos trechos altos)");
    timed(&mut worst, || player.set_volume(2.0));
    watch(&player, 6.0);
    timed(&mut worst, || player.set_volume(1.0));
    watch(&player, 1.0);

    println!("== compressão 0 → 1 (partes baixas e altas se aproximam)");
    sweep(&player, &mut worst, 6.0, |x| x, |p, v| p.set_compression(v));
    println!("== compressão 1 por 4 s");
    watch(&player, 4.0);
    println!("== compressão 1 → 0 (volta ao original)");
    sweep(
        &player,
        &mut worst,
        4.0,
        |x| 1.0 - x,
        |p, v| p.set_compression(v),
    );

    println!("== compressão 1, pausa de 2 s e retomada");
    timed(&mut worst, || player.set_compression(1.0));
    watch(&player, 3.0);
    player.pause();
    watch(&player, 2.0);
    player.play();
    watch(&player, 2.0);

    println!("== seek para 30 s com compressão 1");
    timed(&mut worst, || player.seek(30.0));
    watch(&player, 3.0);

    println!("== 100x set_compression(5.0) e set_compression(NaN): um aviso só");
    for _ in 0..100 {
        timed(&mut worst, || player.set_compression(5.0));
        timed(&mut worst, || player.set_compression(f32::NAN));
    }
    watch(&player, 1.0);

    if player.status().state != PlaybackState::Finished {
        player.stop();
    }
    println!(
        "pior chamada: {:.3} ms (SC-007: ≤ 1 ms)",
        worst.as_secs_f64() * 1e3
    );
    Ok(())
}

/// Manda `value(x)` (x de 0 a 1) a 30 Hz por `seconds`, imprimindo o status a cada 0,5 s.
fn sweep(
    player: &Player,
    worst: &mut Duration,
    seconds: f32,
    value: impl Fn(f32) -> f32,
    send: impl Fn(&Player, f32),
) {
    let start = Instant::now();
    let mut next_print = 0.0;
    loop {
        let t = start.elapsed().as_secs_f32();
        if t >= seconds {
            break;
        }
        timed(worst, || send(player, value(t / seconds)));
        if t >= next_print {
            print_status(player);
            next_print += 0.5;
        }
        sleep(Duration::from_millis(33));
    }
}

fn watch(player: &Player, seconds: f32) {
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < seconds {
        print_status(player);
        sleep(Duration::from_millis(500));
    }
}

fn timed(worst: &mut Duration, f: impl FnOnce()) {
    let t = Instant::now();
    f();
    *worst = (*worst).max(t.elapsed());
}

fn print_status(player: &Player) {
    let s = player.status();
    println!(
        "  {:?} pos {:6.2}s  vol {:.2}  compressão {:.2} (alvo {:.2}, GR {:4.1} dB)  limiter {:4.1} dB  clamps {}",
        s.state,
        s.position,
        s.volume,
        s.compression,
        s.compression_target,
        s.compression_reduction_db,
        s.limiter_reduction_db,
        s.compression_clamps
    );
}
