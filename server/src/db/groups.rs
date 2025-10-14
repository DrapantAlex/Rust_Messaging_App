use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Groups {
    pub id_group: i32,
    pub id_client: i32,
}
// api per i gruppi 