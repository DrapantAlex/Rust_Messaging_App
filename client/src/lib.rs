use std::{collections::HashSet, sync::Arc};
use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use uuid::Uuid;
use anyhow::Result;

pub type ClientId = Uuid;


///////////// SPIEGAZIONE FILE /////////////////
////////////////////////////////////////////////
/// UNA LIBRERIA CHE RACCOGLIE TUTTE LE FUNZIONI UTILIZZATE DAL CLIENT.
/// Connect(addr) che racchiude le funzioni di lettura/scrittura e assegnazione ID da parte del server
/// ^^^^^^^^^^^^^ -> da chiamare dentro un tokio::spawn
//////////////////////////////////////////////// 



#[derive(Clone)]
pub struct ClientHandle {
    pub id: ClientId,
    pub sender: mpsc::UnboundedSender<C2S>,
    pub all_clients: Arc<Mutex<HashSet<ClientId>>>,
}

pub async fn connect(addr: &str) -> Result<ClientHandle> {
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

    // reader task
    tokio::spawn(async move {
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(txt)) => {
                    match serde_json::from_str::<S2C>(&txt) {
                        Ok(S2C::Dm { from, text }) =>
                            println!("[DM da {from}]: {text}"),
                        Ok(S2C::GroupMsg { from, group, text }) =>
                            println!("[#{group} {from}]: {text}"),
                        Ok(S2C::Sys { text }) =>
                            println!("[SYS] {text}"),
                        Ok(S2C::Err { text }) =>
                            eprintln!("[ERR] {text}"),
                        Ok(S2C::Welcome { .. }) => { /* già gestito */ }
                        Ok(S2C::UpdateLstClient { list: vec }) => {
                            let mut clients = client_list_for_read.lock().await;
                            *clients = vec;
                            println!("Lista aggiornata: {:?}", clients);
                        }
                        Err(e) => println!("<< {txt} (non-JSON: {e})"),
                    }
                }
                Ok(_) => {}
                Err(e) => { eprintln!("Errore lettura: {e}"); break; }
            }
        }
    });

    Ok(ClientHandle {
        id: my_id,
        sender: tx,
        all_clients,
    })
}