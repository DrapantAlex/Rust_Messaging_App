use client::ClientHandle;
use eframe::egui::{self, Margin};
use egui::{Align, Button, Checkbox, Color32, Frame, RichText, TextEdit, Vec2, Window};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, Utc};
use std::str::FromStr;
use tokio::spawn;
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Clone)]
struct Message {
    id_msg: String,
    id_from: Uuid,
    id_to: Uuid,
    text: String,
    timestamp: chrono::DateTime<chrono::Utc>,
}

//i parametri dell'app
#[derive(Clone)]
struct MyApp {
    client: Option<ClientHandle>,
    connected_users: HashSet<Uuid>,
    selected_chat: Option<Uuid>, // una sorta di state come in react. cliccare su una chat lo fa cambiare, in modo tale che il pannello centrale sappia a che chat stiamo scrivendo
    input_message: String,       // testo scritto dall'utente
    messages: Vec<Message>,      // VETTORE DI MESSAGGI GENERALE SOLO PER IMPOSTARE LA GRAFICA.
    creating_group: bool,        // stato per mostrare il popup
    group_selected_users: HashSet<Uuid>,
    group_name: String,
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
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:00:00Z").unwrap(),
                },
                Message {
                    id_msg: "2".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Ehi, tutto bene?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:01:00Z").unwrap(),
                },
                Message {
                    id_msg: "3".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Tutto ok, tu?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:02:00Z").unwrap(),
                },
                Message {
                    id_msg: "4".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Sto finendo un progettino in Rust".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:03:00Z").unwrap(),
                },
                Message {
                    id_msg: "5".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Grande! Hai bisogno di una mano?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:04:00Z").unwrap(),
                },
                Message {
                    id_msg: "6".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Forse più tardi".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:05:00Z").unwrap(),
                },
                Message {
                    id_msg: "7".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ok, fammi sapere".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:06:00Z").unwrap(),
                },
                Message {
                    id_msg: "8".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Hai visto le news di oggi?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:07:00Z").unwrap(),
                },
                Message {
                    id_msg: "9".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "No, cosa è successo?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:08:00Z").unwrap(),
                },
                Message {
                    id_msg: "10".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Robe assurde come sempre".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:09:00Z").unwrap(),
                },
                Message {
                    id_msg: "11".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ahahah ci credo".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:10:00Z").unwrap(),
                },
                Message {
                    id_msg: "12".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Stasera gaming?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:11:00Z").unwrap(),
                },
                Message {
                    id_msg: "13".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Ci sto!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:12:00Z").unwrap(),
                },
                Message {
                    id_msg: "14".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Alle 21?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:13:00Z").unwrap(),
                },
                Message {
                    id_msg: "15".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Perfetto, a dopo!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:14:00Z").unwrap(),
                },
                Message {
                    id_msg: "16".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Hai completato il progetto?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:15:00Z").unwrap(),
                },
                Message {
                    id_msg: "17".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Quasi, sto facendo gli ultimi test".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:16:00Z").unwrap(),
                },
                Message {
                    id_msg: "18".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Ottimo!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:17:00Z").unwrap(),
                },
                Message {
                    id_msg: "19".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Poi ti faccio vedere il codice".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:18:00Z").unwrap(),
                },
                Message {
                    id_msg: "20".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Perfetto, così lo revisioniamo insieme".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:19:00Z").unwrap(),
                },
                Message {
                    id_msg: "21".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Va bene!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:20:00Z").unwrap(),
                },
                Message {
                    id_msg: "22".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Intanto faccio uno spuntino".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:21:00Z").unwrap(),
                },
                Message {
                    id_msg: "23".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Buon appetito".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:22:00Z").unwrap(),
                },
                Message {
                    id_msg: "24".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Grazie!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:23:00Z").unwrap(),
                },
                Message {
                    id_msg: "25".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Dopo ci sentiamo per il gaming?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:24:00Z").unwrap(),
                },
                Message {
                    id_msg: "26".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Certo!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:25:00Z").unwrap(),
                },
                Message {
                    id_msg: "27".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Perfetto, allora ci vediamo alle 21".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:26:00Z").unwrap(),
                },
                Message {
                    id_msg: "28".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Ok, a dopo!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:27:00Z").unwrap(),
                },
                Message {
                    id_msg: "29".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Hai visto l'ultimo episodio?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:28:00Z").unwrap(),
                },
                Message {
                    id_msg: "30".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Sì, pazzesco!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:29:00Z").unwrap(),
                },
                Message {
                    id_msg: "31".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Non vedo l'ora per il prossimo".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:30:00Z").unwrap(),
                },
                Message {
                    id_msg: "32".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Io nemmeno!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:31:00Z").unwrap(),
                },
                Message {
                    id_msg: "33".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Hai completato il compito di Rust?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:32:00Z").unwrap(),
                },
                Message {
                    id_msg: "34".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Quasi, devo ancora fare il debug".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:33:00Z").unwrap(),
                },
                Message {
                    id_msg: "35".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Se vuoi, ti do una mano".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:34:00Z").unwrap(),
                },
                Message {
                    id_msg: "36".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Sì, grazie!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:35:00Z").unwrap(),
                },
                Message {
                    id_msg: "37".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Nessun problema".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:36:00Z").unwrap(),
                },
                Message {
                    id_msg: "38".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Allora ci vediamo stasera per gaming".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:37:00Z").unwrap(),
                },
                Message {
                    id_msg: "39".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Perfetto!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:38:00Z").unwrap(),
                },
                Message {
                    id_msg: "40".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "Porto le birre".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:39:00Z").unwrap(),
                },
                Message {
                    id_msg: "41".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "Grande idea!".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:40:00Z").unwrap(),
                },
                Message {
                    id_msg: "42".into(),
                    id_from: user_b,
                    id_to: user_a,
                    text: "E tu giochi sul PC o console?".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:41:00Z").unwrap(),
                },
                Message {
                    id_msg: "43".into(),
                    id_from: user_a,
                    id_to: user_b,
                    text: "PC, come sempre".into(),
                    timestamp: DateTime::<Utc>::from_str("2025-10-11T14:42:00Z").unwrap(),
                },
                /////// FINO A QUA //////
            ],
            creating_group: false,
            group_selected_users: HashSet::new(),
            group_name: String::new(),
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
            //if let Some(client) = &self.client {          // non serve più fare il controll su client perchè viene fatto internamente
            render_side_panel(ui, self);
            //}
        });

        // pannello centrale
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(client) = &self.client {
                render_central_panel(
                    ui,
                    &mut self.selected_chat,
                    &mut self.input_message,
                    client.sender.clone(),
                    &mut self.messages,
                    &client.id,
                );
            }
        });
    }
}

