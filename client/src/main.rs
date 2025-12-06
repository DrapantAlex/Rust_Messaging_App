use chrono;
use client::*; // importa da lib.rs
use eframe::egui::{self, Id, Margin, TopBottomPanel};
use egui::{Align, Button, Color32, Frame, RichText, TextEdit, Vec2, Window};
use protocol::ClientToServer as C2S;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use uuid::Uuid;

use std::env; // to obtain the address from cli

struct Ruggine {
    state: Arc<Mutex<AppState>>,
    client_handle: Arc<Mutex<Option<ClientHandle>>>,
    #[allow(dead_code)]
    runtime: tokio::runtime::Handle,
}

impl Ruggine {
    fn new(cc: &eframe::CreationContext<'_>, runtime: tokio::runtime::Handle) -> Self {
        let state = Arc::new(Mutex::new(AppState::default()));
        let client_handle = Arc::new(Mutex::new(None));

        let state_clone = Arc::clone(&state);
        let handle_clone = Arc::clone(&client_handle);

        // CLONO IL CONTESTO DA PASSARE AL THREAD DI RETE
        let ctx_clone = cc.egui_ctx.clone();

        let args: Vec<String> = env::args().collect();
        let default_addr = "127.0.0.1:3001".to_string();

        let server_addr = if args.len() > 1 {
            args[1].clone()
        } else {
            println!("Nessun IP specificato, uso default.");
            default_addr.clone()
        };

        println!("Tentativo di connessione a: {}", server_addr.clone());

        runtime.spawn(async move {
            match connect(&server_addr, state_clone, ctx_clone).await {
                Ok(handle) => {
                    println!("Connesso con successso!");
                    *handle_clone.lock().unwrap() = Some(handle)
                }
                Err(e) => eprintln!("ERRORE CONNESSIONE {}", e),
            }
        });
        Self {
            state,
            client_handle,
            runtime,
        }
    }
}

impl eframe::App for Ruggine {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // aggiorna la lista di utenti connessi (solo se autenticato)
        if let Ok(handle_guard) = self.client_handle.try_lock() {
            if let Some(client) = handle_guard.as_ref() {
                if let Ok(clients) = client.all_clients.try_lock() {
                    let mut state = self.state.lock().unwrap();
                    state.connected_users = clients.clone();
                }
            }
        }

        let mut state = self.state.lock().unwrap();
        let client_guard = self.client_handle.lock().unwrap();

        // Controlla lo stato di autenticazione
        match &state.auth_state {
            AuthState::NotAuthenticated | AuthState::Authenticating => {
                // Mostra solo la schermata di login
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_login_screen(ui, &mut *state, client_guard.as_ref());
                });
            }
            AuthState::Authenticated { .. } => {
                // Mostra l'interfaccia normale della chat

                // Pannello laterale
                egui::SidePanel::left("side_panel").show(ctx, |ui| {
                    render_side_panel(ui, &mut *state, client_guard.as_ref());
                });

                // Pannello centrale
                egui::CentralPanel::default().show(ctx, |ui| {
                    if let Some(client) = client_guard.as_ref() {
                        render_central_panel(ui, &mut *state, client);
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.add_space(100.0);
                            ui.label("Connessione in corso.");
                        });
                    }
                });
            }
        }
        // commentato per diminuire l'utilizzo di CPU
        //ctx.request_repaint();
    }
}

