//! Configuration persistée (liste des flux, disposition, qualité d'aperçu).
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_STREAMS: usize = 16;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StreamSpec {
    pub id: String,
    /// "youtube" | "vimeo" | "vimeo-event" (iframes) — "uri" | "ndi" (GStreamer)
    pub kind: String,
    /// Identifiant vidéo, URI (rtsp://, rtmp://, srt://, udp://, http(s)://…) ou nom NDI.
    pub source: String,
    #[serde(default)]
    pub label: String,
    /// RTSP : forcer le transport TCP (utile derrière un NAT ou en Wi-Fi).
    #[serde(default)]
    pub tcp: bool,
}

impl StreamSpec {
    pub fn is_native(&self) -> bool {
        matches!(self.kind.as_str(), "uri" | "ndi")
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Config {
    #[serde(default = "default_layout")]
    pub layout: String,
    /// Hauteur en pixels des aperçus des flux natifs.
    #[serde(default = "default_preview")]
    pub preview: u32,
    #[serde(default)]
    pub streams: Vec<StreamSpec>,
}

fn default_layout() -> String {
    "auto".into()
}
fn default_preview() -> u32 {
    360
}

impl Default for Config {
    fn default() -> Self {
        Self {
            layout: default_layout(),
            preview: default_preview(),
            streams: vec![],
        }
    }
}

impl Config {
    /// Borne les valeurs venues de l'extérieur.
    pub fn sanitize(mut self) -> Self {
        self.preview = self.preview.clamp(180, 1080);
        self.streams.truncate(MAX_STREAMS);
        self.streams
            .retain(|s| !s.id.is_empty() && s.id.len() <= 64 && !s.source.is_empty());
        let mut seen = std::collections::HashSet::new();
        self.streams.retain(|s| seen.insert(s.id.clone()));
        self
    }

    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("multiview")
            .join("config.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .map(Config::sanitize)
            .unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(id: &str) -> StreamSpec {
        StreamSpec {
            id: id.into(),
            kind: "uri".into(),
            source: "rtsp://x/y".into(),
            label: String::new(),
            tcp: false,
        }
    }

    #[test]
    fn sanitize_bounds_everything() {
        let mut streams: Vec<StreamSpec> = (0..40).map(|i| stream(&format!("s{i}"))).collect();
        streams[1].id = "s0".into(); // doublon
        streams[2].source.clear(); // sans source
        let cfg = Config {
            layout: "auto".into(),
            preview: 5000,
            streams,
        }
        .sanitize();
        assert_eq!(cfg.preview, 1080);
        assert!(cfg.streams.len() <= MAX_STREAMS);
        assert_eq!(cfg.streams.iter().filter(|s| s.id == "s0").count(), 1);
        assert!(cfg.streams.iter().all(|s| !s.source.is_empty()));
    }

    #[test]
    fn old_files_without_optional_fields_still_load() {
        let cfg: Config = serde_json::from_str(r#"{"streams":[{"id":"a","kind":"youtube","source":"abc"}]}"#).unwrap();
        assert_eq!((cfg.layout.as_str(), cfg.preview, cfg.streams.len()), ("auto", 360, 1));
        assert!(!cfg.streams[0].is_native());
    }
}
