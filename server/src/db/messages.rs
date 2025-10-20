use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Messages {
    pub id_text: i32,
    pub id_from: Uuid,
    pub id_group_to: Uuid,
    pub id_client_to: Uuid,
    pub text: String,
    pub timestamp: String
}

// api per messages

// prendere mex dati due id client
// aggiungere un messaggio diretto o group
// prendere i messaggi dato id gruppo 