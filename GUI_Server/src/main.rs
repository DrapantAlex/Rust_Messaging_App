use chrono::{DateTime, Utc};
use eframe::{egui, App};
use egui::{Color32, RichText, Rounding, Vec2, Ui}; // <— Ui dal modulo giusto
use egui_extras::{Size, StripBuilder};
use rand::Rng;
use std::time::{Duration, Instant};

struct Dashboard {
    started_at: Instant,
    last_tick: Instant,
    now_utc: DateTime<Utc>,
    online_users: u32,
    groups_total: u32,
    total_users: u32,
    active_groups: u32,
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            started_at: Instant::now(),
            last_tick: Instant::now(),
            now_utc: Utc::now(),
            online_users: 0,
            groups_total: 0,
            total_users: 0,
            active_groups: 0,
        }
    }
}

impl Dashboard {
    fn push_sample(&mut self) {
        /*
        TODO: Funzione che interroga l'API esposte dal server per acquisire i parametri da visualizzare
        let mut rng = rand::thread_rng();
        let base_online =
            180i32 + ((self.started_at.elapsed().as_secs_f32() / 20.0).sin() * 40.0) as i32;
        let jitter = rng.gen_range(-10..=10);
        self.online_users = (base_online + jitter).max(0) as u32;

        self.groups_total = self.groups_total.saturating_add(rng.gen_range(0..=3));
        self.total_users = self.total_users.saturating_add(rng.gen_range(0..=5));

        let max_active = self.groups_total.max(50);
        let base_active = (max_active as f32 * 0.35) as u32;
        let jitter_active = rng.gen_range(0..=15);
        self.active_groups = base_active.saturating_add(jitter_active);

        self.now_utc = Utc::now();*/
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
        if self.last_tick.elapsed() >= Duration::from_secs(1) {
            self.push_sample();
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

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions::default();
    eframe::run_native(
        "Ruggine dashboard",
        opts,
        Box::new(|_cc| Ok(Box::new(Dashboard::default()))),
    )
}
