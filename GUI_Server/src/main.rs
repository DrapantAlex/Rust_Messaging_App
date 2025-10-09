use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use eframe::{egui, App};
use egui::{Color32, RichText, Rounding, Vec2, Ui}; // <— Ui dal modulo giusto
use egui_extras::{Size, StripBuilder};
use std::time::{Duration, Instant};
use protocol_gui_server::{Stats, AdminEvent};
use std::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use egui::{Direction, Layout};

const WS_URL: &str = "ws://127.0.0.1:9002";

struct Dashboard {
    started_at: Instant,
    last_tick: Instant,
    now_utc: DateTime<Utc>,
    online_users: u64,
    groups_total: u64,
    total_users: u64,
    active_groups: u64,
    rx_events: mpsc::Receiver<AdminEvent>,
}

impl Dashboard {
    fn new(rx_events: mpsc::Receiver<AdminEvent>) -> Self {
        Self {
            started_at: Instant::now(),
            last_tick: Instant::now(),
            now_utc: Utc::now(),
            online_users: 0,
            total_users: 0,
            groups_total: 0,
            active_groups: 0,
            rx_events,
        }
    }

    fn apply_stats(&mut self, s: &Stats) {
        self.online_users = s.users_online;
        self.total_users = s.users_registered;
        self.groups_total = s.groups_created;
        self.active_groups = s.active_groups;
        self.now_utc = Utc::now();
    }

    fn pump_channels(&mut self) {
        // drena tutti gli AdminEvent arrivati
        while let Ok(ev) = self.rx_events.try_recv() {
            match ev {
                AdminEvent::Snapshot(s) | AdminEvent::StatsUpdated(s) => self.apply_stats(&s),
            }
        }
    }

    // Card che riempie la cella e centra titolo + numero
    fn kpi_card(ui: &mut Ui, title: &str, value: impl Into<String>, accent: Color32) {
    let fill = if ui.visuals().dark_mode {
        Color32::from_rgb(45, 45, 45)
    } else {
        Color32::WHITE
    };

    egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(18.0))
        .inner_margin(egui::Margin::symmetric(16.0, 16.0))
        .show(ui, |ui| {
            // occupa tutta la cella disponibile
            let size = ui.available_size();
            ui.set_min_size(size);

            // layout centrato sia orizzontalmente che verticalmente
            ui.allocate_ui_with_layout(
                size,
                Layout::centered_and_justified(Direction::TopDown),
                |ui| {
                    // calcolo dinamico dei font in base all’altezza interna
                    let h = size.y.max(1.0);
                    let title_size = (h * 0.12).clamp(14.0, 26.0);
                    let value_size = (h * 0.40).clamp(32.0, 120.0);

                    ui.label(
                        RichText::new(title)
                            .size(title_size)
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.label(
                        RichText::new(value.into())
                            .size(value_size)
                            .strong()
                            .color(accent),
                    );
                },
            );
        });
    }

}

impl App for Dashboard {
    //Funzione chiamata continuamente dal runtime grafico
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        use egui::{pos2, Align2, Color32, Rect, Vec2};

        self.pump_channels();

        // tick orologio
        if self.last_tick.elapsed() >= std::time::Duration::from_secs(1) {
            self.now_utc = chrono::Utc::now();
            self.last_tick = std::time::Instant::now();
            ctx.request_repaint();
        }

