use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Groups {
    pub id_group: i32,
    pub id_client: i32,
}
// api per i gruppi

// creare gruppo 
// lista di tutti i gruppi 
// lista di gruppi di un utente
// prendere tutti gli id dei client partendo dall'id gruppo 
// abbandonare un group (forse)
// tutti i gruppi registrati del db (solo il numero LEN)