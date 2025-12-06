use futures_util::{SinkExt, StreamExt};
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::sync::mpsc;
use tokio_tungstenite::{accept_async, tungstenite::Message};
use uuid::Uuid; // libreria per generare id

mod server;
use server::{ServerState, Tx};

mod db;
use db::DbPool; // Importa il tipo del Pool

type Rx = mpsc::UnboundedReceiver<String>;

use hw_monitoring::CpuMonitor;

////////////////////////////////////////////////////
/// PARTE PER OTTENERE L'INDIRIZZO IP DEL SERVER ///
////////////////////////////////////////////////////
use std::net::UdpSocket;

fn get_local_ip() -> Option<String> {
    // Tenta di connettersi a un IP pubblico (Google DNS).
    // Non invia dati reali, serve solo per vedere quale interfaccia usa l'OS.
    match UdpSocket::bind("0.0.0.0:0") {
        Ok(socket) => match socket.connect("8.8.8.8:80") {
            Ok(_) => match socket.local_addr() {
                Ok(addr) => Some(addr.ip().to_string()),
                Err(_) => None,
            },
            Err(_) => None,
        },
        Err(_) => None,
    }
}

//////////////////////////////////////////////////////

#[tokio::main]
async fn main() {
    // OTTENERE INDIRIZZO IP DEL SERVER //
    println!(
        r#"    ____                    _          
   / __ \__  ______ _____ _(_)___  ___ 
  / /_/ / / / / __ `/ __ `/ / __ \/ _ \
 / _, _/ /_/ / /_/ / /_/ / / / / /  __/
/_/ |_|\__,_/\__, /\__, /_/_/ /_/\___/ 
            /____//____/               "#
    );
    if let Some(ip) = get_local_ip() {
        println!("--------------------------------------------------");
        println!("Il Server è attivo!");
        println!("Per connetterti da un altro PC usa questo comando:");
        println!("cargo run --release -- {}:3001", ip);
        println!("--------------------------------------------------");
    } else {
        println!("Impossibile rilevare l'IP locale automaticamente.");
    }
    ////////////////////////////////////////

    let addr = "0.0.0.0:3001";
    let listener = TcpListener::bind(&addr).await.unwrap();
    //println!("Server WebSocket in ascolto su {}", addr);

    // inizializzo il db
    let db_url = "./src/database1.sqlite";
    let db_pool: DbPool = match db::initialize_db_pool(db_url).await {
        Ok(pool) => {
            println!("Connessione al database {} riuscita.", db_url);
            pool
        }
        Err(e) => {
            eprintln!(
                "Errore critico durante l'inizializzazione del database: {}",
                e
            );
            // Non possiamo avviare il server senza DB
            return;
        }
    };

    // start logging hw monitoring
    let monitor = CpuMonitor::new("server");
    tokio::spawn(async move {
        monitor.start_monitoring().await;
    });

    // clients hashMap: <Id,Sender>
    let state: Arc<Mutex<ServerState>> = Arc::new(Mutex::new(ServerState::new(db_pool)));

    /*listener.accept() -> il server si mette in ascolto passivamente sulla porta addr e attende una richiesta. Se la richiesta è accettata,
    gli viene restituito un TcpStream*/
    while let Ok((stream, addr)) = listener.accept().await {
        println!("Nuova connessione da {}", addr);
        let state_accept = Arc::clone(&state);

        // CREAZIONE THREAD PER UNA NUOVA CONNESSIONE
        tokio::spawn(async move {
            //println!("🟡 Tentativo handshake WebSocket con {}", addr);
            /*accept_async(stream) -> esegue l'handshake lato server e restituisce un WebSocketStream. Non lo eseguo al di fuori del ciclo per
            creare canali dedicati ad ogni client*/
            let ws_stream = match accept_async(stream).await {
                Ok(ws) => {
                    //println!("🟢 Handshake completato con {}", addr);
                    ws
                }
                Err(e) => {
                    eprintln!("Errore durante handshake WebSocket con {}: {}", addr, e);
                    return; // Esce dal task senza crashare il server
                }
            };
            //Generazione casuale dell'id associato al client
            let id = Uuid::new_v4();
            //println!("Nuova connessione stabilita {}-{} ", id, addr);

            let (mut ws_write, mut ws_read) = ws_stream.split();

            // Canale unbounded per inviare messaggi al client
            let (tx, mut rx): (Tx, Rx) = mpsc::unbounded_channel();

            // Registra il client
            {
                let mut st = state_accept.lock().await;
                st.add_client(id, tx.clone());
            }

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
                //println!("Sto per inviare la lista di client");
                st.broadcast_client_list().await;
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
                            let st = state_read.lock().await;
                            let s = format!("JSON non valido: {e}");
                            st.send_error_to(id, s);
                            continue;
                        }
                    };

                    // 2. Delega al modulo server per l'elaborazione.
                    // Tutta la complessità è nascosta dietro questa singola chiamata.
                    server::process_command(Arc::clone(&state_read), id, cmd).await;
                }
                {
                    // cleanup alla chiusura della connessione
                    let mut st = state_read.lock().await;
                    st.remove_client(id);
                    // Invio a tutti i client la lista broadcast aggiornata
                    st.broadcast_client_list().await;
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