// Funzione per il pannello sinistro (Nome app + tuo id + lista chat)
fn render_side_panel(
    ui: &mut egui::Ui, //UI
    state: &mut AppState,
    client: Option<&ClientHandle>,
) {
    ui.heading(RichText::new("Ruggine").strong().size(32.0));
    ui.separator();

    let my_username = match &state.auth_state {
        AuthState::Authenticated { username, .. } => username,
        _ => return, // Non autenticato, esci
    };

    // Sezione Messaggi Diretti
    ui.heading(egui::RichText::new("Chat Dirette").strong().size(20.0));
    egui::ScrollArea::vertical()
        .id_source("dm_scroll")
        .max_height(200.0)
        .show(ui, |ui| {
            // Estrai l'username corrente dall'auth_state di AppState
            if let AuthState::Authenticated {
                username: my_username,
                ..
            } = &state.auth_state
            {
                for username in &state.connected_users {
                    // Non mostrare me stesso nella lista
                    if username != my_username {
                        let is_selected = state.selected_chat
                            == Some(ChatTarget::DirectMessage(username.clone()));

                        let mut button = Button::new(egui::RichText::new(username).size(16.0))
                            .min_size(Vec2::new(ui.available_width(), 50.0))
                            .fill(Color32::WHITE);

                        if is_selected {
                            button = button
                                .stroke(egui::Stroke::new(2.0, Color32::from_rgb(5, 94, 237)));
                        }

                        if ui.add(button).clicked() {
                            if let Some(client) = client {
                                // Controllo se i messaggi per questa chat sono già nella cache
                                let chat_exists = state.messages.contains_key(&username.clone());
                                if !chat_exists {
                                    // Non ci sono messaggi in cache -> richiedo al server
                                    let _ = client.sender.send(C2S::GetChatMessages {
                                        to: username.clone(),
                                    });
                                }

                                // Imposto comunque la chat selezionata
                                state.selected_chat =
                                    Some(ChatTarget::DirectMessage(username.clone()));
                            }
                        }
                    }
                }
            }
        });

    ui.add_space(10.0);
    ui.separator();

    // Sezione Gruppi
    ui.heading(egui::RichText::new("Gruppi").strong().size(18.0));
    egui::ScrollArea::vertical()
        .id_source("groups_scroll")
        .max_height(200.0)
        .show(ui, |ui| {
            for (group_id, group) in &state.groups {
                let is_selected = state.selected_chat == Some(ChatTarget::Group(*group_id));

                let mut button =
                    Button::new(egui::RichText::new(format!("{}", group.name)).size(16.0))
                        .min_size(Vec2::new(ui.available_width(), 50.0))
                        .fill(Color32::from_gray(240));

                if is_selected {
                    button = button.stroke(egui::Stroke::new(2.0, Color32::from_rgb(5, 94, 237)));
                }

                if ui.add(button).clicked() {
                    if let Some(client) = client {
                        // Controllo se i messaggi per questo gruppo sono già nella cache
                        let group_messages_exist = state.group_messages.contains_key(group_id);

                        if !group_messages_exist {
                            // Non ci sono messaggi in cache -> richiedo al server
                            let _ = client
                                .sender
                                .send(C2S::GetGroupMessages { group: *group_id });
                        }

                        // Imposto comunque il gruppo selezionato
                        state.selected_chat = Some(ChatTarget::Group(*group_id));
                    }
                }
            }
        });

    ui.add_space(10.0);

    // Riquadro fisso in basso (esempio con un bottone o qualsiasi widget)
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        if let Some(_) = client {
            egui::Frame::none()
                .stroke(egui::Stroke::new(2.0, egui::Color32::from_rgb(5, 94, 237))) // bordo
                .rounding(egui::Rounding::same(6.0)) // angoli arrotondati
                .inner_margin(egui::Margin::symmetric(8.0, 15.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(format!("Ciao, {} ", my_username)).size(16.0));
                });

            let button_new_group = egui::Button::new(
                RichText::new("Nuovo Gruppo".to_string())
                    .size(18.0)
                    .color(Color32::WHITE),
            )
            .min_size(egui::Vec2::new(ui.available_width(), 25.0))
            .fill(Color32::from_rgb(5, 94, 237));

            if ui.add(button_new_group).clicked() {
                state.creating_group = true;
                state.group_selected_users.clear();
            }
        }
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
                    let my_username = match &state.auth_state {
                        AuthState::Authenticated { username, .. } => username,
                        _ => {
                            ui.label("Errore: non autenticato");
                            return;
                        }
                    };
                    if let Some(client) = client {
                        for username in &state.connected_users {
                            if username != my_username {
                                let mut selected = state.group_selected_users.contains(username);
                                if ui.checkbox(&mut selected, username.to_string()).clicked() {
                                    if selected {
                                        state.group_selected_users.insert(username.clone());
                                    } else {
                                        state.group_selected_users.remove(username);
                                    }
                                }
                            }
                        }

                        ui.horizontal(|ui| {
                            if ui.button("Crea gruppo").clicked() {
                                /* println!(
                                    "Creazione gruppo con utenti: {:?}",
                                    state.group_selected_users
                                ); */
                                let _ = client.sender.send(C2S::CreateGroup {
                                    id_creator: client.id,
                                    name: state.group_name.clone(),
                                    members: state.group_selected_users.clone(),
                                });
                                state.creating_group = false;
                                state.group_name.clear();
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
fn render_central_panel(ui: &mut egui::Ui, state: &mut AppState, client: &ClientHandle) {
    match state.selected_chat.clone() {
        Some(ChatTarget::DirectMessage(username)) => {
            render_dm_chat(ui, &username, state, client);
        }
        Some(ChatTarget::Group(group_id)) => {
            render_group_chat(ui, &group_id, state, client);
        }
        None => {
            ui.vertical_centered(|ui| {
                ui.add_space(100.0);
                ui.heading("Nessuna chat selezionata");
            });
        }
    }
}

// cosa mostrare quando viene selezionata la chat (destinatario, messaggi vecchi, casella invio)
fn render_dm_chat(
    ui: &mut egui::Ui,
    other_username: &String, //ID of the DESTINATARIO
    state: &mut AppState,
    client: &ClientHandle,
) {
    render_chat_header(ui, &other_username.clone());
    //ui.label(format!("{}", id));    //destinatario chat.
    ui.separator();

    // Estrai l'username una volta sola all'inizio
    let my_username = match &state.auth_state {
        AuthState::Authenticated { username, .. } => username,
        _ => {
            ui.label("Errore: non autenticato");
            return;
        }
    };

    let total_height = ui.available_height();
    let input_height = 80.0; // spazio per casella + bottone
    let messages_height = total_height - input_height - 4.0; // 4 px margine

    egui::ScrollArea::vertical()
        .max_height(messages_height)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            render_messages(ui, other_username, &state.messages, my_username);
        });

    ui.add_space(4.0);

    // Pannello fisso in basso per la casella di testo
    TopBottomPanel::bottom("input_panel").show_inside(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let total_width = ui.available_width();
            let button_width = 80.0;
            let text_width = total_width - button_width - 8.0;

            let text_edit_id = egui::Id::new("message_input"); // di base inutile, serve solo per dare un id al textedit e rimettere il focus dopo aver premuto il tasto invio

            let text_edit = TextEdit::multiline(&mut state.input_message)
                .hint_text("Scrivi un messaggio...")
                .desired_width(text_width)
                .desired_rows(2)
                .id(text_edit_id);

            let response = ui.add_sized(Vec2::new(text_width, 30.0), text_edit);

            if ui
                .add_sized(Vec2::new(button_width, 30.0), Button::new("Invia"))
                .clicked()
                && !state.input_message.trim().is_empty()
            {
                invia_messaggio(state, client, other_username, text_edit_id, ui);
            }

            //////////////////// INVIO CON ENTER (ma non con SHIFT+ENTER)
            let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let shift_held = ui.input(|i| i.modifiers.shift);
            // usiamo response.has_focus() per evitare invii da altre parti
            if enter_pressed && !shift_held && response.has_focus() {
                // prima rimuoviamo eventuali newline finali che l'editor ha inserito
                while state.input_message.ends_with('\n') || state.input_message.ends_with('\r') {
                    state.input_message.pop();
                }

                if !state.input_message.trim().is_empty() {
                    invia_messaggio(state, client, other_username, text_edit_id, ui);
                }

                // opzionale: se vuoi cancellare il campo dopo invio
                // state.input_text.clear();

                // riposiziona il focus nella TextEdit (utile per continuare a scrivere)
                ui.memory_mut(|m| m.request_focus(response.id));
            }
            ///////////////////
        });
    });
}

