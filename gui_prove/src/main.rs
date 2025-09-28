use eframe::egui;
use uuid::Uuid;

fn ui_counter(ui: &mut egui::Ui, counter: &mut i32) {
    // Put the buttons and label on the same row:
    ui.horizontal(|ui| {
        if ui.button("−").clicked() {
            *counter -= 1;
        }
        ui.label(counter.to_string());
        if ui.button("+").clicked() {
            *counter += 1;
        }
    });
}

struct MyApp {
    clients: Vec<Uuid>,
    selected_chat: Option<Uuid>, // una sorta di state come in react. cliccare su una chat lo fa cambiare, in modo tale che il pannello centrale sappia a che chat stiamo scrivendo
    input_message: String,       // testo scritto dall'utente
}

impl Default for MyApp {
    fn default() -> Self {
        Self {
            clients: vec![Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()],
            selected_chat: None,
            input_message: String::new(),
        }
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("side_panel").show(ctx, |ui| {
            render_side_panel(ui, &self.clients, &mut self.selected_chat);
        });

        // pannello centrale
        egui::CentralPanel::default().show(ctx, |ui| {
            render_central_panel(ui, &mut self.selected_chat, &mut self.input_message);
        });
    }
}

// Funzione per il pannello sinistro
fn render_side_panel(ui: &mut egui::Ui, clients: &Vec<Uuid>, selected_chat: &mut Option<Uuid>) {
    ui.heading(egui::RichText::new("Ruggine").strong().size(32.0));
    ui.separator();
    ui.heading(egui::RichText::new("Le tue chat").strong().size(20.0));

    // Scroll se ci sono molte chat
    egui::ScrollArea::vertical().show(ui, |ui| {
        for id in clients {
            let button = egui::Button::new(id.to_string())
                .min_size(egui::Vec2::new(ui.available_width(), 70.0)); // larghezza piena del pannello
            if ui.add(button).clicked() {
                println!("Hai cliccato sulla chat {}", id); // for debug,
                *selected_chat = Some(*id); //cambia lo "state"
            }
        }
    });
}

// Funzione per il pannello centrale
fn render_central_panel(
    ui: &mut egui::Ui,
    selected_chat: &Option<Uuid>,
    input_message: &mut String,
) {
    ui.vertical(|ui| match selected_chat {
        Some(id) => {
            render_selected_chat(ui, id, input_message);
        }
        None => {
            ui.heading("Nessuna chat selezionata");
            ui.label("Seleziona una chat dal pannello a sinistra");
        }
    });
}

fn render_selected_chat(ui: &mut egui::Ui, id: &Uuid, input_message: &mut String) {
    ui.label(format!("{}", id));
    ui.separator();
    ui.add_space(10.0); // spazio tra contenuto e input

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.horizontal(|ui| {
            // Casella di testo (riempie lo spazio disponibile)
            let text_edit = egui::TextEdit::singleline(input_message)
                .hint_text("Scrivi un messaggio...")
                .desired_width(ui.available_width() - 80.0);// lascia spazio per il pulsante 
            ui.add(text_edit);

            // Pulsante invia
            if ui.button("Invia").clicked() {
                println!("Messaggio inviato: {} a: {}", input_message,id);
                input_message.clear();
            }
        });
    });
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native("Chat", options, Box::new(|_cc| Box::new(MyApp::default())))
}
