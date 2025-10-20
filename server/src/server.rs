use std::collections::{HashMap, HashSet};
use tokio::sync::mpsc;
use uuid::Uuid;
use protocol::{ClientToServer as C2S, ServerToClient as S2C};

pub type DbPool = crate::db::DbPool; // Riferimento al tipo definito in src/db/mod.rs
pub type ClientId = Uuid;
pub type GroupId  = Uuid;
pub type Tx = mpsc::UnboundedSender<String>;

pub struct ServerState { 
    // saranno gli utenti registrati attualmente connessi
    // sono diversi da quelli nel db: nel db TUTTI gli utenti autenticati
    clients: HashMap<ClientId, Tx>, // client -> canale verso il suo write_task (per poter inviare il messaggio al client)
    groups:  HashMap<GroupId, HashSet<ClientId>>, // gruppo -> membri || utilizzo possibile cache ->
    // usiamo quando un utente manda un messaggio per un gruppo, cosi non interrogo il db ogni volta
    // per ricevere la lista degli id collegati
    // nel caso implementassimo le modifiche degli utenti di un gruppo
    // quando inserisco un utente ad un gruppo elimino la entry di quel gruppo da dalla mappa  
    db:  DbPool
}

#[derive(Debug)]
pub enum JoinError { GroupNotFound }

impl ServerState {
    pub fn new(db: DbPool) -> Self { Self { clients: HashMap::new(), groups: HashMap::new(), db } }

    pub fn clients_ref(&self) -> &HashMap<ClientId, Tx> {
        &self.clients
    }

    pub fn groups_ref(&mut self) -> &HashMap<GroupId, HashSet<ClientId>> {
        &self.groups
    }

    pub fn groups_ref_mut(&mut self) -> &mut HashMap<GroupId, HashSet<ClientId>> {
        &mut self.groups
    }

    pub fn members_ref(&self, g: &GroupId) -> Option<&HashSet<ClientId>> {
        self.groups.get(g)
    }

    pub fn add_client(&mut self, id: ClientId, tx: Tx) { self.clients.insert(id, tx); }

    pub fn remove_client(&mut self, id: ClientId) {
        self.clients.remove(&id);
        for m in self.groups.values_mut() { m.remove(&id); }
        self.groups.retain(|_, m| !m.is_empty());
    }
    
    //da aggiungere nel caso i gruppi siano modificabili
    /*pub fn join(&mut self, g: GroupId, id: ClientId) -> Result<bool, JoinError> {
        match self.groups.get_mut(&g) {
            Some(members) => Ok(members.insert(id)),
            None => Err(JoinError::GroupNotFound),
        }
    }*/

    pub fn leave(&mut self, g: GroupId, id: ClientId) {
        if let Some(m) = self.groups.get_mut(&g) { m.remove(&id); }
        self.groups.retain(|_, m| !m.is_empty());
    }

    pub fn dm(&mut self, from: ClientId, to: ClientId, text: String) {
        if let Some(tx) = self.clients.get(&to) {
            let payload = serde_json::to_string(&S2C::Dm { from, text }).unwrap();
            let _ = tx.send(payload);
        }
    }

    pub fn group_msg(&mut self, from: ClientId, g: GroupId, text: String) {
        // da modificare: quando voglio mandare un messa
        if let Some(members) = self.groups.get(&g).cloned() {
            let payload = serde_json::to_string(&S2C::GroupMsg { from, group: g, text }).unwrap();
            for cid in members {
                if let Some(tx) = self.clients.get(&cid) {
                    let _ = tx.send(payload.clone());
                }
            }
        }
    }

    pub fn broadcast_all(&mut self, text: String) {
        let payload = serde_json::to_string(&S2C::Sys { text }).unwrap();
        self.clients.retain(|_, tx| tx.send(payload.clone()).is_ok());
    }

    pub fn send_err(&mut self, to: ClientId, text: impl Into<String>) {
        if let Some(tx) = self.clients.get(&to) {
            let payload = serde_json::to_string(&S2C::Err { text: text.into() }).unwrap();
            let _ = tx.send(payload);
        }
    }

    pub fn get_client_list(&self) -> HashSet<ClientId> {
        self.clients.keys()
            .cloned()
            .collect()
    }

    pub fn broadcast_client_list(&self) {
        let client_list = self.get_client_list();

        let update_msg = S2C::UpdateLstClient { list: client_list };
        let payload = match serde_json::to_string(&update_msg) {
            Ok(p) => p, 
            Err(e) => {
                eprintln!("Errore serializzazione lista client: {}", e);
                return;
            }
        };

        // Invia la lista a tutti i client
        for tx in self.clients.values() {
            let _ = tx.send(payload.clone());
        }
    }
}
