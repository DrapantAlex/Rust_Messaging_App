use futures_util::{SinkExt, StreamExt};
use tungstenite::Message;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio_tungstenite::accept_async;

use uuid::Uuid; // libreria per generare id 
// è necessario utilizzare una libreria ??? o si può semplicemente utilizzare un counter ?? U01,U02 etc ??

type Tx = mpsc::UnboundedSender<String>;
type Rx = mpsc::UnboundedReceiver<String>;

#[tokio::main]
async fn main() {
    let addr = "127.0.0.1:9001";
    let listener = TcpListener::bind(&addr).await.unwrap();
    println!("Server WebSocket in ascolto su {}", addr);

    // clients hashMap: <Id,Sender>
    let clients: Arc<Mutex<HashMap<Uuid, UnboundedSender<_>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    /*listener.accept() -> il server si mette in ascolto passivamente sulla porta addr e attende una richiesta. Se la richiesta è accettata, 
                           gli viene restituito un TcpStream*/
    while let Ok((stream, _)) = listener.accept().await {
        let peer_clients: Arc<Mutex<HashMap<Uuid, UnboundedSender<_>>>> = Arc::clone(&clients);

        // CREAZIONE THREAD PER UNA NUOVA CONNESSIONE
        tokio::spawn(async move {
            /*accept_async(stream) -> esegue l'handshake lato server e restituisce un WebSocketStream. Non lo eseguo al di fuori del ciclo per 
                                      creare canali dedicati ad ogni client*/
            let ws_stream = accept_async(stream).await.unwrap();

            //Generazione casuale dell'id associato al client
            let id = Uuid::new_v4();
            println!("Nuova connessione con {} ", id);

            let (mut ws_write, mut ws_read) = ws_stream.split();
            
            //Invio del nuovo ID al client
            ws_write
                .send(Message::Text(id.to_string()))
                .await
                .expect("Errore di invio ID");

            // Canale unbounded per inviare messaggi al client
            let (tx, mut rx): (Tx, Rx) = mpsc::unbounded_channel();

            // Aggiungi client (id, trasmettitore canale) alla lista
            peer_clients.lock().await.insert(id, tx);

            // Task che invia i messaggi dal server al client una volta ricevuto il messaggio broadcast (ws_write(...))
            let mut write_task = tokio::spawn(async move {
                //Attesa lato server per la recezione del messaggio dal canale e invio al client
                while let Some(msg) = rx.recv().await {
                    if ws_write.send(msg.into()).await.is_err() {
                        break;
                    }
                }
            });

            // Task che riceve i messaggi dal client (ws_read) e fa broadcast (client.send(...))
            let peer_clients_read = Arc::clone(&peer_clients);
            let mut read_task = tokio::spawn(async move {
                //Attende la recezione di un messaggio e se in formato testuale lo invia a tutti gli altri client
                while let Some(msg) = ws_read.next().await {
                    let msg = match msg {
                        Ok(m) if m.is_text() => m.into_text().unwrap(),
                        Ok(_) => continue,
                        Err(_) => break,
                    };

                    println!("Messaggio ricevuto: {}", msg);

                    // Broadcast a tutti i client
                    let mut locked = peer_clients_read.lock().await;
                    //Manda tramite i trasmettitori dei canali creati in precedenza e memorizzati nella mappa il messaggio (client -> tx)
                    locked.retain(|_, client| client.send(msg.clone()).is_ok());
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
