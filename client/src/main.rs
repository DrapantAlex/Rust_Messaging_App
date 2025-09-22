use tokio_tungstenite::connect_async;
use futures_util::{StreamExt, SinkExt};
use tokio::time::{sleep, Duration};

#[tokio::main]
async fn main() {
    let url = url::Url::parse("ws://127.0.0.1:9001").unwrap();
    let (ws_stream, _) = connect_async(url).await.expect("Connessione fallita");
    println!("Connesso al server");

    let (mut write, mut read) = ws_stream.split();

    // Task invio messaggi periodici
    tokio::spawn(async move {
        let mut count = 0;
        loop {
            let msg = format!("Ciao dal client! #{}", count);
            write.send(msg.into()).await.unwrap();
            count += 1;
            sleep(Duration::from_secs(3)).await;
        }
    });

    // Task ricezione messaggi
    while let Some(msg) = read.next().await {
        println!("Messaggio broadcast: {:?}", msg.unwrap());
    }
}
