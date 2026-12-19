//! Test de bout en bout du moteur : un vrai fichier vidéo doit produire des aperçus JPEG
//! et passer à l'état « live ». Nécessite GStreamer avec les plugins base et good.
use gstreamer as gst;
use gstreamer::prelude::*;
use multiview_core::config::{Config, StreamSpec};
use multiview_core::engine::Engine;
use std::time::{Duration, Instant};

#[test]
fn a_file_stream_goes_live_and_yields_jpeg_previews() {
    std::env::set_var("MULTIVIEW_NO_AUDIO", "1");
    gst::init().unwrap();

    // Fabrique 4 s de vidéo de test (MJPEG dans un AVI : codecs présents partout).
    let path = std::env::temp_dir().join(format!("multiview-smoke-{}.avi", std::process::id()));
    let location = path.to_str().unwrap().replace('\\', "/");
    let make = gst::parse::launch(&format!(
        "videotestsrc num-buffers=100 ! video/x-raw,width=320,height=240,framerate=25/1 ! jpegenc ! avimux ! filesink location=\"{location}\""
    ))
    .unwrap();
    make.set_state(gst::State::Playing).unwrap();
    let msg = make
        .bus()
        .unwrap()
        .timed_pop_filtered(gst::ClockTime::from_seconds(20), &[gst::MessageType::Eos, gst::MessageType::Error]);
    make.set_state(gst::State::Null).unwrap();
    assert!(
        matches!(msg.as_ref().map(|m| m.view()), Some(gst::MessageView::Eos(_))),
        "génération du fichier de test"
    );

    let uri = gst::glib::filename_to_uri(&path, None).unwrap().to_string();
    let engine = Engine::new();
    let spec = StreamSpec {
        id: "t".into(),
        kind: "uri".into(),
        source: uri,
        label: "test".into(),
        tcp: false,
    };
    engine.apply(&Config {
        layout: "auto".into(),
        preview: 180,
        streams: vec![spec],
    });

    let (_, rx) = engine.frames().pop().expect("le flux natif est enregistré");
    let deadline = Instant::now() + Duration::from_secs(20);
    let jpeg = loop {
        if let Some(frame) = rx.borrow().clone() {
            break frame;
        }
        assert!(Instant::now() < deadline, "aucune image reçue : {:?}", engine.statuses());
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "l'aperçu est un JPEG");
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(engine.statuses()["t"].0, "live");

    // Retirer le flux arrête son pipeline.
    engine.apply(&Config::default());
    assert!(engine.frames().is_empty());
    let _ = std::fs::remove_file(path);
}
