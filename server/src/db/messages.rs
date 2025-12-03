use sqlx::{FromRow, Row};
use uuid::Uuid;
use super::DbPool;
use sqlx::sqlite::SqliteRow;


use protocol::Message;
use chrono::DateTime;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct DbMessage {
    pub id_text: i32,
    pub id_from: Uuid,
    pub id_client_to: Option<Uuid>,
    pub id_group: Option<Uuid>,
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
            to: db.id_client_to.unwrap_or(Uuid::nil()),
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
    id_client_from: Uuid, // Deve essere i32 per INTEGER
    id_client_to: Uuid    // Deve essere i32 per INTEGER
) -> Result<Vec<protocol::Message>, sqlx::Error> {
        //println!("le variabili in ordine  [{}], [{}]",id_client_from,id_client_to);

        let messages = sqlx::query(
            "
            SELECT id_text, id_from, id_client_to, text, timestamp
            FROM messages
            WHERE (id_from = ? AND id_client_to = ?)
                    OR
                    (id_from = ? AND id_client_to = ?)
            ORDER BY timestamp ASC
            ")
        .bind(id_client_from.to_string())
        .bind(id_client_to.to_string())
        .bind(id_client_to.to_string())
        .bind(id_client_from.to_string())
        .try_map(|row: SqliteRow| {
        // prendo la string dalla riga (TEXT = String)
        let from_str: String = row.try_get("id_from")?;
        let to_str: String = row.try_get("id_client_to")?;

        // converto in Uuid per avere lo stesso tipo di Messages
        let uuid_from = Uuid::parse_str(&from_str).unwrap_or_default(); 
        let uuid_to = Uuid::parse_str(&to_str).unwrap_or_default();

        // creo oggetto (invece che usare query_as::<_,Messages> perchè non fa il parsing da solo) 
        Ok(DbMessage {
            id_text: row.try_get("id_text")?,
            id_from: uuid_from,       
            id_client_to: Some(uuid_to),   
            id_group: None,
            text: row.try_get("text")?,
            timestamp: row.try_get("timestamp")?,
        })
    }).fetch_all(pool)
    .await?;
    Ok(messages.into_iter().map(protocol::Message::from).collect()) 
}

// aggiungere al database il messaggio (id_client_to puo essere anche un gruppo)
pub async fn save_message(
    pool: &DbPool,
    id_client_from: Uuid,
    id_client_to: Option<Uuid>,
    id_group: Option<Uuid>,
    text: String,
    timestamp: DateTime<chrono::Local>
)-> Result<(), sqlx::Error>{
    let timestamp_string = timestamp.to_rfc3339();
    let _ = sqlx::query(
        "INSERT INTO messages (id_from, id_client_to, id_group, text, timestamp)
         VALUES (?, ?, ?, ?, ?)"
    ).bind(id_client_from.to_string())
    .bind(id_client_to.map(|id| id.to_string()))
    .bind(id_group.map(|id| id.to_string()))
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
    id_group: Uuid 
)-> Result<Vec<Message>,sqlx::Error>{
    let messages = sqlx::query(
        "
            SELECT id_text, id_from, id_client_to, id_group, text, timestamp
            FROM messages 
            WHERE id_client_to = ? OR id_group = ?
            ORDER BY timestamp ASC
            "
            )
        .bind(id_group.to_string())
        .bind(id_group.to_string())
        .try_map(|row: SqliteRow| {
        // prendo la string dalla riga (TEXT = String)
        let from_str: String = row.try_get("id_from")?;
        let group_str: String = row.try_get("id_group")?;

        // converto in Uuid per avere lo stesso tipo di Messages
        let uuid_from = Uuid::parse_str(&from_str).unwrap_or_default(); 
        let uuid_group = Uuid::parse_str(&group_str).unwrap_or_default();

        // creo oggetto (invece che usare query_as::<_,Messages> perchè non fa il parsing da solo) 
        Ok(DbMessage {
            id_text: row.try_get("id_text")?,
            id_from: uuid_from,       
            id_client_to: None,   
            id_group: Some(uuid_group),
            text: row.try_get("text")?,
            timestamp: row.try_get("timestamp")?,
            })
        })
        .fetch_all(pool) 
        .await?;

    Ok(messages.into_iter().map(protocol::Message::from).collect()) 
}
