use std::collections::{HashMap, HashSet};
use tokio::sync::{mpsc, Mutex};
use uuid::Uuid;
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::sync::{Arc};

pub type DbPool = crate::db::DbPool; // Riferimento al tipo definito in src/db/mod.rs
pub type ClientId = Uuid;
pub type GroupId  = Uuid;
pub type Tx = mpsc::UnboundedSender<String>;

/* Enum che rappresenta le azioni di I/O da eseguire dopo aver processato un comando e aver rilasciato il lock sullo 
  stato del server.*/ 
pub enum ServerAction {
    SendTo(Vec<Tx>, String),
    SendToOne(Tx, String),
    DoNothing,
}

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

    fn handle_dm(&self, from: ClientId, to: ClientId, text: String) -> ServerAction {
        if let Some(target_tx) = self.clients.get(&to) {
            let payload = serde_json::to_string(&S2C::Dm { from, text }).unwrap();
            ServerAction::SendToOne(target_tx.clone(), payload)
        } else {
            // Il destinatario non è online
            self.send_error_to(from, format!("Destinatario {} non trovato o non connesso", to))
        }
    }

    fn handle_join_group(&mut self, client_id: ClientId, group_id: GroupId) -> ServerAction {
        if let Some(members) = self.groups.get_mut(&group_id) {
            members.insert(client_id);
            //l'operazione è "silenziosa"
            ServerAction::DoNothing
        } else {
            self.send_error_to(client_id, format!("Gruppo {} inesistente", group_id))
        }
    }

    fn handle_leave_group(&mut self, client_id: ClientId, group_id: GroupId) -> ServerAction {
        if let Some(members) = self.groups.get_mut(&group_id) {
            members.remove(&client_id);
        }
        // Pulisce i gruppi vuoti. Operazione silenziosa.
        self.groups.retain(|_, members| !members.is_empty());
        ServerAction::DoNothing
    }

    fn handle_group_msg(&self, from: ClientId, group: GroupId, text: String) -> ServerAction {
        // Verifica l'esistenza del gruppo e l'appartenenza del mittente
        let is_member = self.groups.get(&group).map_or(false, |m| m.contains(&from));

        if !is_member {
            return self.send_error_to(from, "Gruppo inesistente o non sei membro".to_string());
        }

        let payload = serde_json::to_string(&S2C::GroupMsg { from, group, text }).unwrap();
        
        // .unwrap() è sicuro perché abbiamo già verificato l'esistenza del gruppo
        let members = self.groups.get(&group).unwrap(); 
        
        let targets = members.iter()
            .filter_map(|cid| self.clients.get(cid).cloned())
            .collect();

        ServerAction::SendTo(targets, payload)
    }

    fn handle_broadcast(&self, text: String) -> ServerAction {
        let payload = serde_json::to_string(&S2C::Sys { text }).unwrap();
        let targets = self.clients.values().cloned().collect();
        ServerAction::SendTo(targets, payload)
    }

    pub fn send_error_to(&self, client_id: ClientId, error_text: String) -> ServerAction {
        if let Some(tx) = self.clients.get(&client_id) {
            let payload = serde_json::to_string(&S2C::Err { text: error_text }).unwrap();
            ServerAction::SendToOne(tx.clone(), payload)
        } else {
            // Il client che ha causato l'errore si è disconnesso nel frattempo
            ServerAction::DoNothing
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

pub async fn process_command(state: Arc<Mutex<ServerState>>, id: ClientId, cmd: C2S) {
    let action = {
        let mut st = state.lock().await;
        match cmd {
            C2S::Broadcast { text }       => st.handle_broadcast(text),
            C2S::Dm { to, text }          => st.handle_dm(id, to, text),
            C2S::Join { group }           => st.handle_join_group(id, group),
            C2S::Leave { group }          => st.handle_leave_group(id, group),
            C2S::GroupMsg { group, text } => st.handle_group_msg(id, group, text),
            // Gestire eventuali altri comandi 
            _ => ServerAction::DoNothing,
        }
    }; 

    match action {
        ServerAction::SendTo(targets, payload) => {
            for tx in targets {
                // L'invio potrebbe fallire se il client si è disconnesso
                let _ = tx.send(payload.clone());
            }
        }
        ServerAction::SendToOne(target, payload) => {
            let _ = target.send(payload);
        }
        ServerAction::DoNothing => {}
    }
}
