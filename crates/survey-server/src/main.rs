use axum::{Router, routing::get};
use std::{
    env, io,
    net::SocketAddr,
    path::{Path, PathBuf},
};
use tower_http::services::ServeDir;

fn app(ui_dir: &Path) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(ui_dir))
}

fn ui_directory() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("SURVEY_UI_DIR") {
        return Ok(PathBuf::from(path));
    }
    // The packaged executable ships alongside its built web assets.
    let executable = env::current_exe()?;
    if let Some(parent) = executable.parent() {
        let bundled = parent.join("web");
        if bundled.join("index.html").is_file() {
            return Ok(bundled);
        }
    }
    // Development: run Cargo from the workspace root after building the UI.
    Ok(PathBuf::from("web/dist"))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address: SocketAddr = env::var("SURVEY_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    let ui_dir = ui_directory()?;
    if !ui_dir.join("index.html").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "UI assets missing in {}; build with scripts/build-app.sh or set SURVEY_UI_DIR",
                ui_dir.display()
            ),
        )
        .into());
    }

    let listener = tokio::net::TcpListener::bind(address).await?;
    eprintln!("Survey listening on http://{}", listener.local_addr()?);
    axum::serve(listener, app(&ui_dir))
        .with_graceful_shutdown(async {
            if let Err(error) = tokio::signal::ctrl_c().await {
                eprintln!("Could not register shutdown signal: {error}");
            }
        })
        .await?;
    Ok(())
}
