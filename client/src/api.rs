use std::collections::HashSet;
use std::hash::Hash;
use uuid::Uuid;

pub type ClientId = Uuid;
pub type GroupId  = Uuid;

pub struct ClientState {
    // La lista dei client attivi (non protetta qui, ma lo sarà nel main)
    clients_list: HashSet<ClientId>,
    // La lista dei gruppi a cui questo client è iscritto.
    client_groups: HashSet<GroupId>,
}

impl ClientState {
    /// Crea una nuova istanza dello stato interno del client.
    pub fn new() -> Self {
        ClientState {
            clients_list: HashSet::new(),
            client_groups: HashSet::new(),
        }
    }
    /// Aggiorna completamente la lista dei client attivi con i nuovi dati dal server.
    /// NOTA: Questo metodo è SINCRONO perché è chiamato DOPO che il Mutex è stato bloccato
    /// nel main.rs (o in un metodo wrapper).
    pub fn update_client_list(&mut self, new_list: HashSet<ClientId>) {
        self.clients_list = new_list;
    }

    /// Ottiene una copia della lista client per la GUI o altri task (anche questo è SINCRONO).
    pub fn get_client_ids(&self) -> HashSet<ClientId> {
        self.clients_list.clone()
    }

    // --- Gestione dei Gruppi ---

    /// Aggiunge un gruppo alla lista dei gruppi del client.
    pub fn add_group(&mut self, group_id: GroupId) {
        self.client_groups.insert(group_id);
        println!("[API] Iscritto al gruppo {}.", group_id);
    }

    /// Rimuove un gruppo dalla lista dei gruppi del client.
    pub fn remove_group(&mut self, group_id: GroupId) {
        if self.client_groups.remove(&group_id) {
            println!("[API] Disiscritto dal gruppo {}.", group_id);
        }
    }

}