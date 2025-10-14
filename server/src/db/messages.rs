use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Messages {
    pub id_text: i32,
    pub id_from: Uuid,
    pub id_to: Uuid,
    pub text: String,
    pub timestamp: String
}

// api per messages