use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Clients {
    pub id_client: i32,
    pub nome_utente: String,
    pub password: String,
    pub salt: String,
}

//api per clients