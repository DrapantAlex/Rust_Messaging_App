use sqlx::{FromRow, Row};
use uuid::Uuid;
use std::collections::HashSet;
use sqlx::sqlite::SqliteRow;

use super::DbPool;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Groups {
    pub id_group: Uuid,
    pub id_client: Uuid,
}
// api per i gruppi
//creare gruppo
pub async fn create_group(
    pool: &DbPool,
    id_group: Uuid,
    nome_gruppo: &String
)-> Result<(),sqlx::Error>{
    let _ = sqlx::query(
        "
        INSERT INTO groups (id_group, name_group) VALUES (?,?)
        "
    ).bind(id_group.to_string())
    .bind(nome_gruppo)
    .execute(pool)
    .await?;
    Ok(())
}

// creare associazione client-gruppo 
pub async fn add_members_group(
    pool:&DbPool,
    members: HashSet<Uuid>,
    id_group: Uuid
)-> Result<(),sqlx::Error>{
    if !members.is_empty() {
        // Costruisce l'istruzione SQL dinamica: INSERT INTO groups (...) VALUES (?, ?), (?, ?), ...
        let mut query_string = format!("INSERT INTO members_group (id_group, id_client) VALUES ");
        
        // La variabile ? sarà sempre id_group. I placeholder ?, ?, ... saranno gli id_client.
        for _ in 0..members.len() {
            // Aggiunge la coppia di placeholder (id_group, id_client)
            query_string.push_str(&format!("(?, ?), "));
        }

        // Rimuove l'ultima virgola e spazio (", ") dalla stringa
        query_string.pop(); 
        query_string.pop(); 

        // Inizializza la query e binda il primo parametro (group_id)
        let mut query = sqlx::query(&query_string);

        // Binda tutti gli id_client rimanenti
        for member_id in members {
            query = query
                        .bind(id_group.to_string())
                        .bind(member_id.to_string());
        }

        // Esegui la query massiva
        query.execute(pool).await?;
    }

    return Ok(()) 
}

// lista di gruppi di un utente
pub async fn get_all_group_by_id(
    pool: &DbPool,
    id_client: Uuid
)-> Result<Vec<Uuid>,sqlx::Error>{
    let group_ids: Vec<Uuid> = sqlx::query(
    "
        SELECT id_group
        FROM members_group
        WHERE id_client = ?
        GROUP BY id_group
        "
    )
    .bind(id_client.to_string())
    .try_map(|row: SqliteRow| {
        // prendo la string dalla riga (TEXT = String)
        let group_str: String = row.try_get("id_group")?;

        // converto in Uuid 
        let uuid_group = Uuid::parse_str(&group_str).unwrap_or_default();

        // creo oggetto (invece che usare query_as::<_,Messages> perchè non fa il parsing da solo) 
        Ok(uuid_group)
    }).fetch_all(pool)
    .await?;
    return Ok(group_ids);
}

// prendere tutti gli id dei client partendo dall'id gruppo 
pub async fn get_all_client_by_idgroup(
    pool: &DbPool,
    id_group: Uuid
)-> Result<Vec<Uuid>,sqlx::Error>{
    let result: Vec<Uuid> = sqlx::query(
        "
            SELECT id_client 
            FROM members_group
            WHERE id_group = ?
        ")
        .bind(id_group.to_string())
        .try_map(|row: SqliteRow| {
        // prendo la string dalla riga (TEXT = String)
        let client_str: String = row.try_get("id_client")?;

        // converto in Uuid 
        let uuid_client = Uuid::parse_str(&client_str).unwrap_or_default();

        // creo oggetto (invece che usare query_as::<_,Messages> perchè non fa il parsing da solo) 
        Ok(uuid_client)
        }).fetch_all(pool)
        .await?;
    return Ok(result);
    
}

// abbandonare un group (forse) -> eliminare dal db la corrispondenza
pub async fn leave_group(
    pool: &DbPool,
    id_client: Uuid,
    id_group: Uuid
)->Result<(),sqlx::Error>{
    let _ = sqlx::query(
        "
            DELETE FROM members_group WHERE id_client = ? AND id_group = ?
        "
    ).bind(id_client.to_string())
    .bind(id_group.to_string())
    .execute(pool)
    .await?;
    return Ok(())

}

// tutti i gruppi registrati del db (solo il numero LEN) -> nel caso tenessimo 
pub async fn _total_number_groups(
    pool: &DbPool,
)->Result<i32,sqlx::Error>{
    let tot_number_groups:i32 = sqlx::query_scalar(
        "
        SELECT COUNT(DISTINCT id_group)
        FROM groups
        "
    ).fetch_one(pool)
    .await?;
    return Ok(tot_number_groups);
}

pub async fn get_group_name_by_id(
    pool: &DbPool,
    id_group: Uuid,
) -> Result<String, sqlx::Error> {
    let name: String = sqlx::query_scalar(
        r#"
            SELECT name_group
            FROM groups
            WHERE id_group = ?
        "#
    )
    .bind(id_group.to_string())
    .fetch_one(pool)
    .await?;  // se non trova nulla -> RowNotFound

    Ok(name)
}