fn render_group_chat(
    ui: &mut egui::Ui,
    group_id: &Uuid,
    state: &mut AppState,
    client: &ClientHandle,
) {
    let empty_set: HashSet<String> = HashSet::new();

    let (group_name, members) = state
        .groups
        .get(group_id)
        .map(|g| (g.name.clone(), &g.members))
        .unwrap_or_else(|| ("Gruppo sconosciuto".to_string(), &empty_set));

    let action = render_groupchat_header(ui, &group_id.to_string(), &group_name, members);

    if let Some(group_uuid) = action {
        let msg = C2S::Leave { group: group_uuid };

        if let Err(e) = client.sender.send(msg) {
            eprintln!("Errore nell'invio del comando al network thread: {:?}", e);
        }

        // Opzionale: Pulisci la selezione corrente nella UI
        state.selected_chat = None;
        state.groups.remove(group_id);
    }

    ui.separator();

    let total_height = ui.available_height();
    let input_height = 40.0;
    let messages_height = total_height - input_height - 4.0;

    // Messaggi
    egui::ScrollArea::vertical()
        .max_height(messages_height)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let my_username = match &state.auth_state {
                AuthState::Authenticated { username, .. } => username.clone(),
                _ => return, // Non autenticato, esci
            };

            // PRIMA: Calcola i colori (questo può richiedere un borrow mutabile)
            let user_colors: HashMap<String, Color32> =
                if let Some(group_messages) = state.group_messages.get(group_id) {
                    group_messages
                        .iter()
                        .map(|msg| msg.from.clone())
                        .collect::<std::collections::HashSet<_>>()
                        .into_iter()
                        .map(|sender_username| {
                            let username = sender_username.clone().to_string();
                            let color = state.get_user_color_in_group(*group_id, &username);
                            (sender_username, color)
                        })
                        .collect()
                } else {
                    HashMap::new()
                };

            // DOPO: Ottieni i messaggi e visualizzali
            if let Some(group_messages) = state.group_messages.get(group_id) {
                let mut prev_msg_sender = String::new();

                for msg in group_messages {
                    let is_me = msg.from == my_username;

                    ui.horizontal(|ui| {
                        if is_me {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                chat_bubble(ui, &msg.text, &msg.timestamp, true);
                            });
                        } else {
                            ui.vertical(|ui| {
                                if msg.from != prev_msg_sender {
                                    ui.label(
                                        RichText::new(format!("{}", msg.from))
                                            .size(12.0)
                                            .color(Color32::GRAY),
                                    );
                                }
                                ui.horizontal(|ui| {
                                    let color = user_colors
                                        .get(&msg.from)
                                        .copied()
                                        .unwrap_or(Color32::GRAY);
                                    chat_bubble_colored(ui, &msg.text, &msg.timestamp, color);
                                });
                            });
                        }
                    });
                    ui.add_space(3.0);
                    prev_msg_sender = msg.from.clone();
                }
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Nessun messaggio ancora")
                            .size(14.0)
                            .color(Color32::GRAY),
                    );
                });
            }
        });
    ui.add_space(4.0);

    // Input
    TopBottomPanel::bottom("input_panel").show_inside(ui, |ui| {
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let total_width = ui.available_width();
            let button_width = 80.0;
            let text_width = total_width - button_width - 8.0;

            let my_username = match &state.auth_state {
                AuthState::Authenticated { username, .. } => username,
                _ => return, // Non autenticato, esci
            };

            let text_edit_id = egui::Id::new("group_message_input");
            let text_edit = egui::TextEdit::singleline(&mut state.input_message)
                .hint_text("Scrivi un messaggio al gruppo...")
                .id(text_edit_id);

            let text_response = ui.add_sized(Vec2::new(text_width, 30.0), text_edit);
            let button_clicked = ui
                .add_sized(Vec2::new(button_width, 30.0), Button::new("Invia"))
                .clicked();

            let enter_pressed =
                text_response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            if (button_clicked || enter_pressed) && !state.input_message.is_empty() {
                // Invia messaggio al gruppo

                // COMMENTATA PERCHè IL MESSAGGIO VIENE AGGIUNTO QUANDO VIENE RICEVUTO, DATO CHE IL SERVER INOLTRA A TUTTI
                state.add_group_message(
                    *group_id,
                    protocol::MessageOut {
                        from: my_username.clone(),
                        //inutile il to
                        to: String::new(),
                        text: state.input_message.clone(),
                        timestamp: chrono::Local::now(),
                    },
                );

                let _ = client.sender.send(C2S::GroupMsg {
                    group: *group_id,
                    text: state.input_message.clone(),
                    timestamp: chrono::Local::now(),
                });

                state.input_message.clear();
                ui.memory_mut(|mem| mem.request_focus(text_edit_id));
            }
        });
    });
}

