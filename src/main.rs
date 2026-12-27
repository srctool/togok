fn main() {
    std::process::exit(togok::terminal::main(std::env::args().skip(1).collect()));
}
