use client::ClientHandle;
use eframe::egui::{self, Margin};
use egui::{Align, Button, Checkbox, Color32, Frame, RichText, TextEdit, Vec2, Window};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, Utc};
use client::MyApp;
use std::str::FromStr;
use tokio::spawn;
use tokio::sync::mpsc;
use uuid::Uuid;
use hw_monitoring::CpuMonitor;

mod api;
use api::ClientState;

pub type ClientId = Uuid;

#[tokio::main]
async fn main() -> eframe::Result<()> {
    let app: Arc<Mutex<MyApp>> = Arc::new(Mutex::new(MyApp::default()));

    // Cloniamo il riferimento per il thread di connessione
    let app_handle = Arc::clone(&app);

    // start monitoring the CPU
    let cpu_monitor = CpuMonitor::new("client");
    tokio::spawn(async move {
        cpu_monitor.start_monitoring().await;
    });

    // spawn tokio per connettere il client -> chiamo la funzione connect di client/lib
    {
        let app_clone = Arc::clone(&app);
        tokio::spawn(async move {
            if let Ok(handle) = client::connect("ws://127.0.0.1:9001", app_handle).await {
                println!("Connesso come {}", handle.id);

                // assegna il client handle alla GUI
                let mut app = app_clone.lock().unwrap();
                app.client = Some(handle);
            } else {
                println!("Connessione fallita");
            }
        });
    }

    // avvia la GUI, passando myApp, per i parametri
    let mut native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "Ruggine", //TITOLO FINESTRA
        native_options,
        Box::new(move |cc| {
            // Ottieni il contesto di egui
            let ctx = &cc.egui_ctx;

            // --- LA PARTE FONDAMENTALE ---
            // 1. Ottieni la Modalità Chiara (Light Visuals)
            let visuals = egui::Visuals::light();

            // 2. Applica la Modalità Chiara al contesto di egui
            ctx.set_visuals(visuals);
            // -----------------------------

            Box::new({
                let app_guard = app.lock().unwrap(); // blocca sincrono
                app_guard.clone()
            })
        }),
    )
}
