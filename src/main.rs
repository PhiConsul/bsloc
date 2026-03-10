fn main() {
    if let Err(err) = bsloc::run() {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}
