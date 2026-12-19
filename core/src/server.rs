//! Serveur HTTP : interface, API de configuration, et un WebSocket qui transporte
//! toutes les images et tous les événements (une seule connexion : les navigateurs en
//! limitent le nombre par hôte, ce qui bloquerait au-delà de 6 flux).
//!
//! Deux écoutes distinctes :
//! - 127.0.0.1 : le poste principal, qui a tous les droits ;
//! - 0.0.0.0 (seulement si le partage est activé) : les autres postes du réseau local,
//!   en lecture seule, et uniquement avec le code d'accès.

use crate::config::Config;
use crate::engine::{Engine, Event, Frame};
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, watch};

const INDEX: &str = include_str!("../ui/index.html");
const COOKIE: &str = "mv";
/// Cadence maximale des aperçus : poste principal / spectateurs du réseau (débit divisé par deux).
const TICK_LOCAL: Duration = Duration::from_millis(20);
const TICK_VIEWER: Duration = Duration::from_millis(80);

#[derive(Serialize, Deserialize, Clone, Default)]
struct ShareSettings {
    enabled: bool,
    token: String,
}

struct Share {
    settings: Mutex<ShareSettings>,
    /// `true` tant que l'écoute réseau doit vivre ; repasse à `false` pour couper les spectateurs.
    on: watch::Sender<bool>,
    port: Mutex<Option<u16>>,
    preferred_port: u16,
}

impl Share {
    fn path() -> std::path::PathBuf {
        Config::path().with_file_name("share.json")
    }
    fn load(preferred_port: u16) -> Self {
        let mut settings: ShareSettings = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if settings.token.len() < 16 {
            settings.token = new_token();
        }
        Self {
            settings: Mutex::new(settings),
            on: watch::channel(false).0,
            port: Mutex::new(None),
            preferred_port,
        }
    }
    fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(data) = serde_json::to_vec_pretty(&*self.settings.lock().unwrap()) {
            let _ = std::fs::write(path, data);
        }
    }
    fn describe(&self) -> serde_json::Value {
        let settings = self.settings.lock().unwrap();
        let port = *self.port.lock().unwrap();
        let url = match (settings.enabled, port) {
            (true, Some(port)) => Some(format!("http://{}:{port}/?k={}", lan_ip(), settings.token)),
            _ => None,
        };
        json!({ "enabled": settings.enabled, "url": url })
    }
}

/// Code d'accès aléatoire (graine fournie par le système à chaque `RandomState`).
fn new_token() -> String {
    let word = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", word(), word())
}

/// Adresse de cette machine sur le réseau local (aucun paquet n'est envoyé).
fn lan_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.0.2.1:9")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "ADRESSE-DE-CE-POSTE".into())
}

#[derive(Clone)]
struct App {
    engine: Engine,
    config: Arc<Mutex<Config>>,
    rev: Arc<AtomicU64>,
    share: Arc<Share>,
    /// Requête venue du réseau : lecture seule.
    viewer: bool,
}

pub async fn serve(listener: std::net::TcpListener, engine: Engine, config: Config) -> anyhow::Result<()> {
    let port = listener.local_addr()?.port();
    let app = App {
        engine,
        config: Arc::new(Mutex::new(config)),
        rev: Arc::new(AtomicU64::new(1)),
        share: Arc::new(Share::load(port.wrapping_add(1))),
        viewer: false,
    };
    if app.share.settings.lock().unwrap().enabled {
        if let Err(e) = start_sharing(&app).await {
            eprintln!("partage réseau indisponible : {e}");
        }
    }
    let router = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/state", get(state))
        .route("/api/config", put(set_config))
        .route("/api/audio", post(set_audio))
        .route("/api/restart/{id}", post(restart))
        .route("/api/ndi", get(ndi))
        .route("/api/share", get(get_share).post(set_share))
        .route("/ws", get(ws))
        .layer(middleware::from_fn(local_only))
        .with_state(app);
    let listener = tokio::net::TcpListener::from_std(listener)?;
    axum::serve(listener, router).await?;
    Ok(())
}

/* ---------- poste principal ---------- */

