use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ClientToServer {
    Broadcast { text: String },
    Dm { to: Uuid, text: String }, //AGGIUNGERE IL TIMESTAMP
    Join { group: Uuid },
    Leave { group: Uuid },
    GroupMsg { group: Uuid, text: String }, //AGGIUNGERE IL TIMESTAMP
    CreateGroup {id_creator: Uuid, name: String, members: Vec<Uuid> },
    Login { username: String, password: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerToClient {
    Welcome { id: Uuid },
    Dm { from: Uuid, text: String }, //AGGIUNGERE IL TIMESTAMP
    GroupCreated {id:Uuid, name:String, members: Vec<Uuid>},
    Join {id:Uuid,name:String,members:Vec<Uuid>},
    GroupMsg { from: Uuid, group: Uuid, text: String }, //AGGIUNGERE IL TIMESTAMP
    UpdateLstClient { list: HashSet<Uuid>},
    LoginSuccess { user_id: Uuid, username: String },
    LoginFailed { reason: String },
    Sys { text: String },
    Err { text: String },
}
