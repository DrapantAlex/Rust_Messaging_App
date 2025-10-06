use std::sync::Arc;
use tokio::sync::Mutex; // Nessun blocco del runtime, alte prestazioni in concorrenza.
// evito di usare std::sync::Mutex perchè siccome abbiamo molti thread, ci puo essere un possibile deadlock
// client/src/main.rs
use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use uuid::Uuid;
use hw_monitoring::CpuMonitor;

mod api;
use api::ClientState;

pub type ClientId = Uuid;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let (ws_stream, _resp) = connect_async("ws://127.0.0.1:9001").await?;
    println!("Connesso al server");

    // start monitoring the CPU
    let cpu_monitor = CpuMonitor::new("client");
    tokio::spawn(async move {
        cpu_monitor.start_monitoring().await;
    });

    let (mut write, mut read) = ws_stream.split();

    // canale per inviare messaggi al writer
    let (tx, mut rx) = mpsc::unbounded_channel::<C2S>();

    // inizializzazione dello stato
    let client_state = Arc::new(Mutex::new(ClientState::new()));

    // passaggio delle referenze ai task (usando il metodo getter)
    let client_list_for_read = Arc::clone(&client_state);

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
                        Ok(S2C::UpdateLstClient {list: set}) =>{
                            let mut client_list = client_list_for_read.lock().await;
                            client_list.update_client_list(set);
                            println!("{:?}",client_list.get_client_ids());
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
