use std::collections::HashSet;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ClientToServer {
    Broadcast { text: String },
    Dm { to: Uuid, text: String, timestamp: chrono::DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    Join { group: Uuid },
    Leave { group: Uuid },
    GroupMsg { group: Uuid, text: String, timestamp: chrono::DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    CreateGroup {id_creator: Uuid, name: String, members: HashSet<Uuid> },
    GetChatMessages { to: Uuid },
    GetGroupMessages { to: Uuid },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerToClient {
    Welcome { id: Uuid },
    Dm { from: Uuid, text: String, timestamp: chrono::DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    GroupCreated {id:Uuid, name:String, members: HashSet<Uuid>},
    Join {id:Uuid, name:String, members:HashSet<Uuid>},
    GroupMsg { from: Uuid, group: Uuid, text: String, timestamp: chrono::DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    UpdateLstClient { list: HashSet<Uuid>},
    SendChatMessages {messages: Vec<String>},
    SendGroupMessages {messages: Vec<String>},
    Sys { text: String },
    Err { text: String },
}
