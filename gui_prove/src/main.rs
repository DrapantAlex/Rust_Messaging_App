use client::ClientHandle;
use eframe::egui;
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use tokio::sync::{mpsc};
use tokio::spawn;
use uuid::Uuid;

//i parametri dell'app
#[derive(Clone)]
struct MyApp {
    client: Option<ClientHandle>,
    connected_users: HashSet<Uuid>,
    selected_chat: Option<Uuid>, // una sorta di state come in react. cliccare su una chat lo fa cambiare, in modo tale che il pannello centrale sappia a che chat stiamo scrivendo
    input_message: String,       // testo scritto dall'utente
}

//valori di default per i parametri
impl Default for MyApp {
    fn default() -> Self {
        Self {
            client: None,
            connected_users: HashSet::new(),
            selected_chat: None,
            input_message: String::new(),
        }
    }
}

impl eframe::App for MyApp {
    // funzione update: svolge quello che deve essere fatto per aggiornare continuamente la schermata.
    // esempio -> aggiorna la lista di chat disponibili
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(client) = &self.client {
            if let Ok(clients) = client.all_clients.try_lock() {
                //try_lock perchè non è bloccante
                self.connected_users = clients.clone();
            }
        }

        //pannello laterale
        egui::SidePanel::left("side_panel").show(ctx, |ui| {
            // CHIAMO COSì RENDER_SIDE_PANEL PERCHè CLIENT è UN OPTIONAL.
            // UPDATE VIENE CHIAMATA IN CONTINUAZIONE QUINDI SE NON MI ACCERTO PRIMA CHE CLIENT CONTENGA UN VALORE, VA IN PANIC
            if let Some(client) = &self.client {
                render_side_panel(
                    ui,
                    &self.connected_users,
                    &mut self.selected_chat,
                    client.id, // id del client loggato
                );
            }
        });

        // pannello centrale
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(client) = &self.client {
                render_central_panel(ui, &mut self.selected_chat, &mut self.input_message,client.sender.clone());
            }
        });
    }
}

// Funzione per il pannello sinistro (Nome app + tuo id + lista chat)
fn render_side_panel(
    ui: &mut egui::Ui,                //UI
    connected_users: &HashSet<Uuid>,  //LISTA AGGIORNATA DI UTENTI CONNESSI
    selected_chat: &mut Option<Uuid>, //CHAT CHE HA SELEZIONATO AL MOMENTO
    user_id: Uuid,                    //ID DEL CLIENT
) {
    ui.heading(egui::RichText::new("Ruggine").strong().size(32.0));
    ui.label(format!("Il tuo id:{}", user_id.to_string()));
    ui.separator();
    ui.heading(egui::RichText::new("Le tue chat").strong().size(20.0));

    // Scroll se ci sono molte chat
    egui::ScrollArea::vertical().show(ui, |ui| {
        // ITERO SULL'INSIEME DI CONNECTED_USERS, MA DEVO SALTARE ME STESSO (ovvero user_id)
        for id in connected_users {
            if id != &user_id {
                let button = egui::Button::new(id.to_string())
                    .min_size(egui::Vec2::new(ui.available_width(), 70.0)); // larghezza piena del pannello
                if ui.add(button).clicked() {
                    println!("Hai cliccato sulla chat {}", id); // for debug,
                    *selected_chat = Some(*id); //cambia lo "state"
                }
            }
        }
    });
}

// Funzione per il pannello centrale
fn render_central_panel(
    ui: &mut egui::Ui,
    selected_chat: &Option<Uuid>,
    input_message: &mut String,
    sender: mpsc::UnboundedSender<C2S>,
) {
    ui.vertical(|ui| match selected_chat {
        Some(id) => {
            render_selected_chat(ui, id, input_message,sender);
        }
        None => {
            ui.heading("Nessuna chat selezionata");
            ui.label("Seleziona una chat dal pannello a sinistra");
        }
    });
}

// cosa mostrare quando viene selezionata la chat (destinatario, messaggi vecchi, casella invio)
fn render_selected_chat(
    ui: &mut egui::Ui,
    id: &Uuid,
    input_message: &mut String,
    sender: mpsc::UnboundedSender<C2S>
) {
    ui.label(format!("{}", id));
    ui.separator();
    ui.add_space(10.0); // spazio tra contenuto e input

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.horizontal(|ui| {
            // Casella di testo (riempie lo spazio disponibile)
            let text_edit = egui::TextEdit::singleline(input_message)
                .hint_text("Scrivi un messaggio...")
                .desired_width(ui.available_width() - 80.0); // lascia spazio per il pulsante 
            ui.add(text_edit);

            // Pulsante invia
            if ui.button("Invia").clicked() {
                println!("Messaggio inviato: {} a: {}", input_message, id);
                //utilizzo il sender preso nel clientHandler per inviare il messaggio al server
                sender.send(C2S::Dm { to: (*id), text: (input_message.to_string()) }).expect("Errore nell'invio");
                input_message.clear();
            }
        });
    });
}

#[tokio::main]
async fn main() -> eframe::Result<()> {
    let app = Arc::new(Mutex::new(MyApp::default()));

    // spawn tokio per connettere il client -> chiamo la funzione connect di client/lib
    {
        let app_clone = Arc::clone(&app);
        tokio::spawn(async move {
            if let Ok(handle) = client::connect("ws://127.0.0.1:9001").await {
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
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Chat",
        options,
        Box::new(move |_cc| Box::new(app.lock().unwrap().clone())),
    )
}
