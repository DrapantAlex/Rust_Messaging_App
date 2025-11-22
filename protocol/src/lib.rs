use std::collections::HashSet;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::DateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id_text: i32,
    pub from: Uuid,
    pub to: Uuid,
    pub text: String,
    pub timestamp: DateTime<chrono::Local>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ClientToServer {
    Broadcast { text: String },
    Dm { to: Uuid, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    Join { group: Uuid },
    Leave { group: Uuid },
    GroupMsg { group: Uuid, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    CreateGroup {id_creator: Uuid, name: String, members: HashSet<Uuid> },
    GetChatMessages { to: Uuid },
    GetGroupMessages { to: Uuid },
    GroupMsg { group: Uuid, text: String }, //AGGIUNGERE IL TIMESTAMP
    CreateGroup {id_creator: Uuid, name: String, members: Vec<Uuid> },
    Login { username: String, password: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerToClient {
    Welcome { id: Uuid },
    Dm { from: Uuid, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    GroupCreated {id:Uuid, name:String, members: HashSet<Uuid>},
    Join {id:Uuid, name:String, members:HashSet<Uuid>},
    GroupMsg { from: Uuid, group: Uuid, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    UpdateLstClient { list: HashSet<Uuid>},
    SendChatMessages {messages: Vec<Message>},
    SendGroupMessages {messages: Vec<Message>},
    LoginSuccess { user_id: Uuid, username: String },
    LoginFailed { reason: String },
    Sys { text: String },
    Err { text: String },
}
