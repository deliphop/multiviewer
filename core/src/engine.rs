//! Un pipeline GStreamer par flux natif, dans son propre thread, avec reconnexion automatique.
//!
//! Vidéo : décodée, réduite, encodée en JPEG et publiée dans un canal `watch`
//!         (seule la dernière image compte : un client lent saute des images, il ne prend pas de retard).
//! Audio : joué en natif sur la sortie par défaut, coupé sauf pour le flux « solo » ;
//!         le niveau est mesuré avant la coupure pour alimenter les vumètres.

use crate::config::{Config, StreamSpec};
use anyhow::{anyhow, Context};
use bytes::Bytes;
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app as gst_app;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, watch};

/// Sans image ni son pendant ce délai, le flux est considéré comme figé et relancé.
const STALL: Duration = Duration::from_secs(15);

pub type Frame = Option<Bytes>;

#[derive(Clone, Serialize, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Status {
        id: String,
        state: &'static str,
        message: String,
    },
    Level {
        id: String,
        peak: Vec<f32>,
    },
    /// La configuration a changé : les interfaces ouvertes se resynchronisent.
    Config {
        rev: u64,
    },
}

struct Shared {
    id: String,
    frame: Arc<watch::Sender<Frame>>,
    muted: AtomicBool,
    volume: Mutex<Option<gst::Element>>,
    status: Mutex<(&'static str, String)>,
    stop: AtomicBool,
    live: AtomicBool,
    epoch: Instant,
    activity: AtomicU64,
    events: broadcast::Sender<Event>,
}

impl Shared {
    fn touch(&self) {
        self.activity.store(self.epoch.elapsed().as_millis() as u64, Ordering::Relaxed);
        self.live.store(true, Ordering::Relaxed);
    }
    fn idle(&self) -> Duration {
        let last = Duration::from_millis(self.activity.load(Ordering::Relaxed));
        self.epoch.elapsed().saturating_sub(last)
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
    fn set_status(&self, state: &'static str, message: impl Into<String>) {
        if self.stopped() {
            return;
        }
        let message = message.into();
        *self.status.lock().unwrap() = (state, message.clone());
        let _ = self.events.send(Event::Status {
            id: self.id.clone(),
            state,
            message,
        });
    }
}

struct Handle {
    spec: StreamSpec,
    height: u32,
    shared: Arc<Shared>,
}

struct Inner {
    streams: Mutex<HashMap<String, Handle>>,
    solo: Mutex<Option<String>>,
    events: broadcast::Sender<Event>,
    generation: AtomicU64,
    ndi_monitor: Option<gst::DeviceProvider>,
    /// Pourquoi la recherche de sources NDI ne fonctionne pas (`None` : elle fonctionne).
    ndi_error: Option<String>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

impl Engine {
    /// `gst::init()` doit avoir été appelé.
    pub fn new() -> Self {
        let (events, _) = broadcast::channel(1024);
        // Découverte NDI : on interroge directement le module NDI de GStreamer, qui refuse de
        // démarrer s'il ne trouve pas la bibliothèque NDI (libndi). Passer par un DeviceMonitor
        // général ne suffit pas : selon l'installation de GStreamer, d'autres modules peuvent le
        // faire démarrer quand même, et l'absence de la bibliothèque passerait inaperçue.
        let (ndi_monitor, ndi_error) = match gst::DeviceProviderFactory::find("ndideviceprovider").and_then(|f| f.get()) {
            None => (None, Some("plugin GStreamer NDI absent".to_string())),
            Some(provider) => match provider.start() {
                Ok(()) => (Some(provider), None),
                Err(_) => (None, Some("bibliothèque NDI introuvable".to_string())),
            },
        };
        Self {
            inner: Arc::new(Inner {
                streams: Mutex::new(HashMap::new()),
                solo: Mutex::new(None),
                events,
                generation: AtomicU64::new(0),
                ndi_monitor,
                ndi_error,
            }),
        }
    }