// Funzione per il pannello sinistro (Nome app + tuo id + lista chat)
fn render_side_panel(
    ui: &mut egui::Ui, //UI
    state: &mut MyApp,
) {
    ui.heading(RichText::new("Ruggine").strong().size(32.0));

    ui.separator();
    ui.heading(egui::RichText::new("Le tue chat").strong().size(20.0));

    // Scroll se ci sono molte chat
    ui.vertical(|ui| {
        // PARTE SCROLLABILE
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(client) = state.client.as_ref() {
                for id in &state.connected_users {
                    if id != &client.id {
                        //unwrap sicuro perchè viene controllato che ci sia un client prima di chiamare sidePanel
                        let is_selected = state.selected_chat.map_or(false, |sel| sel == *id);

                        let mut button = Button::new(id.to_string())
                            .min_size(Vec2::new(ui.available_width(), 70.0))
                            .fill(Color32::WHITE);

                        if is_selected {
                            button = button
                                .stroke(egui::Stroke::new(2.0, Color32::from_rgb(5, 94, 237)));
                        }

                        if ui.add(button).clicked() {
                            state.selected_chat = Some(*id);
                        }
                    }
                }
            }
        });

        // SPAZIO PER SPINGERE IL RIQUADRO IN FONDO
        ui.add_space(10.0);

        // Riquadro fisso in basso (esempio con un bottone o qualsiasi widget)
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if let Some(client) = state.client.as_ref() {
                egui::Frame::none()
                    .stroke(egui::Stroke::new(2.0, egui::Color32::from_rgb(5, 94, 237))) // bordo
                    .rounding(egui::Rounding::same(6.0)) // angoli arrotondati
                    .inner_margin(egui::Margin::symmetric(8.0, 15.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(format!("Il tuo id: {} ", client.id.to_string()));
                    });

                let button_new_group = egui::Button::new(
                    RichText::new("Nuovo Gruppo".to_string()).color(Color32::WHITE),
                )
                .min_size(egui::Vec2::new(ui.available_width(), 25.0))
                .fill(Color32::from_rgb(5, 94, 237));

                if ui.add(button_new_group).clicked() {
                    state.creating_group = true;
                    state.group_selected_users.clear();
                }
            }
        });
    });

    // --- POPUP MODALE PER CREARE GRUPPO ---
    if state.creating_group {
        Window::new("Crea Nuovo Gruppo")
            .collapsible(false)
            .resizable(true)
            .show(ui.ctx(), |ui| {
                ui.vertical(|ui| {
                    // campo di testo per nome gruppo
                    ui.horizontal(|ui| {
                        ui.label("Nome gruppo:");
                        ui.add(TextEdit::singleline(&mut state.group_name));
                    });

                    if let Some(client) = state.client.as_ref() {
                        for id in &state.connected_users {
                            if id != &client.id {
                                let mut selected = state.group_selected_users.contains(id);
                                if ui.checkbox(&mut selected, id.to_string()).clicked() {
                                    if selected {
                                        state.group_selected_users.insert(*id);
                                    } else {
                                        state.group_selected_users.remove(id);
                                    }
                                }
                            }
                        }

                        ui.horizontal(|ui| {
                            if ui.button("Crea gruppo").clicked() {
                                println!(
                                    "Creazione gruppo con utenti: {:?}",
                                    state.group_selected_users
                                );
                                state.creating_group = false;
                            }
                            if ui.button("Annulla").clicked() {
                                state.creating_group = false;
                            }
                        });
                    }
                });
            });
    }
}

