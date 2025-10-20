use std::sync::Arc;
use tokio::{net::TcpListener, sync::{Mutex, watch}};
use futures_util::{StreamExt, SinkExt};
use tokio_tungstenite::{accept_async, tungstenite::Message};
use std::error::Error;

use crate::server::ServerState;
use protocol_gui_server::{Stats, AdminEvent};

#[derive(Clone)]
pub struct AdminHub {
    state: Arc<Mutex<ServerState>>,
    tx: watch::Sender<Stats>,
}

impl AdminHub {
    pub fn new(state: Arc<Mutex<ServerState>>) -> Self {
        //watch: "canale" a capacità 1 a più Receiver che non consumano il dato 
        let (tx, _rx) = watch::channel(Stats::default()); 
        Self { state, tx }
    }

    pub fn sender(&self) -> watch::Sender<Stats> { self.tx.clone() }

    pub async fn snapshot(&self) -> Stats {
        let mut st = self.state.lock().await;
        let users_online   = st.clients_ref().len() as u64;
        let groups_created = st.groups_ref().len() as u64;
        let active_groups  = st.groups_ref().values().filter(|m| !m.is_empty()).count() as u64;

        // TODO: sostituisci con il numero reale se lo tracci altrove nel db
        let users_registered = users_online;

        Stats { users_online, users_registered, groups_created, active_groups }
    }

    // Ricalcola e pubblica le stats (notifica la GUI)
    pub async fn publish(&self) {
        let snap = self.snapshot().await;
        let _ = self.tx.send(snap); //Pubblico lo snapshot nella watch
    }

    // Avvia il listener WS per la GUI admin (es. "127.0.0.1:9002").
    pub async fn spawn_ws(self: Arc<Self>, addr: &str) -> Result<(), Box<dyn Error>> {
        let listener = TcpListener::bind(addr).await?;
        println!("Admin WS in ascolto su {addr}");

        loop {
            let (stream, _) = listener.accept().await?;
            let hub = self.clone();

            tokio::spawn(async move {
                if let Ok(ws_stream) = accept_async(stream).await {
                    let (mut ws_write, mut ws_read) = ws_stream.split();

                    // invia snapshot iniziale
                    let snap = hub.snapshot().await; 
                    let payload = serde_json::to_string(&AdminEvent::Snapshot(snap))
                        .expect("serialize snapshot");
                    if ws_write.send(Message::Text(payload)).await.is_err() {
                        return; 
                    }

                    // subscribe agli aggiornamenti
                    let mut sub = hub.tx.subscribe(); //Creo un Receiver associato alla watch

                    loop {
                        tokio::select! { // Attesa in parallelo di cambiamenti nelle stats oppure di un messaggio della GUI sullo stream
                            Ok(_) = sub.changed() => { //Cambia il valore contenuto nella watch -> invia l'aggiornamento alla GUI
                                let now = sub.borrow().clone(); // Leggi il valore dalla watch
                                let ev = AdminEvent::StatsUpdated(now);
                                if ws_write.send(Message::Text(serde_json::to_string(&ev).unwrap())).await.is_err() {
                                    break;
                                }
                            }
                            msg = ws_read.next() => {
                                if msg.is_none() { break; } // chiuso lato GUI
                            }
                        }
                    }
                }
            });
        }
    }
}
