use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ClientToServer {
    Broadcast { text: String },
    Dm { to: Uuid, text: String },
    Join { group: Uuid },
    Leave { group: Uuid },
    GroupMsg { group: Uuid, text: String },
    MakeGroup {group_name: String, group_members: Vec<Uuid> }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerToClient {
    Welcome { id: Uuid },
    Dm { from: Uuid, text: String },
    GroupMsg { from: Uuid, group: Uuid, text: String },
    UpdateLstClient { list: HashSet<Uuid>},
    Sys { text: String },
    Err { text: String },
}
