use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use futures_util::{StreamExt, SinkExt};
use std::sync::{Arc};
use tokio::sync::Mutex;
use tokio::sync::mpsc;

type Tx = mpsc::UnboundedSender<String>;
type Rx = mpsc::UnboundedReceiver<String>;

#[tokio::main]
async fn main() {
    let addr = "127.0.0.1:9001";
    let listener = TcpListener::bind(&addr).await.unwrap();
    println!("Server WebSocket in ascolto su {}", addr);

    let clients = Arc::new(Mutex::new(Vec::new()));

    while let Ok((stream, _)) = listener.accept().await {
        let peer_clients = Arc::clone(&clients);

        tokio::spawn(async move {
            let ws_stream = accept_async(stream).await.unwrap();
            println!("Nuova connessione");

            let (mut ws_write, mut ws_read) = ws_stream.split();

            // Canale unbounded per inviare messaggi al client
            let (tx, mut rx): (Tx, Rx) = mpsc::unbounded_channel();

            // Aggiungi client alla lista
            peer_clients.lock().await.push(tx);

            // Task che invia i messaggi dal server al client
            let mut write_task = tokio::spawn(async move {
                while let Some(msg) = rx.recv().await {
                    if ws_write.send(msg.into()).await.is_err() {
                        break;
                    }
                }
            });

            // Task che riceve i messaggi dal client e fa broadcast
            let peer_clients_read = Arc::clone(&peer_clients);
            let mut read_task = tokio::spawn(async move {
                while let Some(msg) = ws_read.next().await {
                    let msg = match msg {
                        Ok(m) if m.is_text() => m.into_text().unwrap(),
                        Ok(_) => continue,
                        Err(_) => break,
                    };

                    println!("Messaggio ricevuto: {}", msg);

                    // Broadcast a tutti i client
                    let mut locked = peer_clients_read.lock().await;
                    locked.retain(|client| client.send(msg.clone()).is_ok());
                }
            });

            // Se uno dei due task termina, ferma anche l’altro
            tokio::select! {
                _ = (&mut write_task) => read_task.abort(),
                _ = (&mut read_task) => write_task.abort(),
            }

            println!("Connessione chiusa");
        });
    }
}
