use std::collections::HashMap;

use crate::db::DbPool;
use sqlx::{FromRow,Row};
use uuid::Uuid;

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
/// 
/// L'HO MODIFICATA PER FARE IL PARSING DA STRING A UUID
pub async fn get_all_clients(pool: &DbPool) -> Result<Vec<Clients>, sqlx::Error> {
    let rows = sqlx::query("SELECT id_client, nome_utente, password, salt FROM Clients")
        .fetch_all(pool)
        .await?;
    
    let mut clients = Vec::new();
    
    for row in rows {
        let id_str: String = row.try_get("id_client")?;
        let nome_utente: String = row.try_get("nome_utente")?;
        let password: String = row.try_get("password")?;
        let salt: String = row.try_get("salt")?;
        
        let uuid = Uuid::parse_str(&id_str).map_err(|e| {
            eprintln!("Errore parsing UUID: {:?}", e);
            sqlx::Error::Decode(Box::new(e))
        })?;
        
        clients.push(Clients {
            id_client: uuid,
            nome_utente,
            password,
            salt,
        });
    }
    
    Ok(clients)
}

// aggiungere nuovo client
/// Registra un nuovo client (gestisce hashing della password chiaamndo helper)
pub async fn register_client(
    pool: &DbPool,
    nome_utente: String,
    password: String, // password in chiaro dal client
) -> Result<Clients, String> {
    // 1. Validazione
    if nome_utente.len() < 3 {
        return Err("Username troppo corto".into());
    }

    //Controllo se esiste già
    if username_exists(pool, &nome_utente)
        .await
        .map_err(|e| e.to_string())?
    {
        return Err("Username già esistente".into());
    }

    // Genera salt
    let salt = _generate_salt();

    // Hash password
    let password_hash = _hash_password(&password, &salt);

    // inserisci nel DB
    _insert_client(pool, nome_utente, password_hash, salt)
        .await
        .map_err(|e| e.to_string())
}

/// Autentica un client (verifica username e password)
pub async fn authenticate_client(
    pool: &DbPool,
    nome_utente: String,
    password: String, // password in chiaro dal client
) -> Result<Clients, String> {
    println!("Entrato in authenticate_client");
    //  Trova client nel DB
    let client = get_client_by_username(pool, &nome_utente)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Username non trovato")?;

    println!("Client trovato: {:?}", client.nome_utente);

    println!("Salt dal DB: {}", client.salt);
    println!("Password inserita: {}", password);

    // 2. Verifica password
    let computed_hash = _hash_password(&password, &client.salt); 
    println!("Hash calcolato:  {}", computed_hash);
    println!("Hash nel DB:     {}", client.password);
    println!("Match: {}", computed_hash == client.password);
    if computed_hash != client.password {
        return Err("Password errata".into());
    }

   println!("Autenticazione riuscita!");

    // 3. Autenticazione riuscita
    Ok(client)
}

/// Trova client per username
pub async fn get_client_by_username(
    pool: &DbPool,
    nome_utente: &str
) -> Result<Option<Clients>, sqlx::Error> {
    
    println!("1. Entrato in get_client_by_username");
    
    let row = sqlx::query(
        "SELECT id_client, nome_utente, password, salt FROM clients WHERE nome_utente = ?"
    )
    .bind(nome_utente)
    .fetch_optional(pool)
    .await?;
    
    println!("2. Query completata, row.is_some() = {}", row.is_some());
    
    match row {
        Some(r) => {
            println!("3. Deserializzazione in corso...");
            
            let id_str: String = r.try_get("id_client")?;
            println!("   - id_client: {}", id_str);
            
            let nome_utente_db: String = r.try_get("nome_utente")?;
            println!("   - nome_utente: {}", nome_utente_db);
            
            let password_db: String = r.try_get("password")?;
            println!("   - password recuperata");
            
            let salt_db: String = r.try_get("salt")?;
            println!("   - salt recuperato");
            
            let uuid = Uuid::parse_str(&id_str).map_err(|e| {
                eprintln!("Errore parsing UUID: {:?}", e);
                sqlx::Error::Decode(Box::new(e))
            })?;
            println!("   - UUID parsato con successo");
            
            let client = Clients {
                id_client: uuid,
                nome_utente: nome_utente_db,
                password: password_db,
                salt: salt_db,
            };
            
            println!("4. Client deserializzato: {:?}", client.nome_utente);
            Ok(Some(client))  // <-- IMPORTANTE: ritorna Some(client) invece di None!
        }
        None => {
            println!("Nessun client trovato nel database");
            Ok(None)
        }
    }
}

/// eliminare un client
pub async fn delete_client(pool: &DbPool, id_client: Uuid) -> Result<(), sqlx::Error> {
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
    let (count,): (i32,) = sqlx::query_as("SELECT COUNT(*) FROM Clients WHERE nome_utente = ?")
        .bind(nome_utente)
        .fetch_one(pool)
        .await?;
    Ok(count > 0)
}

pub async fn get_usernames_for_ids(
    pool: &DbPool,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, String>, sqlx::Error> {
    let mut map = HashMap::new();

    if ids.is_empty() {
        return Ok(map);
    }

    // crea placeholders per la clausola IN: "?, ?, ?"
    let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
    let sql = format!(
        "SELECT id_client, nome_utente FROM clients WHERE id_client IN ({})",
        placeholders
    );

    let mut query = sqlx::query(&sql);
    for id in ids {
        query = query.bind(id.to_string());
    }

    let rows = query.fetch_all(pool).await?;

    for row in rows {
        let id_str: String = row.try_get("id_client")?;
        let nome: String = row.try_get("nome_utente")?;
        if let Ok(uuid) = Uuid::parse_str(&id_str) {
            map.insert(uuid, nome);
        }
    }

    Ok(map)
}


pub async fn get_ids_for_usernames(
    pool: &DbPool,
    usernames: &[String],
) -> Result<HashMap<String, Uuid>, sqlx::Error> {
    let mut map = HashMap::new();

    if usernames.is_empty() {
        return Ok(map);
    }

    // Crea placeholders per la clausola IN: "?, ?, ?"
    let placeholders = usernames.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
    
    // NOTA: Qui cerchiamo per nome_utente
    let sql = format!(
        "SELECT id_client, nome_utente FROM clients WHERE nome_utente IN ({})",
        placeholders
    );

    let mut query = sqlx::query(&sql);
    for name in usernames {
        query = query.bind(name);
    }

    let rows = query.fetch_all(pool).await?;

    for row in rows {
        let id_str: String = row.try_get("id_client")?;
        let nome: String = row.try_get("nome_utente")?;
        
        if let Ok(uuid) = Uuid::parse_str(&id_str) {
            // Mappiamo: Username -> UUID
            map.insert(nome, uuid);
        }
    }

    Ok(map)
}

// ============================================================
// PRIVATE HELPERS - funzioni interne, non esportate
// ============================================================

/// Inserisce client nel DB (low-level, assume password già hashata)
async fn _insert_client(
    pool: &DbPool,
    nome_utente: String,
    password_hash: String,
    salt: String,
) -> Result<Clients, sqlx::Error> {
    let new_id = Uuid::new_v4(); // Generate new UUID

    sqlx::query("INSERT INTO Clients (id_client, nome_utente, password, salt) VALUES (?, ?, ?, ?)")
        .bind(new_id.to_string()) // Convert Uuid → TEXT
        .bind(&nome_utente)
        .bind(&password_hash)
        .bind(&salt)
        .execute(pool)
        .await?;

    Ok(Clients {
        id_client: new_id, // Return the Uuid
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
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    hex::encode(hasher.finalize())
}
