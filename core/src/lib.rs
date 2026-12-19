//! Moteur multiview : décode les flux « natifs » (RTSP, RTMP, SRT, HLS, UDP, NDI…)
//! avec GStreamer et sert l'interface + les aperçus sur 127.0.0.1.
pub mod config;
pub mod engine;
pub mod server;

use anyhow::Context;

pub const DEFAULT_PORT: u16 = 47821;

pub struct Running {
    pub url: String,
    pub port: u16,
}

/// Démarre GStreamer et le serveur local dans un thread dédié.
pub fn start() -> anyhow::Result<Running> {
    gstreamer::init().context("GStreamer introuvable ou inutilisable")?;

    let listener = std::net::TcpListener::bind(("127.0.0.1", DEFAULT_PORT))
        .or_else(|_| std::net::TcpListener::bind(("127.0.0.1", 0)))
        .context("impossible d'ouvrir un port local")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();

    let cfg = config::Config::load();
    let engine = engine::Engine::new();
    engine.apply(&cfg);

    std::thread::Builder::new().name("multiview-http".into()).spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime tokio");
        rt.block_on(async move {
            if let Err(e) = server::serve(listener, engine, cfg).await {
                eprintln!("serveur arrêté : {e:#}");
            }
        });
    })?;

    Ok(Running {
        url: format!("http://127.0.0.1:{port}/"),
        port,
    })
}
