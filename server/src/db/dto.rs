use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Message {
    pub id_text: Uuid,
    pub id_from: Uuid,
    pub id_to: Uuid,
    pub text: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

// ... e qui sotto andranno le funzioni come save_message() e get_messages_for_chat()