/// N'accepte que les requêtes issues de l'interface elle-même : ni page web tierce
/// (en-tête Origin), ni nom de domaine pointant sur 127.0.0.1 (en-tête Host).
async fn local_only(req: Request, next: Next) -> Response {
    if !is_local(req.headers()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}

fn is_local(headers: &HeaderMap) -> bool {
    let loopback = |host: &str| {
        let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
        host == "127.0.0.1" || host == "localhost"
    };
    let value = |name| headers.get(name).and_then(|v| v.to_str().ok());
    value(header::HOST).is_some_and(loopback) && value(header::ORIGIN).is_none_or(|o| o.strip_prefix("http://").is_some_and(loopback))
}

async fn state(State(app): State<App>) -> impl IntoResponse {
    let config = app.config.lock().unwrap().clone();
    let status: serde_json::Map<String, serde_json::Value> = app
        .engine
        .statuses()
        .into_iter()
        .map(|(id, (state, message))| (id, json!({ "state": state, "message": message })))
        .collect();
    Json(json!({
        "config": config,
        "rev": app.rev.load(Ordering::Relaxed),
        "status": status,
        "viewer": app.viewer,
        "ndi": app.engine.ndi_available(),
    }))
}

async fn set_config(State(app): State<App>, Json(cfg): Json<Config>) -> impl IntoResponse {
    let cfg = cfg.sanitize();
    app.engine.apply(&cfg);
    let saved = cfg.save();
    *app.config.lock().unwrap() = cfg.clone();
    let rev = app.rev.fetch_add(1, Ordering::Relaxed) + 1;
    app.engine.notify(Event::Config { rev });
    match saved {
        Ok(()) => Json(json!({ "config": cfg, "rev": rev })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("sauvegarde impossible : {e:#}")).into_response(),
    }
}

#[derive(Deserialize)]
struct Audio {
    id: Option<String>,
}

async fn set_audio(State(app): State<App>, Json(audio): Json<Audio>) -> StatusCode {
    app.engine.set_solo(audio.id);
    StatusCode::NO_CONTENT
}

async fn restart(State(app): State<App>, Path(id): Path<String>) -> StatusCode {
    app.engine.restart(&id);
    StatusCode::NO_CONTENT
}

async fn ndi(State(app): State<App>) -> impl IntoResponse {
    Json(json!({
        "available": app.engine.ndi_available(),
        "error": app.engine.ndi_error(),
        "sources": app.engine.ndi_sources(),
    }))
}

async fn get_share(State(app): State<App>) -> impl IntoResponse {
    Json(app.share.describe())
}

#[derive(Deserialize)]
struct ShareRequest {
    enabled: bool,
}

async fn set_share(State(app): State<App>, Json(req): Json<ShareRequest>) -> Response {
    let was = std::mem::replace(&mut app.share.settings.lock().unwrap().enabled, req.enabled);
    app.share.save();
    if req.enabled && !was {
        if let Err(e) = start_sharing(&app).await {
            app.share.settings.lock().unwrap().enabled = false;
            app.share.save();
            return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
        }
    } else if !req.enabled && was {
        app.share.on.send_replace(false);
        *app.share.port.lock().unwrap() = None;
    }
    Json(app.share.describe()).into_response()
}

/* ---------- partage sur le réseau local (lecture seule) ---------- */

async fn start_sharing(app: &App) -> Result<(), String> {
    let preferred = app.share.preferred_port;
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", preferred)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind(("0.0.0.0", 0))
            .await
            .map_err(|e| format!("ouverture du port réseau impossible : {e}"))?,
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    *app.share.port.lock().unwrap() = Some(port);
    app.share.on.send_replace(true);

    let viewer = App {
        viewer: true,
        ..app.clone()
    };
    let router = Router::new()
        .route("/", get(viewer_index))
        .route("/api/state", get(state))
        .route("/ws", get(ws))
        .layer(middleware::from_fn_with_state(viewer.clone(), token_required))
        .with_state(viewer);
    let mut on = app.share.on.subscribe();
    tokio::spawn(async move {
        let stop = async move {
            while *on.borrow_and_update() {
                if on.changed().await.is_err() {
                    break;
                }
            }
        };
        let _ = axum::serve(listener, router).with_graceful_shutdown(stop).await;
    });
    Ok(())
}

fn query_token(req: &Request) -> Option<&str> {
    req.uri().query()?.split('&').find_map(|p| p.strip_prefix("k="))
}

fn cookie_token(headers: &HeaderMap) -> Option<&str> {
    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    cookies.split(';').find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

async fn token_required(State(app): State<App>, req: Request, next: Next) -> Response {
    let token = app.share.settings.lock().unwrap().token.clone();
    let given = query_token(&req).or_else(|| cookie_token(req.headers()));
    if given != Some(token.as_str()) {
        let message = "Accès refusé : ouvre le lien complet affiché sur le poste principal (menu > Partager).";
        return (StatusCode::FORBIDDEN, message).into_response();
    }
    next.run(req).await
}

/// Premier accès avec `?k=code` : le code passe dans un cookie et disparaît de l'adresse.
async fn viewer_index(req: Request) -> Response {
    match query_token(&req) {
        Some(token) => {
            let cookie = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000");
            ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response()
        }
        None => Html(INDEX).into_response(),
    }
}

/* ---------- WebSocket : images + événements ---------- */

async fn ws(State(app): State<App>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| client(socket, app))
}

/// Message binaire : [longueur de l'id sur 1 octet][id][image JPEG].
fn pack(id: &str, jpeg: &[u8]) -> Bytes {
    let mut buf = Vec::with_capacity(1 + id.len() + jpeg.len());
    buf.push(id.len() as u8);
    buf.extend_from_slice(id.as_bytes());
    buf.extend_from_slice(jpeg);
    buf.into()
}

async fn client(mut socket: WebSocket, app: App) {
    let engine = &app.engine;
    let mut events = engine.subscribe();
    let mut shared = app.share.on.subscribe();
    let mut tick = tokio::time::interval(if app.viewer { TICK_VIEWER } else { TICK_LOCAL });
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut generation = u64::MAX;
    let mut frames: Vec<(String, watch::Receiver<Frame>)> = vec![];

    loop {
        tokio::select! {
            _ = tick.tick() => {
                if generation != engine.generation() {
                    generation = engine.generation();
                    frames = engine.frames();
                    // Renvoie la dernière image connue de chaque flux au nouveau venu.
                    frames.iter_mut().for_each(|(_, rx)| rx.mark_changed());
                }
                for (id, rx) in frames.iter_mut() {
                    if !rx.has_changed().unwrap_or(false) {
                        continue;
                    }
                    let Some(jpeg) = rx.borrow_and_update().clone() else { continue };
                    if socket.send(Message::Binary(pack(id, &jpeg))).await.is_err() {
                        return;
                    }
                }
            }
            event = events.recv() => match event {
                Ok(event) => {
                    let text = serde_json::to_string(&event).unwrap_or_default();
                    if socket.send(Message::Text(text.into())).await.is_err() {
                        return;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return,
            },
            // Partage désactivé : les spectateurs sont déconnectés.
            changed = shared.changed() => {
                if app.viewer && (changed.is_err() || !*shared.borrow()) {
                    return;
                }
            }
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(header::HeaderName, &str)]) -> HeaderMap {
        pairs.iter().map(|(k, v)| (k.clone(), v.parse().unwrap())).collect()
    }

    #[test]
    fn only_the_local_interface_is_accepted() {
        assert!(is_local(&headers(&[(header::HOST, "127.0.0.1:47821")])));
        assert!(is_local(&headers(&[
            (header::HOST, "localhost:47821"),
            (header::ORIGIN, "http://127.0.0.1:47821")
        ])));
        assert!(!is_local(&headers(&[(header::HOST, "evil.example:47821")])));
        assert!(!is_local(&headers(&[
            (header::HOST, "127.0.0.1:47821"),
            (header::ORIGIN, "https://evil.example")
        ])));
        assert!(!is_local(&headers(&[])));
    }

    #[test]
    fn access_code_is_read_from_the_cookie() {
        assert_eq!(cookie_token(&headers(&[(header::COOKIE, "a=1; mv=secret; b=2")])), Some("secret"));
        assert_eq!(cookie_token(&headers(&[(header::COOKIE, "mvx=secret")])), None);
        assert_eq!(cookie_token(&headers(&[])), None);
    }

    #[test]
    fn tokens_are_long_and_distinct() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn frames_are_prefixed_with_their_stream_id() {
        assert_eq!(&pack("ab", &[9, 8])[..], &[2, b'a', b'b', 9, 8]);
    }
}
