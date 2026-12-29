use std::time::Duration;

use clap::Parser;

#[derive(Parser)]
#[command(name = "raop_discover_spike")]
struct Cli {
    #[arg(long, default_value_t = 15)]
    timeout_secs: u64,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let list = win2ap_core::discovery::discover(Duration::from_secs(cli.timeout_secs)).await?;
  if list.is_empty() {
        println!("No _raop._tcp receivers after {}s.", cli.timeout_secs);
        return Ok(());
    }
    println!("Found {} receiver(s) (_raop._tcp, {}s):", list.len(), cli.timeout_secs);
    for r in list {
        println!("  [{}:{}] {}", r.host, r.port, r.name);
        for line in &r.txt {
            println!("    {line}");
        }
    }
    Ok(())
}