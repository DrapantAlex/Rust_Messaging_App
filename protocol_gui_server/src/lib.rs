use serde::{Serialize, Deserialize};

//Definizione delle strutture dati scambiate tra il processo del server e il processo della gui
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats {
    pub users_online: u64,
    pub users_registered: u64,
    pub groups_created: u64,
    pub active_groups: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag="type", content="data")]
pub enum AdminEvent {
    Snapshot(Stats), //Inviata alla prima connessione della GUI
    StatsUpdated(Stats), //Inviata quando cambiano le metriche
}