// Funzione per il pannello centrale
fn render_central_panel(
    ui: &mut egui::Ui,
    selected_chat: &Option<Uuid>,
    input_message: &mut String,
    sender: mpsc::UnboundedSender<C2S>,
    messages: &mut Vec<Message>,
    id: &Uuid,
) {
    ui.vertical(|ui| match selected_chat {
        Some(other_id) => {
            render_selected_chat(ui, other_id, input_message, sender, messages, id);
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
    other_id: &Uuid, //ID of the DESTINATARIO
    input_message: &mut String,
    sender: mpsc::UnboundedSender<C2S>,
    messages: &mut Vec<Message>,
    id: &Uuid,
) {
    render_chat_header(ui, other_id);
    //ui.label(format!("{}", id));    //destinatario chat.
    ui.separator();

    let total_height = ui.available_height();
    let input_height = 40.0; // spazio per casella + bottone
    let messages_height = total_height - input_height - 4.0; // 4 px margine

    egui::ScrollArea::vertical()
        .max_height(messages_height)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            render_messages(ui, other_id, messages);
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
            println!("Messaggio inviato: {} a: {}", input_message, other_id);

            messages.push(Message {
                id_msg: "2000".to_string(),
                id_from: *id,
                id_to: *other_id,
                text: input_message.to_string(),
                timestamp: Utc::now(),
            });

            //utilizzo il sender preso nel clientHandler per inviare il messaggio al server
            sender
                .send(C2S::Dm {
                    to: (*other_id),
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

fn chat_bubble(
    ui: &mut egui::Ui,
    text: &str,
    timestamp: &chrono::DateTime<chrono::Utc>,
    mine: bool,
) {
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
        ui.horizontal_centered(|ui| {
            //QUESTO SERVE PER AVERE IL TIMESTAMP SEMPRE ALLINEATO ALLA BUBBLE
            ui.label(
                egui::RichText::new(timestamp.to_string())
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
            
            Box::new(app.lock().unwrap().clone())}),
    )
}
