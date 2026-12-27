use std::{env, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub database_path: PathBuf,
    pub static_dir: PathBuf,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_owned());
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8000".to_owned())
            .parse::<u16>()?;

        let database_path = env::var_os("SAJA_DB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("../saja-perfumes/saja.db"));

        let static_dir = env::var_os("SAJA_STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("../saja-perfumes"));

        anyhow::ensure!(!host.trim().is_empty(), "HOST must not be empty");
        anyhow::ensure!(port != 0, "PORT must be between 1 and 65535");

        Ok(Self {
            host,
            port,
            database_path,
            static_dir,
        })
    }
}