fn invia_messaggio(
    state: &mut AppState,
    client: &ClientHandle,
    other_id: &String,
    text_edit_id: Id,
    ui: &mut egui::Ui,
) {
    //println!("Messaggio inviato: {} a: {}", state.input_message, other_id.clone());

    let my_username = match &state.auth_state {
        AuthState::Authenticated { username, .. } => username,
        _ => return, // Non autenticato, esci
    };

    state.add_message(
        other_id.clone(),
        protocol::MessageOut {
            from: my_username.clone(),
            to: other_id.clone(),
            text: state.input_message.clone(),
            timestamp: chrono::Local::now(),
        },
    );

    if let Err(e) = client.sender.send(C2S::Dm {
        to: other_id.clone(),
        text: state.input_message.clone(),
        timestamp: chrono::Local::now(),
    }) {
        eprintln!("Errore nell'invio del messaggio: {e}");
    }

    state.input_message.clear();
    ui.memory_mut(|mem| mem.request_focus(text_edit_id));
}

fn render_chat_header(ui: &mut egui::Ui, id: &String) {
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

// Modifica la firma per restituire un Option<Uuid>
fn render_groupchat_header(
    ui: &mut egui::Ui,
    group_id: &String,
    group_name: &String,
    members: &HashSet<String>,
) -> Option<Uuid> {
    let mut group_to_leave = None;

    Frame::none()
        .fill(Color32::from_rgb(4, 26, 125))
        .inner_margin(Margin::same(8.0))
        .rounding(6.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // Riga principale con titolo e bottone
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(group_name)
                            .color(Color32::WHITE)
                            .size(20.0)
                            .heading(),
                    );

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let btn = Button::new(
                            RichText::new("Lascia Gruppo")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(138, 43, 52));

                        if ui.add(btn).clicked() {
                            if let Ok(uuid) = Uuid::parse_str(group_id) {
                                group_to_leave = Some(uuid);
                            }
                        }
                    });
                });

                // Lista espandibile dei membri
                egui::CollapsingHeader::new(
                    RichText::new(format!("👥 {} membri", members.len()))
                        .color(Color32::from_gray(200))
                        .size(12.0),
                )
                .default_open(false)
                .show(ui, |ui| {
                    for member in members {
                        ui.label(RichText::new(format!("• {}", member)).color(Color32::WHITE));
                    }
                });
            });
        });

    group_to_leave
}
fn render_messages(
    ui: &mut egui::Ui,
    chat_id: &String,
    messages: &HashMap<String, Vec<protocol::MessageOut>>,
    my_id: &String,
) {
    // Per le chat dirette con l'utente specificato
    let dm_messages: &Vec<protocol::MessageOut> = match messages.get(chat_id) {
        Some(msgs) => msgs,
        None => {
            // Nessun messaggio per questa chat
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Nessun messaggio ancora")
                        .size(14.0)
                        .color(Color32::GRAY),
                );
            });
            return;
        }
    };

    // Ordina per timestamp per mostrare i messaggi in ordine cronologico
    let mut sorted_messages: Vec<_> = dm_messages.iter().collect();
    sorted_messages.sort_by_key(|msg| msg.timestamp);

    // Mostra i messaggi
    for msg in sorted_messages {
        let is_me = msg.from == *my_id;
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
    timestamp: &chrono::DateTime<chrono::Local>,
    mine: bool,
) {
    let bg = if mine {
        Color32::from_rgb(5, 94, 237) // blu chiaro
    } else {
        Color32::from_rgb(227, 227, 227) // azzurrino chiaro
    };

    let text_color = if mine { Color32::WHITE } else { Color32::BLACK };

    let max_width = ui.available_width() * 0.7;

    let response = Frame::none()
        .fill(bg)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
        .show(ui, |ui| {
            ui.set_max_width(max_width);
            // DEVO SCRIVERE COSì PER AVERE LA BUBBLE DI DIMENSIONE MAX FISSA
            ui.add(
                egui::Label::new(egui::RichText::new(text).color(text_color).size(14.0)).wrap(true),
            );
        })
        .response; // response serve per fare l'hover

    if response.hovered() {
        ui.horizontal_centered(|ui| {
            //QUESTO SERVE PER AVERE IL TIMESTAMP SEMPRE ALLINEATO ALLA BUBBLE
            ui.label(
                egui::RichText::new(timestamp.format("%H:%M").to_string())
                    .color(Color32::GRAY)
                    .size(11.0),
            );
        });
    }
}

