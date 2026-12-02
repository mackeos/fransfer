use std::path::PathBuf;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let mut data_dir = fransfer_core::paths::default_data_dir();
    let mut start_all = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                data_dir = PathBuf::from(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("--data-dir requires a path"))?,
                );
            }
            "--all" => start_all = true,
            "-h" | "--help" => {
                println!("fransfer-server — headless Fransfer file servers");
                println!();
                println!("Usage: fransfer-server [options]");
                println!();
                println!("Options:");
                println!("  --data-dir <PATH>  configuration directory (default: OS data dir)");
                println!(
                    "  --all              start every configured server, not only auto-start ones"
                );
                println!("  -h, --help         show this help");
                return Ok(());
            }
            other => {
                eprintln!("unknown option: {other}");
                std::process::exit(2);
            }
        }
    }

    fransfer_core::headless::run(data_dir, start_all).await
}
