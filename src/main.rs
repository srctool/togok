fn main() {
    std::process::exit(togok::terminal::utama(std::env::args().skip(1).collect()));
}