fn chat_bubble_colored(
    ui: &mut egui::Ui,
    text: &str,
    timestamp: &chrono::DateTime<chrono::Local>,
    color: egui::Color32,
) {
    let bg = color;

    let text_color = Color32::BLACK;

    let max_width = ui.available_width() * 0.7;

    let response = Frame::none()
        .fill(bg)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
        .show(ui, |ui| {
            ui.set_max_width(max_width);
            // DEVO SCRIVERE COSì PER AVERE LA BUBBLE DI DIMENSIONE MAX FISSA
            ui.add(
                egui::Label::new(egui::RichText::new(text).color(text_color).size(14.0)).wrap(true),
            );
        })
        .response; // response serve per fare l'hover

    if response.hovered() {
        ui.horizontal_centered(|ui| {
            //QUESTO SERVE PER AVERE IL TIMESTAMP SEMPRE ALLINEATO ALLA BUBBLE
            ui.label(
                egui::RichText::new(timestamp.format("%H:%M").to_string())
                    .color(Color32::GRAY)
                    .size(11.0),
            );
        });
    }
}

fn render_login_screen(ui: &mut egui::Ui, state: &mut AppState, client: Option<&ClientHandle>) {
    ui.vertical_centered(|ui| {
        ui.add_space(50.0);

        ui.heading("Login");
        ui.add_space(30.0);

        // Username input
        ui.horizontal(|ui| {
            let available_width = ui.available_width();
            let field_width = 300.0; // Larghezza desiderata per il campo
            let spacing = (available_width - field_width) / 2.0;

            ui.add_space(spacing.max(0.0));

            ui.label("Username:");
            ui.add_space(10.0);
            let _username_response = ui.add_sized(
                egui::vec2(200.0, 20.0),
                egui::TextEdit::singleline(&mut state.username_input),
            );

            /* // Focus automatico sul campo username
            if state.auth_state == AuthState::NotAuthenticated && state.username_input.is_empty() {
                username_response.request_focus();
            } */
        });

        ui.add_space(10.0);

        // Password input
        ui.horizontal(|ui| {
            let available_width = ui.available_width();
            let field_width = 300.0;
            let spacing = (available_width - field_width) / 2.0;

            ui.add_space(spacing.max(0.0));

            ui.label("Password:");
            ui.add_space(10.0);
            let password_response = ui.add_sized(
                egui::vec2(200.0, 20.0),
                egui::TextEdit::singleline(&mut state.password_input).password(true),
            );

            // tasto Enter per fare login
            if let Some(client) = client {
                if password_response.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !state.username_input.is_empty()
                    && !state.password_input.is_empty()
                {
                    state.auth_state = AuthState::Authenticating;
                    state.login_error = None;
                    let _ = client.sender.send(C2S::Login {
                        username: state.username_input.clone(),
                        password: state.password_input.clone(),
                    });
                }
            }
        });

        ui.add_space(20.0);

        // Mostra errori se presenti
        if let Some(error) = &state.login_error {
            ui.colored_label(egui::Color32::RED, format!("{}", error));
            ui.add_space(10.0);
        }

        // Login button
        let login_enabled = !state.username_input.is_empty()
            && !state.password_input.is_empty()
            && state.auth_state != AuthState::Authenticating
            && client.is_some();

        if ui
            .add_enabled(
                login_enabled,
                egui::Button::new("Accedi").min_size(egui::vec2(100.0, 30.0)),
            )
            .clicked()
        {
            if let Some(client) = client {
                state.auth_state = AuthState::Authenticating;
                state.login_error = None;

                let _ = client.sender.send(C2S::Login {
                    username: state.username_input.clone(),
                    password: state.password_input.clone(),
                });
            }
        }

        // Mostra loading se sta autenticando
        ui.horizontal(|ui| {
            let available_width = ui.available_width();
            let field_width = 300.0; // Larghezza desiderata per il campo
            let spacing = (available_width - field_width) / 2.0;

            ui.add_space(spacing.max(0.0));
            if state.auth_state == AuthState::Authenticating {
                ui.add_space(15.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Autenticazione in corso...");
                });
            }
        });

        // Mostra messaggio se il client non è ancora connesso
        if client.is_none() {
            ui.add_space(15.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Connessione al server in corso...");
            });
        }
    });
}

fn main() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let handle = rt.handle().clone();

    // start cpu monitoring on a separate task
    let monitor = hw_monitoring::CpuMonitor::new("client");
    handle.spawn(async move {
        monitor.start_monitoring().await;
    });

    let native_options = eframe::NativeOptions::default();
    println!(
        r#"    ____                    _          
   / __ \__  ______ _____ _(_)___  ___ 
  / /_/ / / / / __ `/ __ `/ / __ \/ _ \
 / _, _/ /_/ / /_/ / /_/ / / / / /  __/
/_/ |_|\__,_/\__, /\__, /_/_/ /_/\___/ 
            /____//____/               "#
    );
    println!();

    let _ = eframe::run_native(
        "Ruggine",
        native_options,
        Box::new(move |cc| {
            // Forza la modalità light
            cc.egui_ctx.set_visuals(egui::Visuals::light());

            Box::new(Ruggine::new(cc, handle)) as Box<dyn eframe::App>
        }),
    );
}
