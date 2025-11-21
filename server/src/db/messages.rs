use sqlx::FromRow;
use uuid::Uuid;
use super::DbPool;
use protocol::Message;
use chrono::DateTime;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct DbMessage {
    pub id_text: i32,
    pub id_from: Uuid,
    pub id_client_to: Uuid,
    pub text: String,
    pub timestamp: String
}

impl From<DbMessage> for protocol::Message {
    fn from(db: DbMessage) -> Self {
         let timestamp = DateTime::parse_from_rfc3339(&db.timestamp)
            .expect("timestamp nel DB non valido")
            .with_timezone(&chrono::Local);

        protocol::Message {
            id_text: db.id_text,
            from: db.id_from,
            to: db.id_client_to,
            text: db.text,
            timestamp,
        }
    }
}

// api per messages
//query -> it returns generic Row objects that you have to parse manually
// query_as -> allows SQLx to automatically map the database columns to your Messages struct fields

//execute(pool): Returns Result<SqliteQueryResult>, which contains metadata (rows affected).
//fetch_all(pool): Returns Result<Vec<T>>, which contains the actual rows from the database.

// prendere mex dati due id client

pub async fn get_mess_from_ids(
    pool: &DbPool,
    id_client_from: i32, // Deve essere i32 per INTEGER
    id_client_to: i32    // Deve essere i32 per INTEGER
) -> Result<Vec<protocol::Message>, sqlx::Error> {
    let messages = sqlx::query_as::<_,DbMessage>(
        "
        SELECT id_text, id_from, id_client_to, text, timestamp
        FROM messages
        WHERE (id_from = ? AND id_client_to = ?)
                OR
                (id_from = ? AND id_client_to = ?)
        ORDER BY timestamp ASC
        ")
    .bind(id_client_from)
    .bind(id_client_to)
    .bind(id_client_to)
    .bind(id_client_from)
    .fetch_all(pool)
    .await?;
    Ok(messages.into_iter().map(protocol::Message::from).collect()) 
}

// aggiungere al database il messaggio (id_client_to puo essere anche un gruppo)
pub async fn save_message(
    pool: &DbPool,
    id_client_from: i32,
    id_client_to: i32,
    text: String,
    timestamp: DateTime<chrono::Local>
)-> Result<(), sqlx::Error>{
    let timestamp_string = timestamp.to_rfc3339();
    let _ = sqlx::query(
        "INSERT INTO messages (id_from, id_client_to, text, timestamp)
         VALUES (?, ?, ?, ?)"
    ).bind(id_client_from)
    .bind(id_client_to)
    .bind(text)
    .bind(timestamp_string)
    .execute(pool) 
    .await?;

    // execute() gestisce già gli errori, quindi se arriviamo qui, l'operazione è successa.
    // Restituiamo Ok(()) per indicare successo (il numero di righe affette è in 'result.rows_affected()')
    Ok(())
    
}

// prendere tutti i messaggi di un gruppo 
pub async fn get_all_mess_of_group(
    pool: &DbPool,
    id_client_to: i32 //sarà id_group
)-> Result<Vec<Message>,sqlx::Error>{
    let messages = sqlx::query_as::<_, DbMessage>(
        "
            SELECT id_text, id_from, id_client_to, text, timestamp
            FROM messages 
            WHERE id_client_to = ? OR id_from = ?
            ORDER BY timestamp ASC
            "
            )
        .bind(id_client_to)
        .bind(id_client_to)
        .fetch_all(pool) 
        .await?;

    Ok(messages.into_iter().map(protocol::Message::from).collect()) 
}
