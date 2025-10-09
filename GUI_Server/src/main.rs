use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use eframe::{egui, App};
use egui::{Color32, RichText, Rounding, Vec2, Ui}; // <— Ui dal modulo giusto
use egui_extras::{Size, StripBuilder};
use std::time::{Duration, Instant};
use protocol_gui_server::{Stats, AdminEvent};
use std::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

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
            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
            .show(ui, |ui| {
                // forza il frame a occupare tutta la cella
                let cell_size = ui.available_size();
                ui.set_min_size(cell_size);

                // area unica con layout centrato
                ui.allocate_ui_with_layout(
                    cell_size,
                    egui::Layout::top_down_justified(egui::Align::Center),
                    |ui| {
                        // titolo
                        let title_h = (cell_size.y * 0.22).clamp(18.0, 28.0);
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(title)
                                .size(title_h * 0.7)
                                .color(Color32::from_gray(160)),
                        );

                        ui.add_space(6.0);

                        // valore centrato
                        let value_size = (cell_size.y * 0.38).clamp(32.0, 120.0);
                        ui.with_layout(
                            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                ui.label(
                                    RichText::new(value.into())
                                        .size(value_size)
                                        .strong()
                                        .color(accent),
                                );
                            },
                        );

                        ui.add_space(2.0);
                    },
                );
            });
    }
}

impl App for Dashboard {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump_channels();

        // repaint periodico per il clock
        if self.last_tick.elapsed() >= Duration::from_secs(1) {
            self.now_utc = Utc::now();
            self.last_tick = Instant::now();
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Ruggine: Dashboard");
                ui.separator();
                ui.label(format!("Aggiornato alle {}", self.now_utc.format("%H:%M:%S")));
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // spaziatura uniforme (gap tra le celle)
            let gap = 24.0;
            ui.spacing_mut().item_spacing = Vec2::splat(gap);

            // griglia 2x2 responsive
            StripBuilder::new(ui)
                .sizes(Size::relative(0.45), 2) // <-- pre-alloca DUE righe
                .vertical(|mut v| {
                    // riga 1
                    v.strip(|row| {
                        row.sizes(Size::remainder(), 2).horizontal(|mut cells| {
                            cells.cell(|ui| {
                                Dashboard::kpi_card(
                                    ui,
                                    "Utenti online",
                                    self.online_users.to_string(),
                                    Color32::WHITE,
                                );
                            });
                            cells.cell(|ui| {
                                Dashboard::kpi_card(
                                    ui,
                                    "Gruppi creati",
                                    self.groups_total.to_string(),
                                    Color32::WHITE,
                                );
                            });
                        });
                    });

                    // riga 2
                    v.strip(|row| {
                        row.sizes(Size::remainder(), 2).horizontal(|mut cells| {
                            cells.cell(|ui| {
                                Dashboard::kpi_card(
                                    ui,
                                    "Utenti registrati",
                                    self.total_users.to_string(),
                                    Color32::WHITE,
                                );
                            });
                            cells.cell(|ui| {
                                Dashboard::kpi_card(
                                    ui,
                                    "Gruppi attivi",
                                    self.active_groups.to_string(),
                                    Color32::WHITE,
                                );
                            });
                        });
                    });
                });

        });
    }
}

pub fn spawn_ws_client(tx_ev: mpsc::Sender<AdminEvent>) {
    tokio::spawn(async move {
        let mut backoff = Duration::from_secs(2);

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

                    // resetta il backoff dopo una connessione riuscita
                    backoff = Duration::from_secs(2);
                }
                Err(_) => {
                    break;
                }
            }

            // retry con backoff semplice (max 10s)
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(Duration::from_secs(10));
        }
    });
}

#[tokio::main]
async fn main() -> eframe::Result<()> {
    let (tx_ev, rx_ev) = std::sync::mpsc::channel::<AdminEvent>();
    spawn_ws_client(tx_ev);
    let opts = eframe::NativeOptions::default();
    eframe::run_native(
        "Ruggine dashboard",
        opts,
        Box::new(move |_cc| Ok(Box::new(Dashboard::new(rx_ev)))),
    )
}
