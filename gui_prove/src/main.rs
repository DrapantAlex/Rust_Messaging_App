use client::ClientHandle;
use eframe::egui::{self, Margin};
use egui::{Align, Button, Color32, Frame, RichText, TextEdit, Vec2};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use tokio::spawn;
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Clone)]
struct Message {
    id_msg: String,
    id_from: Uuid,
    id_to: Uuid,
    text: String,
    timestamp:String
}

//i parametri dell'app
#[derive(Clone)]
struct MyApp {
    client: Option<ClientHandle>,
    connected_users: HashSet<Uuid>,
    selected_chat: Option<Uuid>, // una sorta di state come in react. cliccare su una chat lo fa cambiare, in modo tale che il pannello centrale sappia a che chat stiamo scrivendo
    input_message: String,       // testo scritto dall'utente
    messages: Vec<Message>,      // VETTORE DI MESSAGGI GENERALE SOLO PER IMPOSTARE LA GRAFICA.
}

//valori di default per i parametri
impl Default for MyApp {
    fn default() -> Self {
        let user_a = Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").unwrap();
        let user_b = Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap();
        Self {
            client: None,
            connected_users: HashSet::new(),
            selected_chat: None,
            input_message: String::new(),
            messages: vec![
                ///// DA CANCELLARE /////
                Message {
                    id_msg: "1".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ciao!".into(),
                    timestamp: "2025-10-11T14:00:00".into(),
                },
                Message {
                    id_msg: "2".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Ehi, tutto bene?".into(),
                    timestamp: "2025-10-11T14:01:00".into(),
                },
                Message {
                    id_msg: "3".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Tutto ok, tu?".into(),
                    timestamp: "2025-10-11T14:02:00".into(),
                },
                Message {
                    id_msg: "4".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Sto finendo un progettino in Rust".into(),
                    timestamp: "2025-10-11T14:03:00".into(),
                },
                Message {
                    id_msg: "5".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Grande! Hai bisogno di una mano?".into(),
                    timestamp: "2025-10-11T14:04:00".into(),
                },
                Message {
                    id_msg: "6".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Forse più tardi".into(),
                    timestamp: "2025-10-11T14:05:00".into(),
                },
                Message {
                    id_msg: "7".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ok, fammi sapere".into(),
                    timestamp: "2025-10-11T14:06:00".into(),
                },
                Message {
                    id_msg: "8".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Hai visto le news di oggi?".into(),
                    timestamp: "2025-10-11T14:07:00".into(),
                },
                Message {
                    id_msg: "9".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "No, cosa è successo?".into(),
                    timestamp: "2025-10-11T14:08:00".into(),
                },
                Message {
                    id_msg: "10".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Robe assurde come sempre".into(),
                    timestamp: "2025-10-11T14:09:00".into(),
                },
                Message {
                    id_msg: "11".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ahahah ci credo".into(),
                    timestamp: "2025-10-11T14:10:00".into(),
                },
                Message {
                    id_msg: "12".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Stasera gaming?".into(),
                    timestamp: "2025-10-11T14:11:00".into(),
                },
                Message {
                    id_msg: "13".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ci sto!".into(),
                    timestamp: "2025-10-11T14:12:00".into(),
                },
                Message {
                    id_msg: "14".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Alle 21?".into(),
                    timestamp: "2025-10-11T14:13:00".into(),
                },
                Message {
                    id_msg: "15".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Perfetto, a dopo!".into(),
                    timestamp: "2025-10-11T14:14:00".into(),
                },
                Message {
                    id_msg: "16".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Hai completato il progetto?".into(),
                    timestamp: "2025-10-11T14:15:00".into(),
                },
                Message {
                    id_msg: "17".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Quasi, sto facendo gli ultimi test".into(),
                    timestamp: "2025-10-11T14:16:00".into(),
                },
                Message {
                    id_msg: "18".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Ottimo!".into(),
                    timestamp: "2025-10-11T14:17:00".into(),
                },
                Message {
                    id_msg: "19".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Poi ti faccio vedere il codice".into(),
                    timestamp: "2025-10-11T14:18:00".into(),
                },
                Message {
                    id_msg: "20".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Perfetto, così lo revisioniamo insieme".into(),
                    timestamp: "2025-10-11T14:19:00".into(),
                },
                Message {
                    id_msg: "21".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Va bene!".into(),
                    timestamp: "2025-10-11T14:20:00".into(),
                },
                Message {
                    id_msg: "22".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Intanto faccio uno spuntino".into(),
                    timestamp: "2025-10-11T14:21:00".into(),
                },
                Message {
                    id_msg: "23".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Buon appetito".into(),
                    timestamp: "2025-10-11T14:22:00".into(),
                },
                Message {
                    id_msg: "24".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Grazie!".into(),
                    timestamp: "2025-10-11T14:23:00".into(),
                },
                Message {
                    id_msg: "25".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Dopo ci sentiamo per il gaming?".into(),
                    timestamp: "2025-10-11T14:24:00".into(),
                },
                Message {
                    id_msg: "26".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Certo!".into(),
                    timestamp: "2025-10-11T14:25:00".into(),
                },
                Message {
                    id_msg: "27".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Perfetto, allora ci vediamo alle 21".into(),
                    timestamp: "2025-10-11T14:26:00".into(),
                },
                Message {
                    id_msg: "28".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Ok, a dopo!".into(),
                    timestamp: "2025-10-11T14:27:00".into(),
                },
                Message {
                    id_msg: "29".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Hai visto l'ultimo episodio?".into(),
                    timestamp: "2025-10-11T14:28:00".into(),
                },
                Message {
                    id_msg: "30".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Sì, pazzesco!".into(),
                    timestamp: "2025-10-11T14:29:00".into(),
                },
                Message {
                    id_msg: "31".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Non vedo l'ora per il prossimo".into(),
                    timestamp: "2025-10-11T14:30:00".into(),
                },
                Message {
                    id_msg: "32".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Io nemmeno!".into(),
                    timestamp: "2025-10-11T14:31:00".into(),
                },
                Message {
                    id_msg: "33".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Hai completato il compito di Rust?".into(),
                    timestamp: "2025-10-11T14:32:00".into(),
                },
                Message {
                    id_msg: "34".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Quasi, devo ancora fare il debug".into(),
                    timestamp: "2025-10-11T14:33:00".into(),
                },
                Message {
                    id_msg: "35".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Se vuoi, ti do una mano".into(),
                    timestamp: "2025-10-11T14:34:00".into(),
                },
                Message {
                    id_msg: "36".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Sì, grazie!".into(),
                    timestamp: "2025-10-11T14:35:00".into(),
                },
                Message {
                    id_msg: "37".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Nessun problema".into(),
                    timestamp: "2025-10-11T14:36:00".into(),
                },
                Message {
                    id_msg: "38".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Allora ci vediamo stasera per gaming".into(),
                    timestamp: "2025-10-11T14:37:00".into(),
                },
                Message {
                    id_msg: "39".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Perfetto!".into(),
                    timestamp: "2025-10-11T14:38:00".into(),
                },
                Message {
                    id_msg: "40".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Porto le birre".into(),
                    timestamp: "2025-10-11T14:39:00".into(),
                },
                Message {
                    id_msg: "41".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Grande idea!".into(),
                    timestamp: "2025-10-11T14:40:00".into(),
                },
                Message {
                    id_msg: "42".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "E tu giochi sul PC o console?".into(),
                    timestamp: "2025-10-11T14:41:00".into(),
                },
                Message {
                    id_msg: "43".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "PC, come sempre".into(),
                    timestamp: "2025-10-11T14:42:00".into(),
                },
                /////// FINO A QUA //////
            ],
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
                render_central_panel(
                    ui,
                    &mut self.selected_chat,
                    &mut self.input_message,
                    client.sender.clone(),
                    &self.messages,
                );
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
                    // TODO: CARICARE I MESSAGGI DAL DB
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
    messages: &Vec<Message>,
) {
    ui.vertical(|ui| match selected_chat {
        Some(id) => {
            render_selected_chat(ui, id, input_message, sender, messages);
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
    id: &Uuid, //ID of the DESTINATARIO
    input_message: &mut String,
    sender: mpsc::UnboundedSender<C2S>,
    messages: &Vec<Message>,
) {
    render_chat_header(ui, id);
    //ui.label(format!("{}", id));    //destinatario chat.
    ui.separator();

    let total_height = ui.available_height();
    let input_height = 40.0; // spazio per casella + bottone
    let messages_height = total_height - input_height - 4.0; // 4 px margine

    egui::ScrollArea::vertical()
        .max_height(messages_height)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            render_messages(ui, id, messages);
        });

    ui.add_space(4.0);

    ui.horizontal(|ui| {
        let total_width = ui.available_width();
        let button_width = 80.0;
        let text_width = total_width - button_width - 8.0; //8.0 px di margine tra testo e button

        // Casella di testo (riempie lo spazio disponibile)
        let text_edit = egui::TextEdit::singleline(input_message)
            .hint_text("Scrivi un messaggio...")
            .desired_rows(2);
        //.desired_width(ui.available_width() - 80.0); // lascia spazio per il pulsante

        ui.add_sized(Vec2::new(text_width, 30.0), text_edit);
        //ui.add(text_edit);

        // Pulsante invia
        let button_size = Vec2::new(button_width, 30.0);
        if ui.add_sized(button_size, Button::new("Invia")).clicked() {
            println!("Messaggio inviato: {} a: {}", input_message, id);
            //utilizzo il sender preso nel clientHandler per inviare il messaggio al server
            sender
                .send(C2S::Dm {
                    to: (*id),
                    text: (input_message.to_string()),
                })
                .expect("Errore nell'invio");
            input_message.clear();
        }
    });
}

fn render_chat_header(ui: &mut egui::Ui, id: &Uuid) {
    // Crea un Frame con sfondo e angoli arrotondati
    Frame::none()
        .fill(Color32::from_rgb(4, 26, 125)) // colore di sfondo
        .inner_margin(Margin {
            top: 8.0,
            bottom: 8.0,
            left: 8.0,
            right: 8.0,
        })
        .rounding(6.0)
        .show(ui, |ui| {
            // ui.horizontal ti permette di occupare tutta la larghezza
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}", id))
                        .color(Color32::WHITE)
                        .size(20.0)
                        .heading(),
                );
                ui.add_space(ui.available_width()); // spinge il testo a sinistra, mantiene lo sfondo pieno
            });
        });
}

