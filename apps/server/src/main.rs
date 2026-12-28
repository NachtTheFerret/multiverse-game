//! Runs the live world and serves the players. For now it only imports content.

use std::path::Path;
use std::process::ExitCode;

use thiserror::Error;

const USAGE: &str = "usage: server import <folder>";

/// Why the command failed.
#[derive(Debug, Error)]
enum ServerError {
    #[error("set DATABASE_URL to the address of the database, or run through `just`")]
    NoDatabase,
    #[error(transparent)]
    Content(#[from] content::ContentError),
    #[error(transparent)]
    Store(#[from] store::StoreError),
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["import", folder] => import(Path::new(folder)).await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn database_url() -> Result<String, ServerError> {
    std::env::var("DATABASE_URL").map_err(|_| ServerError::NoDatabase)
}

async fn import(folder: &Path) -> Result<String, ServerError> {
    let file = content::read_folder(folder)?;
    let pool = store::open(&database_url()?).await?;
    let added = store::import(&pool, &file).await?;
    Ok(format!(
        "imported: {} new profiles, {} other new rows",
        added.profiles, added.others
    ))
}
