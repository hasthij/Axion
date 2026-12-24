//! Dev probe: run the shared login flow and print who we are.
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let cfg = axion_auth::Config::from_env()?;
    let s = axion_discord::login(&cfg, None, |st| println!("{st:?}")).await?;
    println!("AUTHENTICATED as {} (slot {})", s.user.username, s.slot);
    Ok(())
}