    pub fn notify(&self, event: Event) {
        let _ = self.inner.events.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    /// Change à chaque modification de la liste des flux.
    pub fn generation(&self) -> u64 {
        self.inner.generation.load(Ordering::Relaxed)
    }

    pub fn frames(&self) -> Vec<(String, watch::Receiver<Frame>)> {
        let streams = self.inner.streams.lock().unwrap();
        streams.iter().map(|(id, h)| (id.clone(), h.shared.frame.subscribe())).collect()
    }

    pub fn statuses(&self) -> HashMap<String, (String, String)> {
        let streams = self.inner.streams.lock().unwrap();
        streams
            .iter()
            .map(|(id, h)| {
                let s = h.shared.status.lock().unwrap();
                (id.clone(), (s.0.to_string(), s.1.clone()))
            })
            .collect()
    }

    pub fn ndi_available(&self) -> bool {
        self.inner.ndi_monitor.is_some()
    }

    pub fn ndi_error(&self) -> Option<String> {
        self.inner.ndi_error.clone()
    }

    pub fn ndi_sources(&self) -> Vec<String> {
        let Some(m) = &self.inner.ndi_monitor else { return vec![] };
        let mut names: Vec<String> = m.devices().iter().map(|d| d.display_name().to_string()).collect();
        names.sort();
        names.dedup();
        names
    }

    /// Aligne les pipelines sur la configuration : arrête ce qui a disparu,
    /// démarre ce qui est nouveau, relance ce qui a changé. Les autres ne sont pas touchés.
    pub fn apply(&self, cfg: &Config) {
        let mut streams = self.inner.streams.lock().unwrap();
        let wanted: HashMap<&str, &StreamSpec> = cfg.streams.iter().filter(|s| s.is_native()).map(|s| (s.id.as_str(), s)).collect();

        streams.retain(|id, h| {
            let keep = wanted.contains_key(id.as_str());
            if !keep {
                h.shared.stop.store(true, Ordering::Relaxed);
            }
            keep
        });

        let solo = self.inner.solo.lock().unwrap().clone();
        for (id, spec) in wanted {
            let same_source =
                |h: &Handle| h.height == cfg.preview && h.spec.kind == spec.kind && h.spec.source == spec.source && h.spec.tcp == spec.tcp;
            let frame = match streams.get(id) {
                Some(h) if same_source(h) => continue,
                Some(h) => {
                    h.shared.stop.store(true, Ordering::Relaxed);
                    h.shared.frame.clone()
                }
                None => Arc::new(watch::channel(None).0),
            };
            let handle = self.spawn(spec.clone(), cfg.preview, frame, solo.as_deref() != Some(id));
            streams.insert(id.to_string(), handle);
        }
        self.inner.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn restart(&self, id: &str) {
        let mut streams = self.inner.streams.lock().unwrap();
        if let Some(h) = streams.get(id) {
            h.shared.stop.store(true, Ordering::Relaxed);
            let muted = h.shared.muted.load(Ordering::Relaxed);
            let handle = self.spawn(h.spec.clone(), h.height, h.shared.frame.clone(), muted);
            streams.insert(id.to_string(), handle);
        }
    }

    /// Un seul flux natif audible à la fois (`None` : tout est coupé).
    pub fn set_solo(&self, id: Option<String>) {
        let streams = self.inner.streams.lock().unwrap();
        for (sid, h) in streams.iter() {
            let muted = id.as_deref() != Some(sid.as_str());
            h.shared.muted.store(muted, Ordering::Relaxed);
            if let Some(vol) = h.shared.volume.lock().unwrap().as_ref() {
                vol.set_property("mute", muted);
            }
        }
        *self.inner.solo.lock().unwrap() = id;
    }

    fn spawn(&self, spec: StreamSpec, height: u32, frame: Arc<watch::Sender<Frame>>, muted: bool) -> Handle {
        let shared = Arc::new(Shared {
            id: spec.id.clone(),
            frame,
            muted: AtomicBool::new(muted),
            volume: Mutex::new(None),
            status: Mutex::new(("connecting", String::new())),
            stop: AtomicBool::new(false),
            live: AtomicBool::new(false),
            epoch: Instant::now(),
            activity: AtomicU64::new(0),
            events: self.inner.events.clone(),
        });
        let (s, sp) = (shared.clone(), spec.clone());
        std::thread::Builder::new()
            .name(format!("flux-{}", spec.id))
            .spawn(move || run(sp, height, s))
            .expect("création du thread de flux");
        Handle { spec, height, shared }
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

/// Boucle de vie d'un flux : connexion, lecture, et reconnexion tant qu'il n'est pas retiré.
fn run(spec: StreamSpec, height: u32, shared: Arc<Shared>) {
    let mut backoff = 1u64;
    while !shared.stopped() {
        shared.set_status("connecting", "");
        shared.live.store(false, Ordering::Relaxed);
        shared.activity.store(shared.epoch.elapsed().as_millis() as u64, Ordering::Relaxed);
        let started = Instant::now();

        let reason = match build(&spec, height, &shared) {
            Ok(pipeline) => {
                let reason = play(&pipeline, &shared);
                let _ = pipeline.set_state(gst::State::Null);
                *shared.volume.lock().unwrap() = None;
                reason
            }
            Err(e) => Some(format!("{e:#}")),
        };

        let Some(reason) = reason else { break };
        if started.elapsed() > Duration::from_secs(30) {
            backoff = 1;
        }
        shared.set_status("error", reason);
        let wait_until = Instant::now() + Duration::from_secs(backoff);
        while Instant::now() < wait_until && !shared.stopped() {
            std::thread::sleep(Duration::from_millis(100));
        }
        backoff = (backoff * 2).min(10);
    }
}

/// Lit jusqu'à une erreur (renvoie sa description) ou jusqu'à l'arrêt demandé (`None`).
fn play(pipeline: &gst::Pipeline, shared: &Shared) -> Option<String> {
    if let Err(e) = pipeline.set_state(gst::State::Playing) {
        // Le détail de l'erreur est sur le bus.
        let detail = pipeline.bus().and_then(|b| b.pop_filtered(&[gst::MessageType::Error]));
        return Some(match detail.as_ref().map(|m| m.view()) {
            Some(gst::MessageView::Error(err)) => describe(err),
            _ => e.to_string(),
        });
    }
    let bus = pipeline.bus()?;
    let mut announced = false;
    loop {
        if shared.stopped() {
            return None;
        }
        if !announced && shared.live.load(Ordering::Relaxed) {
            announced = true;
            shared.set_status("live", "");
        }
        if shared.idle() > STALL {
            return Some(format!("aucune donnée depuis {} s", STALL.as_secs()));
        }
        let Some(msg) = bus.timed_pop(gst::ClockTime::from_mseconds(200)) else {
            continue;
        };
        match msg.view() {
            gst::MessageView::Error(err) => return Some(describe(err)),
            gst::MessageView::Eos(_) => return Some("fin du flux".into()),
            gst::MessageView::Element(el) => {
                let Some(s) = el.structure() else { continue };
                if s.name() != "level" {
                    continue;
                }
                if let Ok(arr) = s.get::<gst::glib::ValueArray>("peak") {
                    let peak: Vec<f32> = arr.iter().filter_map(|v| v.get::<f64>().ok()).map(|d| d as f32).take(2).collect();
                    shared.touch();
                    let _ = shared.events.send(Event::Level {
                        id: shared.id.clone(),
                        peak,
                    });
                }
            }
            _ => {}
        }
    }
}

/// Message d'erreur GStreamer, complété par la cause précise quand elle est connue
/// (ex. « Service Unavailable (503) »), qui n'apparaît que dans les informations de débogage.
fn describe(err: &gst::message::Error) -> String {
    let message = err.error().to_string();
    if err.debug().is_some_and(|d| d.contains("text/html")) {
        return "cette adresse renvoie une page web, pas un flux vidéo : utiliser l'adresse du flux lui-même \
                (rtmp://, rtsp://, srt://, .m3u8…)"
            .into();
    }
    match err.debug().as_ref().and_then(|d| d.lines().last().map(str::trim).map(String::from)) {
        Some(detail) if !detail.is_empty() && !detail.contains("gst_") && detail.len() < 120 => format!("{message} — {detail}"),
        _ => message,
    }
}

fn build(spec: &StreamSpec, height: u32, shared: &Arc<Shared>) -> anyhow::Result<gst::Pipeline> {
    let pipeline = gst::Pipeline::new();
    let ndi = spec.kind == "ndi";

    // L'élément dont les sorties apparaissent une fois le flux analysé.
    let source = if ndi {
        let src = gst::ElementFactory::make("ndisrc")
            .property("ndi-name", &spec.source)
            .build()
            .context("plugin NDI absent (gst-plugin-ndi + runtime NDI requis)")?;
        let demux = gst::ElementFactory::make("ndisrcdemux").build()?;
        pipeline.add_many([&src, &demux])?;
        src.link(&demux)?;
        demux
    } else {
        let dec = gst::ElementFactory::make("uridecodebin")
            .property("uri", &spec.source)
            .build()
            .context("élément uridecodebin introuvable (plugins GStreamer de base manquants)")?;
        let tcp = spec.tcp;
        dec.connect("source-setup", false, move |args| {
            let src = args[1].get::<gst::Element>().ok()?;
            if src.factory().is_some_and(|f| f.name() == "rtspsrc") {
                src.set_property("latency", 200u32);
                if tcp {
                    src.set_property_from_str("protocols", "tcp");
                }
            }
            None
        });
        pipeline.add(&dec)?;
        dec
    };

    let weak = pipeline.downgrade();
    let shared = shared.clone();
    let (has_video, has_audio) = (AtomicBool::new(false), AtomicBool::new(false));
    source.connect_pad_added(move |_, pad| {
        let Some(pipeline) = weak.upgrade() else { return };
        let media = pad
            .current_caps()
            .and_then(|c| c.structure(0).map(|s| s.name().to_string()))
            .unwrap_or_default();
        let name = pad.name();
        let result = if (media.starts_with("video/") || name.starts_with("video")) && !has_video.swap(true, Ordering::SeqCst) {
            attach_video(&pipeline, pad, height, ndi, &shared)
        } else if (media.starts_with("audio/") || name.starts_with("audio")) && !has_audio.swap(true, Ordering::SeqCst) {
            attach_audio(&pipeline, pad, ndi, &shared)
        } else {
            attach(&pipeline, pad, "fakesink sync=false async=false").map(|_| ())
        };
        if let Err(e) = result {
            gst::element_error!(pipeline, gst::CoreError::Failed, ["{e:#}"]);
        }
    });

    Ok(pipeline)
}

/// Ajoute une branche décrite en syntaxe gst-launch et la relie à `pad`.
///
/// Les branches arrivent quand le pipeline tourne déjà : une source en direct qui démarre tout
/// de suite (NDI) l'a déjà mis en lecture. Leurs sorties ont donc `async=false`, sans quoi elles
/// attendraient indéfiniment une mise en route qui a déjà eu lieu.
fn attach(pipeline: &gst::Pipeline, pad: &gst::Pad, description: &str) -> anyhow::Result<gst::Bin> {
    let bin = gst::parse::bin_from_description(description, true)?;
    pipeline.add(&bin)?;
    bin.sync_state_with_parent()?;
    let sink = bin.static_pad("sink").ok_or_else(|| anyhow!("branche sans entrée"))?;
    pad.link(&sink).map_err(|e| anyhow!("liaison impossible : {e:?}"))?;
    Ok(bin)
}

fn attach_video(pipeline: &gst::Pipeline, pad: &gst::Pad, height: u32, ndi: bool, shared: &Arc<Shared>) -> anyhow::Result<()> {
    let width = (height * 16 / 9) & !1;
    // Le SDK NDI livre des images déjà décodées (NDI|HX compris) : aucun décodeur à ajouter.
    let _ = ndi;
    let description = format!(
        "queue ! deinterlace ! videoconvert ! videoscale add-borders=true ! \
         videorate drop-only=true max-rate=25 ! \
         video/x-raw,width={width},height={height},pixel-aspect-ratio=1/1 ! \
         jpegenc quality=75 ! appsink name=sink sync=true async=false max-buffers=2 drop=true"
    );
    let bin = attach(pipeline, pad, &description)?;
    let sink = bin
        .by_name("sink")
        .and_then(|e| e.downcast::<gst_app::AppSink>().ok())
        .ok_or_else(|| anyhow!("appsink introuvable"))?;
    let shared = shared.clone();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some(map) = sample.buffer().and_then(|b| b.map_readable().ok()) {
                    shared.frame.send_replace(Some(Bytes::copy_from_slice(&map)));
                    shared.touch();
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    Ok(())
}

fn attach_audio(pipeline: &gst::Pipeline, pad: &gst::Pad, ndi: bool, shared: &Arc<Shared>) -> anyhow::Result<()> {
    let _ = ndi;
    // MULTIVIEW_NO_AUDIO=1 : machine sans sortie son (serveur, tests).
    let out = if std::env::var_os("MULTIVIEW_NO_AUDIO").is_some() {
        "fakesink sync=true async=false"
    } else {
        "autoaudiosink async-handling=true"
    };
    let muted = shared.muted.load(Ordering::Relaxed);
    let description = format!("queue ! audioconvert ! audioresample ! level interval=100000000 ! volume name=vol mute={muted} ! {out}");
    let bin = attach(pipeline, pad, &description)?;
    *shared.volume.lock().unwrap() = bin.by_name("vol");
    Ok(())
}
