//! Mode sans fenêtre : lance le moteur et affiche l'adresse à ouvrir dans un navigateur.
fn main() -> anyhow::Result<()> {
    let running = multiview_core::start()?;
    println!("Multiview : {}", running.url);
    loop {
        std::thread::park();
    }
}
