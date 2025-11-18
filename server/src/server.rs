use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use uuid::Uuid;

pub type DbPool = crate::db::DbPool; // Riferimento al tipo definito in src/db/mod.rs
pub type ClientId = Uuid;
pub type GroupId = Uuid;
pub type Tx = mpsc::UnboundedSender<String>;

/* Enum che rappresenta le azioni di I/O da eseguire dopo aver processato un comando e aver rilasciato il lock sullo
stato del server.*/
pub enum ServerAction {
    SendTo(Vec<Tx>, String),
    SendToOne(Tx, String),
    Multiple(Vec<ServerAction>),
    DoNothing,
}

pub struct ServerState {
    // sono diversi da quelli nel db: nel db TUTTI gli utenti autenticati
    clients: HashMap<ClientId, Tx>, // client -> canale verso il suo write_task (per poter inviare il messaggio al client)
    groups: HashMap<GroupId, HashSet<ClientId>>, // gruppo -> membri
    db: DbPool,
}

#[derive(Debug)]
pub enum JoinError {
    GroupNotFound,
}

impl ServerState {
    pub fn new(db: DbPool) -> Self {
        Self {
            clients: HashMap::new(),
            groups: HashMap::new(),
            db,
        }
    }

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

    pub fn add_client(&mut self, id: ClientId, tx: Tx) {
        self.clients.insert(id, tx);
    }

    pub fn remove_client(&mut self, id: ClientId) {
        self.clients.remove(&id);
        for m in self.groups.values_mut() {
            m.remove(&id);
        }
        self.groups.retain(|_, m| !m.is_empty());
    }

    fn handle_dm(&self, from: ClientId, to: ClientId, text: String) -> ServerAction {
        if let Some(target_tx) = self.clients.get(&to) {
            let payload = serde_json::to_string(&S2C::Dm { from, text }).unwrap();
            ServerAction::SendToOne(target_tx.clone(), payload)
        } else {
            // Il destinatario non è online
            self.send_error_to(
                from,
                format!("Destinatario {} non trovato o non connesso", to),
            )
        }
    }

    fn handle_create_group(
        &mut self,
        creator_id: ClientId,
        name: String,
        members: Vec<ClientId>,
    ) -> ServerAction {
        let new_group_id = GroupId::new_v4();

        let mut final_member_set: HashSet<ClientId> = members.into_iter().collect();
        final_member_set.insert(creator_id);

        // 3. Salva il nuovo gruppo nello stato del server.
        //    Cloniamo il set perché ci servirà ancora per trovare i destinatari.
        self.groups.insert(new_group_id, final_member_set.clone());
        println!(
            "Gruppo '{}' ({}) creato da {}",
            name, new_group_id, creator_id
        );

        let final_members_vec: Vec<ClientId> = final_member_set.iter().cloned().collect();

        // manda il GroupCreated solo al creatore
        let payload = serde_json::to_string(&S2C::GroupCreated {
            id: new_group_id,
            name: name.clone(),
            members: final_members_vec.clone(),
        })
        .unwrap();

        let target = final_member_set
            .iter()
            .filter(|&&cid| cid == creator_id) // PRENDE SOLO IL CREATORE
            .filter_map(|cid| self.clients.get(cid).cloned())
            .collect::<Vec<_>>();
        let action1 = ServerAction::SendTo(target, payload);
        // E INVECE LA JOIN VIENE MANDATA AGLI ALTRI, PER NOTIFICARLI DELL'AGGIUNTA
        let payload = serde_json::to_string(&S2C::Join {
            id: new_group_id,
            name: name.clone(),                 // `name` viene mosso qui
            members: final_members_vec.clone(), // `final_members_vec` viene mosso qui
        })
        .unwrap();

        //Raccoglie i canali di comunicazione (Tx) di tutti i membri che sono attualmente connessi al server. Usiamo `final_member_set` per questo.
        let targets = final_member_set
            .iter()
            .filter(|&&cid| cid != creator_id) //TUTTI TRANNE IL CREATORE
            .filter_map(|cid| self.clients.get(cid).cloned())
            .collect::<Vec<_>>();

        let action2 = ServerAction::SendTo(targets, payload);

        ServerAction::Multiple(vec![action1, action2])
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

        let targets = members
            .iter()
            .filter(|&&cid| cid != from)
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
        self.clients.keys().cloned().collect()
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
            C2S::Broadcast { text } => st.handle_broadcast(text),
            C2S::Dm { to, text } => st.handle_dm(id, to, text),
            C2S::Leave { group } => st.handle_leave_group(id, group),
            C2S::GroupMsg { group, text } => st.handle_group_msg(id, group, text),
            C2S::CreateGroup {
                id_creator,
                name,
                members,
            } => st.handle_create_group(id_creator, name, members),
            // Gestire eventuali altri comandi
            _ => ServerAction::DoNothing,
        }
    };

    // ho modificato questa parte. Ho aggiunto una specie di "stack" (actions_to_process) che gestisce il caso in cui ci sono più azioni da eseguire
    // come ad esempio nel caso del join e group created. La funzione handle_create_group aggiunge due azioni diverse che vengono eseguite tramite la 
    // ServerAction::Multiple

    let mut actions_to_process = vec![action];
    while let Some(current_action) = actions_to_process.pop() {
        match current_action {
            ServerAction::SendTo(targets, payload) => {
                for tx in targets {
                    // L'invio potrebbe fallire se il client si è disconnesso
                    let _ = tx.send(payload.clone());
                }
            }
            ServerAction::SendToOne(target, payload) => {
                let _ = target.send(payload);
            }
            ServerAction::Multiple(actions) => {
                for action in actions.into_iter().rev() {
                    actions_to_process.push(action);
                }
            }
            ServerAction::DoNothing => {}
        }
    }
}
