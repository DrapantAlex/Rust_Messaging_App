use tokio_tungstenite::{connect_async, tungstenite::Message};
use futures_util::{StreamExt, SinkExt};
use tokio::time::{sleep, Duration};
use uuid::Uuid; // libreria per generare id 


#[tokio::main]
async fn main() {
    let url = url::Url::parse("ws://127.0.0.1:9001").unwrap();
    
    /*connect_async(url) -> Il client apre un socket TCP verso la porta indicata e avvia il protocollo WebSocket. Se l'handshake ha successo
                            gli viene restituito un WebSocketStream che gli consente di comunicare con il server*/ 
    let (ws_stream, _) = connect_async(url).await.expect("Connessione fallita");
    println!("Connesso al server");

    let (mut write, mut read) = ws_stream.split();

    let id_msg = read.next().await.expect("Nessun messaggio ricevuto").expect("Errore WebSocket");

    let client_id = match id_msg {
        Message::Text(txt) => Uuid::parse_str(&txt).expect("UUID non valido"),
        _ => panic!("Formato messaggio inaspettato"),
    };

    println!("Id assegnato dal server: {}", client_id);

    // Task invio messaggi periodici
    /* tokio::spawn(async move {
        let mut count = 0;
        loop {
            let msg = format!("Ciao dal client! #{}", count);
            write.send(msg.into()).await.unwrap();
            count += 1;
            sleep(Duration::from_secs(3)).await;
        }
    }); */

    // Task ricezione messaggi
    while let Some(msg) = read.next().await {
        println!("Messaggio broadcast: {:?}", msg.unwrap());
    }
}
