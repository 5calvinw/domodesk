mod api;
mod db;
mod google;
mod mcp;

use std::{env, path::PathBuf, time::Duration};

#[tokio::main]
async fn main() {
    let token = env::var("DOMODESK_TOKEN").unwrap_or_default();
    if token.len() < 32 {
        eprintln!("DOMODESK_TOKEN must be at least 32 characters (try: openssl rand -hex 24)");
        std::process::exit(1);
    }
    // Loopback unless told otherwise, so running it bare never exposes it.
    let addr = env::var("DOMODESK_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let data = PathBuf::from(env::var("DOMODESK_DATA").unwrap_or_else(|_| "data".into()));

    std::fs::create_dir_all(data.join("backups")).expect("cannot create the data directory");
    let db = db::Db::open(&data.join("domodesk.db")).expect("cannot open the database");

    let setting = |name| env::var(name).ok().filter(|v| !v.is_empty());
    let credentials = setting("GOOGLE_CLIENT_ID")
        .zip(setting("GOOGLE_CLIENT_SECRET"))
        .map(|(id, secret)| google::Credentials { id, secret });
    let google = google::Google::new(credentials, data.join("google-token"))
        .expect("cannot read the Google sign-in");

    let backup_db = db.clone();
    tokio::spawn(async move {
        let mut hourly = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            hourly.tick().await;
            if let Err(e) = backup_db.backup_daily(&data.join("backups")) {
                eprintln!("backup failed: {e}");
            }
        }
    });

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("cannot listen on {addr}: {e}"));
    println!("listening on {addr}");
    axum::serve(listener, api::router(db, google, token))
        .with_graceful_shutdown(shutdown())
        .await
        .expect("server error");
}

async fn shutdown() {
    use tokio::signal::unix::{signal, SignalKind};
    let mut term = signal(SignalKind::terminate()).expect("cannot listen for SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}
