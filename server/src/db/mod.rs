//coordinatore, apre il db 

pub mod messages; // Rende disponibili le funzioni di messages.rs
pub mod clients;  // Rende disponibili le funzioni di clients.rs
pub mod groups;   // Rende disponibili le funzioni di groups.rs

// ... (la logica initialize_db_pool e migrate va qui)

use sqlx::{SqlitePool, Executor};
use std::path::Path;

pub type DbPool = SqlitePool;

pub async fn initialize_db_pool(db_url: &str) -> Result<DbPool, sqlx::Error> {
    // Crea il file DB se non esiste
    if !Path::new(db_url).exists() {
        if let Err(e) = std::fs::File::create(db_url) {
            eprintln!("Errore creazione file DB: {}", e);
        }
    }

    // Connessione e creazione del Pool
    let pool = SqlitePool::connect(db_url).await?;

    // siccome ho uno schema statico, non serve usare la funzione migrate()
    
    Ok(pool)
}