        // TOP BAR (riserva spazio in alto)
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Ruggine: Dashboard");
                ui.separator();
                ui.label(format!("Aggiornato alle {}", self.now_utc.format("%H:%M:%S")));
            });
        });

        // CENTRAL: griglia 2×2 full-size, NO scroll, NO tagli
        egui::CentralPanel::default().show(ctx, |ui| {
            // ---- parametri ----
            let gap: f32 = 24.0; // spazio tra le card
            // “epsilon” in punti che toglie 1–2 pixel reali ai bordi => niente clip
            let ppp = ctx.pixels_per_point().max(1.0);
            let epsilon: f32 = 2.0 / ppp; // ~2 px fisici

            // rettangolo disponibile del pannello e “shrink” anti-clip
            let mut area: Rect = ui.available_rect_before_wrap();
            area = area.shrink(epsilon); // toglie un filo su tutti i lati

            // dimensioni cella 2×2 (uguali) usando tutta l’area meno i gap
            let cols = 2;
            let rows = 2;
            let total_gap_w = gap * (cols - 1) as f32;
            let total_gap_h = gap * (rows - 1) as f32;

            let cell_w = ((area.width()  - total_gap_w) / cols as f32).floor();
            let cell_h = ((area.height() - total_gap_h) / rows as f32).floor();

            // punto di partenza (in alto a sinistra)
            let mut y = area.min.y;

            for r in 0..rows {
                let mut x = area.min.x;
                for c in 0..cols {
                    let cell_rect = Rect::from_min_size(pos2(x, y), Vec2::new(cell_w, cell_h));
                    ui.allocate_ui_at_rect(cell_rect, |ui| {
                        use egui::{ Color32, RichText, Rounding};

                        let rect = ui.max_rect();

                        // --- sfondo arrotondato uniforme ---
                        let radius = 16.0;
                        let bg     = ui.visuals().widgets.inactive.bg_fill;
                        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
                        ui.painter().rect(rect, Rounding::same(radius), bg, stroke);

                        // --- area interna con padding ---
                        let inner = rect.shrink(16.0);
                        ui.set_clip_rect(inner);

                        // --- dati della card ---
                        let (title, value) = match (r, c) {
                            (0, 0) => ("Utenti online",     self.online_users.to_string()),
                            (0, 1) => ("Gruppi creati",     self.groups_total.to_string()),
                            (1, 0) => ("Utenti registrati", self.total_users.to_string()),
                            (1, 1) => ("Gruppi attivi",     self.active_groups.to_string()),
                            _ => ("", String::new()),
                        };

                        // --- font e dimensioni dinamiche ---
                        let big_size = (inner.height() * 0.38).clamp(22.0, 96.0);
                        let title_size = (inner.height() * 0.11).clamp(14.0, 22.0);

                        // --- contenuto centrato ---
                        ui.allocate_ui_at_rect(inner, |ui| {
                            use egui::{vec2, FontId, Layout, Align};

                            // font id
                            let title_font = FontId::proportional(title_size);
                            let value_font = FontId::proportional(big_size);

                            // misura precisa delle due righe (senza wrapping)
                            let (title_h, value_h) = ui.fonts(|f| {
                                let t = f.layout_no_wrap(title.to_string(), title_font.clone(), ui.visuals().weak_text_color());
                                let v = f.layout_no_wrap(value.clone(), value_font.clone(), Color32::WHITE);
                                (t.size().y, v.size().y)
                            });

                            // spaziatura tra titolo e numero (puoi tenere la tua formula)
                            let spacing = (inner.height() * 0.15).clamp(6.0, 28.0);

                            // altezza totale del blocco titolo+spazio+numero
                            let block_h = title_h + spacing + value_h;

                            // rettangolo centrato verticalmente/orizzontalmente nella card
                            let block_rect = egui::Rect::from_center_size(inner.center(), vec2(inner.width(), block_h));

                            // disegna dentro al rettangolo centrato
                            ui.allocate_ui_at_rect(block_rect, |ui| {
                                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(title)
                                            .size(title_size)
                                            .color(Color32::WHITE),
                                    );
                                    ui.add_space(spacing);
                                    ui.label(
                                        RichText::new(&value)
                                            .size(big_size)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                });
                            });
                        });
                    });
                    x += cell_w + gap;
                }
            y += cell_h + gap;
        }
    });
}

}

pub fn spawn_ws_client(tx_ev: mpsc::Sender<AdminEvent>) {
    tokio::spawn(async move {
        loop {
            match connect_async(WS_URL).await {
                Ok((ws, _resp)) => {

                    let (_write, mut read) = ws.split();

                    // leggi finché la connessione resta viva
                    while let Some(msg) = read.next().await {
                        match msg {
                            Ok(Message::Text(txt)) => {
                                if let Ok(ev) = serde_json::from_str::<AdminEvent>(&txt) {
                                    let _ = tx_ev.send(ev);
                                }
                            }
                            Ok(_) => continue,
                            Err(_) => {
                                break;
                            }
                        }
                    }
                }
                Err(_) => {
                    break;
                }
            }
        }
    });
}

#[tokio::main]
async fn main() -> eframe::Result<()> {
    let (tx_ev, rx_ev) = std::sync::mpsc::channel::<AdminEvent>();
    spawn_ws_client(tx_ev);

     let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(true)          // finestra con bordi/titlebar OS
            .with_fullscreen(false)          // NON fullscreen (evita overlap con taskbar)
            .with_maximized(true)            // massimizzata: Windows rispetta la taskbar
            .with_inner_size(egui::vec2(1100.0, 750.0)), // dimensione iniziale se non max
        ..Default::default()
    };

    eframe::run_native(
        "Ruggine dashboard",
        native_options,
        Box::new(move |_cc| Ok(Box::new(Dashboard::new(rx_ev)))),
    )
}
