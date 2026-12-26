//! SnapStation binary entry point: wires configuration, database, the camera
//! actor and the web server into a single process.

use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,snap_web=debug,snap_camera=debug".into()),
        )
        .init();

    let config = snap_core::Config::from_env();
    config.ensure_dirs()?;

    let bind = config.bind;
    // A 0.0.0.0/:: bind is reachable on the LAN, but for the local browser we
    // open the loopback address. "localhost" instead of "127.0.0.1": Safari's
    // HTTPS-Only mode blocks plain-HTTP loopback URLs (WebKitErrorDomain:305,
    // WebKit bug 284559); the name form is what WebKit's exemption targets.
    let host = if bind.ip().is_unspecified() || bind.ip().is_loopback() {
        "localhost".to_string()
    } else {
        bind.ip().to_string()
    };
    let url = format!("http://{host}:{}", bind.port());

    let db = snap_core::db::connect(&config.db_path).await?;
    let camera = snap_camera::spawn_auto(
        snap_web::camera_preference(&db).await,
        snap_web::camera_light(&db).await,
        &config.data_dir,
    );
    let printer = Arc::new(snap_print::PrintService::detect());

    println!("\n  ▶ SnapStation läuft:  {url}\n    (im Browser öffnen · Strg+C zum Beenden)\n");

    // Open the default browser for easy desktop use, unless disabled (e.g. the
    // systemd service sets SNAP_NO_OPEN=1 on a headless station).
    if std::env::var_os("SNAP_NO_OPEN").is_none() {
        let u = url.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let _ = open::that(u);
        });
    }

    // Say goodbye to the camera: cut off in the middle of the live view (every
    // update restarts the service) a DSLR may not answer again until it is
    // switched off and on.
    tokio::select! {
        done = snap_web::serve(db, camera.clone(), printer, Arc::new(config)) => done?,
        () = told_to_stop() => {
            let _ = tokio::time::timeout(Duration::from_secs(8), camera.shutdown()).await;
        }
    }
    Ok(())
}

/// Resolves on `systemctl stop` and Ctrl+C.
async fn told_to_stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
