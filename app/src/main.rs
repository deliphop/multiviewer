//! Fenêtre de bureau : démarre le moteur puis affiche l'interface qu'il sert en local.
//! L'interface passe par http://127.0.0.1 (et non par le schéma interne de Tauri) pour que
//! les lecteurs YouTube/Vimeo reçoivent une origine HTTP normale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::UpdaterExt;

fn main() {
    let running = match multiview_core::start() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Multiview ne peut pas démarrer : {e:#}");
            std::process::exit(1);
        }
    };
    let url = running.url.parse().expect("URL locale valide");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Multiview")
                .inner_size(1600.0, 900.0)
                .min_inner_size(640.0, 360.0)
                .build()?;

            // Recherche d'une mise à jour au lancement, sans jamais bloquer l'application.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = offer_update(handle).await {
                    eprintln!("Recherche de mise à jour impossible : {e}");
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de la fenêtre");
}

/// Si une version plus récente est publiée, demande avant d'installer : rien ne se fait
/// tout seul, pour ne pas couper les flux en pleine utilisation. Le paquet téléchargé est
/// refusé si sa signature ne correspond pas à la clé publique de `tauri.conf.json`.
async fn offer_update(app: AppHandle) -> tauri_plugin_updater::Result<()> {
    let Some(update) = app.updater()?.check().await? else {
        return Ok(());
    };

    let question = format!(
        "La version {} est disponible (version installée : {}).\n\n\
         L'installer maintenant ? L'application redémarrera et les flux seront interrompus.",
        update.version, update.current_version
    );
    let dialog = app
        .dialog()
        .message(question)
        .title("Mise à jour de Multiview")
        .buttons(MessageDialogButtons::OkCancelCustom("Installer".into(), "Plus tard".into()));
    let accepted = tauri::async_runtime::spawn_blocking(move || dialog.blocking_show())
        .await
        .unwrap_or(false);

    if accepted {
        update.download_and_install(|_, _| {}, || {}).await?;
        app.restart();
    }
    Ok(())
}
