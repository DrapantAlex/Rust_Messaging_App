use anyhow::Result;
use eframe::egui;
use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use uuid::Uuid;

pub type ClientId = Uuid;

#[derive(Clone, Debug)]
pub struct CustomMessage {
    pub sender: Uuid,
    pub content: String,
    pub receiver: Uuid,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

pub struct ClientHandle {
    pub id: Uuid,
    pub sender: mpsc::UnboundedSender<C2S>,
    pub all_clients: Arc<Mutex<HashSet<Uuid>>>,
}

pub struct AppState {
    pub client: Option<ClientHandle>,
    pub connected_users: HashSet<Uuid>,
    pub selected_chat: Option<Uuid>,
    pub input_message: String,
    pub messages: Vec<CustomMessage>,
    pub creating_group: bool,
    pub group_selected_users: HashSet<Uuid>,
    pub group_name: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            client: None,
            connected_users: HashSet::new(),
            selected_chat: None,
            input_message: String::new(),
            messages: Vec::new(),
            creating_group: false,
            group_selected_users: HashSet::new(),
            group_name: String::new(),
        }
    }
}

impl AppState {
    pub fn add_message(&mut self, msg: CustomMessage) {
        self.messages.push(msg);
    }
}

pub async fn connect(addr: &str, app_state: Arc<std::sync::Mutex<AppState>>) -> Result<ClientHandle> {
    let (ws_stream, _resp) = connect_async(addr).await?;
    println!("Connesso al server");

    let (mut write, mut read) = ws_stream.split();

    // canale per inviare messaggi al writer
    let (tx, mut rx) = mpsc::unbounded_channel::<C2S>();

    // lista utenti connessi
    let all_clients: Arc<Mutex<HashSet<ClientId>>> = Arc::new(Mutex::new(HashSet::new()));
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
                    println!("Connesso come {id}");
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

    let my_id_for_reader = my_id; 
    // reader task
    tokio::spawn(async move {
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(txt)) => {
                    match serde_json::from_str::<S2C>(&txt) {
                        Ok(S2C::Dm { from, text }) => {
                            println!("[DM da {from}]: {text}");
                            let mut app_unlocked = app_state.lock().unwrap();
                            app_unlocked.add_message(CustomMessage{
                                sender:from,
                                content: text,
                                timestamp:chrono::Utc::now(),
                                receiver: my_id_for_reader
                            });
                            println!("Reader thread MyApp ptr: {:p}", &*app_unlocked);
                        }
                        Ok(S2C::GroupMsg { from, group, text }) => {
                            println!("[#{group} {from}]: {text}")
                        }
                        Ok(S2C::Sys { text }) => println!("[SYS] {text}"),
                        Ok(S2C::Err { text }) => eprintln!("[ERR] {text}"),
                        Ok(S2C::Welcome { .. }) => { /* già gestito */ }
                        Ok(S2C::UpdateLstClient { list }) => {
                            let mut clients = client_list_for_read.lock().unwrap();
                            *clients = list.into_iter().collect();
                            println!("Lista aggiornata: {:?}", clients);
                        }
                        _ => continue, // TODO: aggiungere GroupCreated
                        Err(e) => println!("<< {txt} (non-JSON: {e})"),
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

