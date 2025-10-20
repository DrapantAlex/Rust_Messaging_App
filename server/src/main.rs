use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio_tungstenite::{accept_async, tungstenite::Message};
use uuid::Uuid; // libreria per generare id
use hw_monitoring::CpuMonitor;

mod server;
use server::{ServerState, ClientId, GroupId, Tx, JoinError};

mod hub;
use hub::AdminHub;

mod db;
use db::DbPool; // Importa il tipo del Pool

type Rx = mpsc::UnboundedReceiver<String>;

#[tokio::main]
async fn main() {
    let addr = "127.0.0.1:9001";
    let listener = TcpListener::bind(&addr).await.unwrap();
    println!("Server WebSocket in ascolto su {}", addr);

    // inizializzo il db
    let db_url = "database1.sqlite";
    let db_pool: DbPool = match db::initialize_db_pool(db_url).await {
        Ok(pool) => {
            println!("Connessione al database {} riuscita.", db_url);
            pool
        }
        Err(e) => {
            eprintln!("Errore critico durante l'inizializzazione del database: {}", e);
            // Non possiamo avviare il server senza DB
            return; 
        }
    };

    // clients hashMap: <Id,Sender>
    let state: Arc<Mutex<ServerState>> = Arc::new(Mutex::new(ServerState::new(db_pool)));

    // Avvia canale con la gui
    let admin = Arc::new(AdminHub::new(state.clone()));
    let admin_ws = admin.clone();
    tokio::spawn(async move {
        // porta dedicata per la GUI admin
        let _ = admin_ws.spawn_ws("127.0.0.1:9002").await;
    });

    // start the monitoring of the CPU
    let cpu_monitor = CpuMonitor::new("server");
    tokio::spawn(async move {
        cpu_monitor.start_monitoring().await;
    });

    /*listener.accept() -> il server si mette in ascolto passivamente sulla porta addr e attende una richiesta. Se la richiesta è accettata,
    gli viene restituito un TcpStream*/
    while let Ok((stream, _)) = listener.accept().await {
        let state_accept = Arc::clone(&state);
        let admin_hub = Arc::clone(&admin);

        // CREAZIONE THREAD PER UNA NUOVA CONNESSIONE
        tokio::spawn(async move {
            /*accept_async(stream) -> esegue l'handshake lato server e restituisce un WebSocketStream. Non lo eseguo al di fuori del ciclo per
            creare canali dedicati ad ogni client*/
            let ws_stream = accept_async(stream).await.unwrap();

            //Generazione casuale dell'id associato al client
            let id = Uuid::new_v4();
            println!("Nuova connessione con {} ", id);

            let (mut ws_write, mut ws_read) = ws_stream.split();

            // Canale unbounded per inviare messaggi al client
            let (tx, mut rx): (Tx, Rx) = mpsc::unbounded_channel();

            // Registra il client
            {
                let mut st = state_accept.lock().await;
                st.add_client(id, tx.clone());
            }
            //Aggiornamento GUI server
            admin_hub.publish().await;

            // Invia Welcome { id } in JSON
            let welcome = S2C::Welcome { id };
            ws_write
                .send(Message::Text(serde_json::to_string(&welcome).unwrap()))
                .await
                .expect("Errore invio Welcome");

            // Invio broadcast la nuova lista a tutti i client, visto che se ne è aggiunto uno nuovo
            let state_broadcast = Arc::clone(&state_accept);
            tokio::spawn(async move {
                let st = state_broadcast.lock().await;
                st.broadcast_client_list();
            });

            // TASK DI SCRITTURA (dal canale interno -> socket del client (S2C)):
            /*Se il canale relativo al client specifico riceve un messaggio lo inoltra al socket del client. */
            let mut write_task = tokio::spawn(async move {
                while let Some(msg) = rx.recv().await {
                    if ws_write.send(Message::Text(msg)).await.is_err() {
                        break;
                    }
                }
            });

            // TASK DI LETTURA (dalla socket -> routing verso destinatari (C2S -> Arriva dal client e fa il routing verso i destinatari)):
            // Attende un messaggio proveniente dal socket del client specifico e lo inoltra al canale relativo al destinatario memorizzato nell'HashMap
            let state_read = Arc::clone(&state_accept);
            let mut read_task = tokio::spawn(async move {
                while let Some(msg) = ws_read.next().await {
                    let txt = match msg {
                        Ok(m) if m.is_text() => m.into_text().unwrap(),
                        Ok(_) => continue,
                        Err(_) => break,
                    };

                    // Parse JSON tipizzato
                    let cmd = match serde_json::from_str::<C2S>(&txt) {
                        Ok(c) => c,
                        Err(e) => {
                            let mut st = state_read.lock().await;
                            st.send_err(id, format!("JSON non valido: {e}"));
                            continue;
                        }
                    };

                    match cmd {
                        C2S::Broadcast { text } => {
                            let payload = serde_json::to_string(&S2C::Sys { text }).unwrap();
                            // raccogli i destinatari e rilascia il lock prima di inviare
                            let targets = {
                                let st = state_read.lock().await;
                                st.clients_ref().values().cloned().collect::<Vec<_>>()
                            };
                            for tx in targets {
                                let _ = tx.send(payload.clone());
                            }
                        }

                        C2S::Dm { to, text } => {
                            let payload =
                                serde_json::to_string(&S2C::Dm { from: id, text }).unwrap();
                            let maybe_tx = {
                                let st = state_read.lock().await;
                                st.clients_ref().get(&to).cloned()
                            };
                            if let Some(tx) = maybe_tx {
                                let _ = tx.send(payload);
                            } else {
                                let mut st = state_read.lock().await;
                                st.send_err(id, format!("Destinatario {to} non trovato"));
                            }
                        }

                        C2S::Join { group } => {
                            let mut st = state_read.lock().await;
                            match st.groups_ref_mut().get_mut(&group) {
                                Some(members) => {
                                    members.insert(id);
                                }
                                None => st.send_err(id, format!("Gruppo {group} inesistente")),
                            }
                        }

                        C2S::Leave { group } => {
                            let mut st = state_read.lock().await;
                            if let Some(members) = st.groups_ref_mut().get_mut(&group) {
                                members.remove(&id);
                            }
                            st.groups_ref_mut().retain(|_, m| !m.is_empty());
                        }

                        C2S::GroupMsg { group, text } => {
                            // Verifica esistenza e membership
                            let (ok, members) = {
                                let mut st = state_read.lock().await;
                                match st.groups_ref().get(&group) {
                                    Some(m) if m.contains(&id) => (true, m.clone()),
                                    _ => (false, HashSet::new()),
                                }
                            };

                            if !ok {
                                let mut st = state_read.lock().await;
                                st.send_err(id, "Gruppo inesistente o non sei membro");
                                continue;
                            }

                            let payload = serde_json::to_string(&S2C::GroupMsg {
                                from: id,
                                group,
                                text,
                            })
                            .unwrap();

                            // Mappa membri -> Tx, poi invia
                            let targets = {
                                let st = state_read.lock().await;
                                members
                                    .iter()
                                    .filter_map(|cid| st.clients_ref().get(cid).cloned())
                                    .collect::<Vec<_>>()
                            };

                            for tx in targets {
                                let _ = tx.send(payload.clone());
                            }
                        }
                        _ => continue
                    }
                }
                {
                    // cleanup alla chiusura della connessione
                    let mut st = state_read.lock().await;
                    st.remove_client(id);
                    // Invio a tutti i client la lista broadcast aggiornata
                    st.broadcast_client_list();
                }
                admin_hub.publish().await;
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
