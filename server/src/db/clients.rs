use sqlx::FromRow;
use uuid::Uuid;
use crate::db::DbPool;

#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct Clients {
    pub id_client: Uuid,
    pub nome_utente: String,
    pub password: String,
    pub salt: String,
}

// ===================================================================
// API per clients - quello che viene chiamato da main.rs/ServerState
// ===================================================================


/// Lista di tutti i client (non quelli connessi, tutti)
pub async fn get_all_clients(pool: &DbPool) -> Result<Vec<Clients>, sqlx::Error> {
    sqlx::query_as::<_, Clients>(
        "SELECT id_client, nome_utente, password, salt FROM Clients"
    )
    .fetch_all(pool)
    .await
}

// aggiungere nuovo client 
/// Registra un nuovo client (gestisce hashing della password chiaamndo helper)
pub async fn register_client(
    pool: &DbPool,
    nome_utente: String,
    password: String,  // password in chiaro dal client
) -> Result<Clients, String> {
    // 1. Validazione
    if nome_utente.len() < 3 {
        return Err("Username troppo corto".into());
    }
    
    // 2. Controllo se esiste già
    if username_exists(pool, &nome_utente).await.map_err(|e| e.to_string())? {
        return Err("Username già esistente".into());
    }
    
    // 3. Genera salt
    let salt = _generate_salt();
    
    // 4. Hash password
    let password_hash = _hash_password(&password, &salt);
    
    // 5. Inserisci nel DB
    _insert_client(pool, nome_utente, password_hash, salt)
        .await
        .map_err(|e| e.to_string())
}

/// Autentica un client (verifica username e password)
pub async fn authenticate_client(
    pool: &DbPool,
    nome_utente: String,
    password: String,  // password in chiaro dal client
) -> Result<Clients, String> {
    //  Trova client nel DB
    let client = get_client_by_username(pool, &nome_utente)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Username non trovato")?;
    
    // 2. Verifica password
    let computed_hash = _hash_password(&password, &client.salt);
    if computed_hash != client.password {
        return Err("Password errata".into());
    }
    
    // 3. Autenticazione riuscita
    Ok(client)
}

/// Trova client per username
pub async fn get_client_by_username(
    pool: &DbPool,
    nome_utente: &str
) -> Result<Option<Clients>, sqlx::Error> {
    sqlx::query_as::<_, Clients>(
        "SELECT id_client, nome_utente, password, salt FROM Clients WHERE nome_utente = ?"
    )
    .bind(nome_utente)
    .fetch_optional(pool)
    .await
}


/// eliminare un client
pub async fn delete_client(pool: &DbPool, id_client: i32) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM Clients WHERE id_client = ?")
        .bind(id_client)
        .execute(pool)
        .await?;
    Ok(())
}

/// tutti gli utenti registrati (LEN, solo numero)
/// Lista di tutti i client registrati
pub async fn count_clients(pool: &DbPool) -> Result<i32, sqlx::Error> {
    let (count,): (i32,) = sqlx::query_as("SELECT COUNT(*) FROM Clients")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Verifica se username esiste
pub async fn username_exists(pool: &DbPool, nome_utente: &str) -> Result<bool, sqlx::Error> {
    let (count,): (i32,) = sqlx::query_as(
        "SELECT COUNT(*) FROM Clients WHERE nome_utente = ?"
    )
    .bind(nome_utente)
    .fetch_one(pool)
    .await?;
    Ok(count > 0)
}

// ============================================================
// PRIVATE HELPERS - funzioni interne, non esportate
// ============================================================

/// Inserisce client nel DB (low-level, assume password già hashata)
async fn _insert_client(
    pool: &DbPool,
    nome_utente: String,
    password_hash: String,
    salt: String
) -> Result<Clients, sqlx::Error> {
    let new_id = Uuid::new_v4();  // Generate new UUID
    
    sqlx::query(
        "INSERT INTO Clients (id_client, nome_utente, password, salt) VALUES (?, ?, ?, ?)"
    )
    .bind(new_id.to_string())  // Convert Uuid → TEXT
    .bind(&nome_utente)
    .bind(&password_hash)
    .bind(&salt)
    .execute(pool)
    .await?;
    
    Ok(Clients {
        id_client: new_id,  // Return the Uuid
        nome_utente,
        password: password_hash,
        salt,
    })
}

/// Genera salt casuale
fn _generate_salt() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let mut salt = [0u8; 16];
    rng.fill(&mut salt);
    //let salt = rng.gen::<[u8; 16]>();
    hex::encode(salt)
}

/// Hash password con salt
fn _hash_password(password: &str, salt: &str) -> String {
    use sha2::{Sha256, Digest};
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    hex::encode(hasher.finalize())
}