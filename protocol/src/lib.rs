use std::collections::{HashSet};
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
pub struct MessageOut {
    //pub id_text: i32,
    pub from: String,
    pub to: String,
    pub text: String,
    pub timestamp: chrono::DateTime<chrono::Local>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupOut {
    pub id: Uuid,
    pub name: String,
    pub members: HashSet<String>, // username
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ClientToServer {
    Broadcast { text: String },
    Dm { to: String, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    Join { group: Uuid },
    Leave { group: Uuid },
    GroupMsg { group: Uuid, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    CreateGroup {id_creator: Uuid, name: String, members: HashSet<String> },
    GetChatMessages { to: String },
    GetGroupMessages { group: Uuid },
    Login { username: String, password: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerToClient {
    Welcome { id: Uuid },
    Dm { from: String, text: String, timestamp: DateTime<chrono::Local>}, //AGGIUNGERE IL TIMESTAMP
    GroupCreated {id:Uuid, name:String, members: HashSet<String>},
    Join {id:Uuid, name:String, members:HashSet<String>},
    GroupMsg { from: String, group: Uuid, text: String, timestamp: DateTime<chrono::Local>},
    UserLeft {group:Uuid, user:String},
    UpdateLstClient { list: HashSet<String>},
    SendChatMessages {to: String, messages: Vec<MessageOut>},
    SendGroupMessages { group: Uuid, messages: Vec<MessageOut> },
    SendUserGroups { groups: Vec<GroupOut> },
    LoginSuccess { user_id: Uuid, username: String },
    LoginFailed { reason: String },
    Sys { text: String },
    Err { text: String },
}
