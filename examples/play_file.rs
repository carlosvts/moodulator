use moodulator::player::play_file;
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).expect("[ERR] no path for music file");
    play_file(path);
}

