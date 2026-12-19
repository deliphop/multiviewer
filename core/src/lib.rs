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
    locate_ndi_runtime();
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

/// Le plugin NDI de GStreamer cherche la bibliothèque NDI dans le dossier indiqué par
/// `NDI_RUNTIME_DIR_V6` (ou `_V5`), sinon dans les emplacements standard du système. Sur macOS,
/// le NDI SDK l'installe ailleurs, et une application lancée depuis le Finder ne reçoit pas les
/// variables du terminal : on renseigne donc la variable quand la bibliothèque est trouvée à un
/// emplacement connu.
fn locate_ndi_runtime() {
    if ["NDI_RUNTIME_DIR_V6", "NDI_RUNTIME_DIR_V5"]
        .iter()
        .any(|v| std::env::var_os(v).is_some())
    {
        return;
    }
    if let Some(dir) = ndi_candidates()
        .into_iter()
        .find(|(dir, file)| dir.join(file).is_file())
        .map(|(dir, _)| dir)
    {
        // Appelé au démarrage, avant tout autre thread de l'application.
        std::env::set_var("NDI_RUNTIME_DIR_V6", dir);
    }
}

/// Dossiers où la bibliothèque NDI est installée par les outils officiels, avec son nom de fichier.
fn ndi_candidates() -> Vec<(std::path::PathBuf, &'static str)> {
    use std::path::PathBuf;
    let mut dirs: Vec<(PathBuf, &'static str)> = vec![];
    // Bibliothèque intégrée à l'application par l'installeur.
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        // Windows : à côté de l'exécutable ; macOS : Multiview.app/Contents/Resources ;
        // Linux (.deb, AppImage) : /usr/lib/Multiview.
        for sub in ["ndi", "../Resources/ndi", "../lib/Multiview/ndi"] {
            dirs.push((exe_dir.join(sub), NDI_LIBRARY));
        }
    }
    if cfg!(target_os = "macos") {
        dirs.push(("/Library/NDI SDK for Apple/lib/macOS".into(), NDI_LIBRARY));
        dirs.push(("/usr/local/lib".into(), NDI_LIBRARY));
    } else if cfg!(windows) {
        for base in [
            "C:\\Program Files\\NDI\\NDI 6 Runtime\\v6",
            "C:\\Program Files\\NDI\\NDI 6 SDK\\Bin\\x64",
        ] {
            dirs.push((base.into(), NDI_LIBRARY));
        }
    }
    dirs
}

#[cfg(target_os = "macos")]
const NDI_LIBRARY: &str = "libndi.dylib";
#[cfg(windows)]
const NDI_LIBRARY: &str = "Processing.NDI.Lib.x64.dll";
#[cfg(not(any(target_os = "macos", windows)))]
const NDI_LIBRARY: &str = "libndi.so.6";
