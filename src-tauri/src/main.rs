fn main() {
    if std::env::args().any(|arg| arg == "--headless") {
        let mut data_dir = fransfer_core::paths::default_data_dir();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--data-dir" {
                if let Some(path) = args.next() {
                    data_dir = std::path::PathBuf::from(path);
                }
            }
        }
        if let Err(error) = fransfer_core::headless::run_blocking(data_dir, false) {
            eprintln!("fransfer headless: {error}");
            std::process::exit(1);
        }
        return;
    }

    fransfer_lib::run()
}
