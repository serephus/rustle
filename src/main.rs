fn main() {
    if let Err(error) = rustle::run() {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}
