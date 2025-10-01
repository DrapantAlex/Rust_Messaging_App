use std::sync::Arc;
use tokio::sync::Mutex; // Nessun blocco del runtime, alte prestazioni in concorrenza.
// evito di usare std::sync::Mutex perchè siccome abbiamo molti thread, ci puo essere un possibile deadlock
// client/src/main.rs
use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tungstenite::client;
use uuid::Uuid;

pub type ClientId = Uuid;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let (ws_stream, _resp) = connect_async("ws://127.0.0.1:9001").await?;
    println!("Connesso al server");

    let (mut write, mut read) = ws_stream.split();

    // canale per inviare messaggi al writer
    let (tx, mut rx) = mpsc::unbounded_channel::<C2S>();

    // creo la lista di tutti gli utenti connessi
    let mut all_client_id : Arc<Mutex<Vec<ClientId>>> = Arc::new(Mutex::new(Vec::new()));

    // clona l'Arc per il read_task
    let client_list_for_read = Arc::clone(&all_client_id);

    let mut write_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let txt = serde_json::to_string(&msg).unwrap();
            if write.send(Message::Text(txt)).await.is_err() {
                break;
            }
        }
    });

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
            None => return Ok(()),
        }
    };

    let mut read_task = tokio::spawn(async move {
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
                        Ok(S2C::Welcome { .. }) => { /* già gestito sopra */ }
                        Ok(S2C::UpdateLstClient {list: vec}) =>{
                            let client_list = client_list_for_read.lock().await;
                            *client_list = vec;
                        }
                        Err(e) => println!("<< {txt} (non-JSON: {e})"),
                    }
                }
                Ok(_) => {}
                Err(e) => { eprintln!("Errore lettura: {e}"); break; }
            }
        }
    });

    tokio::select! {
        _ = (&mut write_task) => {},
        _ = (&mut read_task) => {},
    }

    println!("Bye ({my_id})");
    Ok(())
}
