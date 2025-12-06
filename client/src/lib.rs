use anyhow::Result;
use eframe::egui;
use egui::Color32;
use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use uuid::Uuid;


pub type ClientId = Uuid;
pub type GroupId = Uuid;

/* pub struct CustomGroupMessage {
    pub sender: String,
    pub content: String,
    pub receiver: Uuid,
    pub timestamp: chrono::DateTime<chrono::Local>,
} */

pub struct ClientHandle {
    pub id: Uuid, //SENDER ID
    pub sender: mpsc::UnboundedSender<C2S>,
    pub all_clients: Arc<Mutex<HashSet<String>>>,
}

/* #[derive(Debug, Clone)]
pub struct Group {
    pub id: Uuid,
    pub name: String,
    pub members: HashSet<String>,
} */

pub struct AppState {
    // AUTENTICAZIONE
    pub auth_state: AuthState,
    pub username_input: String,
    pub password_input: String,
    pub login_error: Option<String>,

    //CHAT DIRETTE
    pub connected_users: HashSet<String>,
    pub selected_chat: Option<ChatTarget>, //ChatTarget = Enum per selezionare DM/Gruppo
    //GESTIONE GRUPPI
    pub groups: HashMap<Uuid, protocol::GroupOut>, // ID gruppo / nome gruppo
    //MESSAGGI
    //pub messages: Vec<CustomMessage>,
    pub messages: HashMap<String, Vec<protocol::MessageOut>>,
    pub group_messages: HashMap<Uuid, Vec<protocol::MessageOut>>,
    //GESTIONE UI
    pub input_message: String,
    pub creating_group: bool,
    pub group_selected_users: HashSet<String>,
    pub group_name: String,
    pub group_user_colors: HashMap<GroupId, HashMap<String, Color32>>, // per gestire i colori dei partecipanti a un gruppo
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuthState {
    NotAuthenticated,
    Authenticating,
    Authenticated { user_id: Uuid, username: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatTarget {
    DirectMessage(String),
    Group(Uuid),
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            auth_state: AuthState::NotAuthenticated,
            username_input: String::new(),
            password_input: String::new(),
            login_error: None,
            connected_users: HashSet::new(),
            selected_chat: None,
            input_message: String::new(),
            messages: HashMap::new(),
            group_messages: HashMap::new(),
            creating_group: false,
            group_selected_users: HashSet::new(),
            group_name: String::new(),
            groups: HashMap::new(),
            group_user_colors: HashMap::new(),
        }
    }
}

impl AppState {
    pub fn add_message(&mut self, chat: String, msg: protocol::MessageOut) {
        self.messages
            .entry(chat.clone())
            .or_insert_with(Vec::new)
            .push(msg);
    }

    pub fn add_messages(&mut self, to: String, msgs: Vec<protocol::MessageOut>) {
        for msg in msgs {
            // inserisce o crea il vec per la chiave msg.to e ci fa push del messaggio
            self.messages
                .entry(to.clone())
                .or_insert_with(Vec::new)
                .push(msg);
        }

    }

    pub fn add_group_message(&mut self, group_id: Uuid, msg: protocol::MessageOut) {
        self.group_messages
            .entry(group_id)
            .or_insert_with(Vec::new)
            .push(msg);
    }
    // per gruppo specifico
    pub fn get_user_color_in_group(&mut self, group_id: GroupId, username: &str) -> Color32 {
        let group_colors = self
            .group_user_colors
            .entry(group_id)
            .or_insert_with(HashMap::new);

        // Se l'utente ha già un colore, restituiscilo
        if let Some(&color) = group_colors.get(username) {
            return color;
        }

        // Altrimenti genera un nuovo colore basato sul numero attuale di utenti
        let index = group_colors.len();
        let color = Self::generate_color_by_index(index);
        group_colors.insert(username.to_string(), color);
        color
    }

    // Genera un colore deterministico basato sull'indice
    fn generate_color_by_index(index: usize) -> egui::Color32 {
        // Distribuisci i colori uniformemente sul cerchio cromatico
        let hue = (index as f32 * 137.5) % 360.0; // Golden angle per distribuzione uniforme
        let saturation = 0.45;
        let lightness = 0.65;

        Self::hsl_to_rgb(hue, saturation, lightness)
    }

