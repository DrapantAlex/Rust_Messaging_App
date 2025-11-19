use sqlx::{FromRow, Row};
use std::collections::HashSet;

use super::DbPool;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Groups {
    pub id_group: i32,
    pub id_client: i32,
}
// api per i gruppi

// creare gruppo 
pub async fn create_group(
    pool:&DbPool,
    members: HashSet<i32> //considerando che l'id del creatore sia già presente
)-> Result<(),sqlx::Error>{
    if members.is_empty() {
        return Ok(());
    }
    // idea-> inserisco il primo per prendere id group e gli altri avranno lo stesso
    let mut vec_members: Vec<i32> = members.into_iter().collect(); //trasformo hashset in vec (piu comodo)
    let creator_id = vec_members.remove(0); //rimuovo il primo per inserirlo e prendere l'indice

    let record = sqlx::query(
        "INSERT INTO groups (id_client) VALUES (?) RETURNING id_group"
    ).bind(creator_id)
    .fetch_one(pool)
    .await?;

    //prendo il group id da quello appena aggiunto
    let id_group: i32 = record.get("id_group");

    if !vec_members.is_empty() {
        // Costruisce l'istruzione SQL dinamica: INSERT INTO groups (...) VALUES (?, ?), (?, ?), ...
        let mut query_string = format!("INSERT INTO groups (id_group, id_client) VALUES ");
        
        // La variabile ? sarà sempre id_group. I placeholder ?, ?, ... saranno gli id_client.
        for _ in 0..vec_members.len() {
            // Aggiunge la coppia di placeholder (id_group, id_client)
            query_string.push_str(&format!("(?, ?), "));
        }

        // Rimuove l'ultima virgola e spazio (", ") dalla stringa
        query_string.pop(); 
        query_string.pop(); 

        // Inizializza la query e binda il primo parametro (group_id)
        let mut query = sqlx::query(&query_string);

        // Binda tutti gli id_client rimanenti
        for member_id in vec_members {
            query = query
                        .bind(id_group)
                        .bind(member_id);
        }

        // Esegui la query massiva
        query.execute(pool).await?;
    }

    return Ok(()) 
}

// lista di gruppi di un utente
pub async fn get_all_group_by_id(
    pool: &DbPool,
    id_client: i32
)-> Result<Vec<i32>,sqlx::Error>{
    let group_ids: Vec<i32> = sqlx::query_scalar(
    "
        SELECT id_group
        FROM groups
        WHERE id_client = ?
        GROUP BY id_group
        "
    )
    .bind(id_client)
    .fetch_all(pool)
    .await?;
    return Ok(group_ids);
}

// prendere tutti gli id dei client partendo dall'id gruppo 
pub async fn get_all_client_by_idgroup(
    pool: &DbPool,
    id_group: i32
)-> Result<Vec<i32>,sqlx::Error>{
    let result: Vec<i32> = sqlx::query_scalar(
        "
            SELECT id_client 
            FROM groups
            WHERE id_group = ?
        ").bind(id_group)
        .fetch_all(pool)
        .await?;
    return Ok(result);
    
}

// abbandonare un group (forse) -> eliminare dal db la corrispondenza
pub  async fn leave_group(
    pool: &DbPool,
    id_client: i32,
    id_group: i32
)->Result<(),sqlx::Error>{
    let _ = sqlx::query(
        "
            DELETE FROM groups WHERE id_client = ? AND id_group = ?
        "
    ).bind(id_client)
    .bind(id_group)
    .execute(pool)
    .await?;
    return Ok(())

}

// tutti i gruppi registrati del db (solo il numero LEN) -> nel caso tenessimo 
pub async fn total_number_groups(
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