fn render_messages(ui: &mut egui::Ui, not_my_id: &Uuid, messages: &Vec<Message>) {
    //L'ID è QUELLO DEL DESTINATARIO DELLA CHAT!!!
    for msg in messages {
        let is_me = msg.id_from != Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").unwrap(); // poi qui andrà NOT_MY_ID

        // Layout orizzontale, e poi invertiamo se è mio
        ui.horizontal(|ui| {
            if is_me {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    chat_bubble(ui, &msg.text, &msg.timestamp, true);
                });
            } else {
                chat_bubble(ui, &msg.text, &msg.timestamp, false);
            }
        });
        ui.add_space(3.0);
    }
}

fn chat_bubble(ui: &mut egui::Ui, text: &str, timestamp: &str, mine: bool) {
    let bg = if mine {
        Color32::from_rgb(5, 94, 237) // blu chiaro
    } else {
        Color32::from_rgb(227, 227, 227) // azzurrino chiaro
    };

    let text_color = if mine { Color32::WHITE } else { Color32::BLACK };

    let response = Frame::none()
        .fill(bg)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(text_color).size(14.0));
        })
        .response; // response serve per fare l'hover

    if response.hovered() {
        ui.horizontal_centered(|ui| {           //QUESTO SERVE PER AVERE IL TIMESTAMP SEMPRE ALLINEATO ALLA BUBBLE
            ui.label(
                egui::RichText::new(timestamp)
                    .color(Color32::GRAY)
                    .size(11.0),
            );
        });
    }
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
        "Ruggine", //TITOLO FINESTRA
        options,
        Box::new(move |_cc| Box::new(app.lock().unwrap().clone())),
    )
}