    // Converti HSL a RGB per colori più piacevoli
    fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Color32 {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = l - c / 2.0;

        let (r, g, b) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        Color32::from_rgb(
            ((r + m) * 255.0) as u8,
            ((g + m) * 255.0) as u8,
            ((b + m) * 255.0) as u8,
        )
    }
}

pub async fn connect(
    addr: &str,
    app_state: Arc<std::sync::Mutex<AppState>>,
    ctx: egui::Context
) -> Result<ClientHandle> {
    let url = format!("ws://{}", addr);
    let (ws_stream, _resp) = connect_async(url).await?;
    println!("Connesso al server");

    let (mut write, mut read) = ws_stream.split();

    // canale per inviare messaggi al writer
    let (tx, mut rx) = mpsc::unbounded_channel::<C2S>();

    // lista utenti connessi
    let all_clients: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
    let client_list_for_read = Arc::clone(&all_clients);

    // writer task
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let txt = serde_json::to_string(&msg).unwrap();
            if write.send(Message::Text(txt)).await.is_err() {
                break;
            }
        }
    });

    // prima ricevo il mio ID
    let my_id = loop {
        match read.next().await {
            Some(Ok(Message::Text(txt))) => {
                if let Ok(S2C::Welcome { id }) = serde_json::from_str(&txt) {
                    //println!("Connesso come {id}");
                    break id;
                } else {
                    println!("<- {txt}");
                }
            }
            Some(Ok(_)) => continue,
            Some(Err(e)) => return Err(e.into()),
            None => return Err(anyhow::anyhow!("Connessione chiusa subito")),
        }
    };

    // reader task
    tokio::spawn(async move {
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(txt)) => {
                    let mut repaint_needed = false;
                    match serde_json::from_str::<S2C>(&txt) {
                        Ok(S2C::Dm {
                            from,
                            text,
                            timestamp,
                        }) => {
                           // println!("[DM da {from}]: {text}");
                            let mut app_unlocked = app_state.lock().unwrap();
                            // Estrai l'username dall'auth_state
                            let receiver_username = match &app_unlocked.auth_state {
                                AuthState::Authenticated { username, .. } => username.clone(),
                                _ => {
                                    // Se non autenticato, non dovrebbe ricevere messaggi, ma gestiamo il caso
                                    eprintln!("Ricevuto messaggio ma utente non autenticato");
                                    return; // o continua, a seconda della logica
                                }
                            };
                            app_unlocked.add_message(
                                from.clone(),
                                protocol::MessageOut {
                                    from: from,
                                    text: text,
                                    timestamp: timestamp,
                                    to: receiver_username,
                                },
                            );
                            repaint_needed = true;
                        }
                        Ok(S2C::GroupMsg {
                            from,
                            group,
                            text,
                            timestamp,
                        }) => {
                            //("[GRUPPO {group}] {from}: {text}");
                            let mut app = app_state.lock().unwrap();
                            app.group_messages
                                .entry(group)
                                .or_insert_with(Vec::new)
                                .push(protocol::MessageOut {
                                    from: from,
                                    text: text,
                                    // to per i gruppi è inutile
                                    to: String::new(),
                                    timestamp: timestamp,
                                });
                                repaint_needed = true;
                        }
                        Ok(S2C::UserLeft { group, user }) => {
                            //println!("{} ha lasciato il gruppo! {:?}", user, group);

                            let mut app = app_state.lock().unwrap();

                            // Rimuovi l'utente dai membri del gruppo
                            if let Some(group_data) = app.groups.get_mut(&group) {
                                group_data.members.remove(&user);

                                // Opzionale: Se il gruppo è vuoto, rimuovilo completamente
                                if group_data.members.is_empty() {
                                    app.groups.remove(&group);

                                    // Se era il gruppo selezionato, deselezionalo
                                    if app.selected_chat == Some(ChatTarget::Group(group)) {
                                        app.selected_chat = None;
                                    }
                                }
                            }
                            repaint_needed = true;
                        }
                        Ok(S2C::Sys { text }) => println!("[SYS] {text}"),
                        Ok(S2C::Err { text }) => eprintln!("[ERR] {text}"),
                        Ok(S2C::Welcome { .. }) => { /* già gestito */ }
                        Ok(S2C::UpdateLstClient { list }) => {
                            //println!("Ecco la lista:{:?}", list);
                            let mut clients = client_list_for_read.lock().unwrap();
                            *clients = list;
                            //println!("Lista aggiornata: {:?}", clients);
                            repaint_needed = true;
                        }
                        Ok(S2C::GroupCreated { id, name, members }) => {
                           //println!("GRUPPO CREATO: {}", name);
                            let mut app = app_state.lock().unwrap();
                            //aggiungo gruppo alla lista di gruppi
                            app.groups
                                .insert(id, protocol::GroupOut { id, name, members });
                            // Seleziono automaticamente il nuovo gruppo -> solo per il creatore, infatti per la join no
                            app.selected_chat = Some(ChatTarget::Group(id));
                            repaint_needed = true;
                        }
                        Ok(S2C::Join { id, name, members }) => {
                            //println!("JOIN: nuovo gruppo {}", name);
                            let mut app = app_state.lock().unwrap();
                            //aggiungo gruppo alla lista di gruppi
                            app.groups
                                .insert(id, protocol::GroupOut { id, name, members });
                            repaint_needed = true;
                        }
                        Ok(S2C::LoginSuccess { user_id, username }) => {
                            let mut app = app_state.lock().unwrap();
                            app.auth_state = AuthState::Authenticated { user_id, username };
                            app.password_input.clear(); // Pulisci la password per sicurezza
                            repaint_needed = true;
                        }
                        Ok(S2C::LoginFailed { reason }) => {
                            let mut app = app_state.lock().unwrap();
                            app.auth_state = AuthState::NotAuthenticated;
                            app.login_error = Some(reason);
                            repaint_needed = true;
                        }
                        Ok(S2C::SendChatMessages { to, messages }) => {
                            //println!("RICEVUTA SENDCHATMESSAGES: {} {:?}", to, messages);
                            let mut app = app_state.lock().unwrap();
                            app.add_messages(to.clone(), messages.clone());
                            repaint_needed = true;
                        }
                        Ok(S2C::SendGroupMessages { group, messages }) => {
                            let mut app = app_state.lock().unwrap();
                            // Inserisci direttamente i MessageOut nella HashMap
                            app.group_messages.insert(group, messages);
                            repaint_needed = true;
                        }
                        Ok(S2C::SendUserGroups { groups }) => {
                            let mut app = app_state.lock().unwrap();
                            for group in groups {
                                app.groups.insert(group.id, group);
                            }
                            repaint_needed = true;
                        }
                        Err(e) => println!("<< {txt} (non-JSON: {e})"), 
                    }
                    if repaint_needed {
                            ctx.request_repaint();
                        }
                }
                Ok(_) => {}
                Err(e) => {
                    eprintln!("Errore lettura: {e}");
                    break;
                }
            }
        }
    });

    Ok(ClientHandle {
        id: my_id,
        sender: tx,
        all_clients,
    })
}
