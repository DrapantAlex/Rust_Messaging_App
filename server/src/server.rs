use chrono::DateTime;
use protocol::{ClientToServer as C2S, ServerToClient as S2C};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use uuid::Uuid;

use crate::db::{clients, groups, messages};

pub type DbPool = crate::db::DbPool; // Riferimento al tipo definito in src/db/mod.rs
pub type UserId = Uuid; // id utente nel DB (confermato dall’altro branch)
pub type ConnectionId = Uuid; // id della connessione WebSocket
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

pub struct Session {
    pub user_id: UserId,
    pub username: String,
}

pub struct ServerState {
    //clients -> Connessione client-server tra tutti i client che vogliono comunicare con il server.
    //           Server mappa ogni client che vuole connettersi associandogli un id ed un canale di connessione (senza necessità di autenticarsi).
    clients_connection_to_channel: HashMap<ConnectionId, Tx>, // client -> canale verso il suo write_task (per poter inviare il messaggio al client)
    groups: HashMap<GroupId, HashSet<ConnectionId>>, // gruppo -> membri
    db: DbPool,
    //sessions -> Collezione di tutti i client autenticati
    sessions: HashMap<ConnectionId, Session>,
}

impl ServerState {
    pub fn new(db: DbPool) -> Self {
        Self {
            clients_connection_to_channel: HashMap::new(),
            groups: HashMap::new(),
            db,
            sessions: HashMap::new(),
        }
    }

    pub fn clients_ref(&self) -> &HashMap<ConnectionId, Tx> {
        &self.clients_connection_to_channel
    }

    pub fn groups_ref(&mut self) -> &HashMap<GroupId, HashSet<ConnectionId>> {
        &self.groups
    }

    pub fn groups_ref_mut(&mut self) -> &mut HashMap<GroupId, HashSet<ConnectionId>> {
        &mut self.groups
    }

    pub fn members_ref(&self, g: &GroupId) -> Option<&HashSet<ConnectionId>> {
        self.groups.get(g)
    }

    pub fn add_client(&mut self, id: ConnectionId, tx: Tx) {
        self.clients_connection_to_channel.insert(id, tx);
    }

    pub fn remove_client(&mut self, id: ConnectionId) {
        self.clients_connection_to_channel.remove(&id);
        self.sessions.remove(&id);
        for m in self.groups.values_mut() {
            m.remove(&id);
        }
        self.groups.retain(|_, m| !m.is_empty());
    }

    pub fn is_authenticated(&self, client_id: ConnectionId) -> bool {
        self.sessions.contains_key(&client_id)
    }

    pub fn get_session(&self, client_id: ConnectionId) -> Option<&Session> {
        self.sessions.get(&client_id)
    }

    pub async fn handle_login(
        &mut self,
        connection_id: ConnectionId,
        username: String,
        password: String,
    ) {
        println!("{} - {}", username, password);

        //Recupero il sender (Tx) associato a quella connessione
        let tx = match self.clients_connection_to_channel.get(&connection_id).cloned() {
            Some(tx) => tx,
            None => {
                // Il client si è disconnesso
                return;
            }
        };

        println!("tx: {:?}", tx);

        // Chiamo il DB per autenticare l'utente
        let auth_result = clients::authenticate_client(&self.db, username, password).await;

        println!("Uscito da authenticate client {:?}",auth_result);

        match auth_result {
            Ok(user) => {
                println!("OK! Autenticazione riuscita");
                //Login OK: aggiorno la sessione in memoria
                self.sessions.insert(
                    connection_id,
                    Session {
                        user_id: user.id_client,
                        username: user.nome_utente.clone(),
                    },
                );

                //Invio LoginSuccess al client
                let msg = S2C::LoginSuccess {
                    user_id: user.id_client,
                    username: user.nome_utente,
                };

                if let Ok(payload) = serde_json::to_string(&msg) {
                    let _ = tx.send(payload);
                }
            }
            Err(e) => {
                // Qui gestisci TUTTI gli errori
                println!("ERRORE durante autenticazione: {:?}", e);

                // Puoi distinguere i tipi di errore controllando il messaggio o usando un custom error type
                let msg = S2C::LoginFailed {
                    reason: "Username o password non validi".into(),
                };

                if let Ok(payload) = serde_json::to_string(&msg) {
                    let _ = tx.send(payload);
                }
            }
        }
    }

    //Sarà il client ad inviare il messaggio direttamente al destinatario con id = id nel DB
    pub async fn handle_dm(
        &self,
        from: ConnectionId,
        username: String,
        text: String,
        timestamp: DateTime<chrono::Local>,
    ) -> ServerAction {
        let session = match self.get_session(from) {
            Some(s) => s,
            None => {
                return self.send_error_to(from, "Non autenticato".into());
            }
        };

        let from_user: UserId = session.user_id;
        let from_username = session.username.clone();

        let to_user_id: UserId = match clients::get_client_by_username(&self.db, &username).await {
        Ok(Some(client)) => client.id_client, // prendi l'ID dal record DB
        Ok(None) => {
            // username non trovato nel DB
            return self.send_error_to(
                from,
                format!("Username '{}' non trovato", username),
            );
        }
        Err(e) => {
            eprintln!("Errore DB in get_client_by_username({}): {:?}", username, e);
            return self.send_error_to(
                from,
                "Errore interno: impossibile trovare l'utente".to_string(),
            );
        }
    };
        
        //Salva SEMPRE il messaggio nel DB
        if let Err(e) =
            messages::save_message(&self.db, from_user, Some(to_user_id), None, text.clone(), timestamp)
                .await
        {
            eprint!("{from_user}");
            eprintln!("Errore salvataggio DM in DB (from={from}, to={to_user_id}): {e:?}");
            return self.send_error_to(
                from,
                "Errore interno: impossibile salvare il messaggio.".to_string(),
            );
        }

        //Prova a inoltrarlo in tempo reale se il destinatario è online
        let targets: Vec<Tx> = self
            .sessions
            .iter()
            .filter(|(_, sess)| sess.user_id == to_user_id)
            .filter_map(|(conn_id, _)| self.clients_connection_to_channel.get(conn_id).cloned())
            .collect();

        // Nessuna connessione attiva per quell'utente: il messaggio resta solo nel DB
        if targets.is_empty() {
            return ServerAction::DoNothing;
        }

        //Inoltro in tempo reale a tutte le sue connessioni
        let payload = serde_json::to_string(&S2C::Dm {
            // QUI devi decidere cosa significa `from` nel protocollo:
            // - se è l'ID UTENTE → usa `from_user`
            // - se è l'ID CONNESSIONE → usa `from_conn`
            from: from_username,
            text,
            timestamp,
        })
        .expect("serializzazione S2C::Dm");

        ServerAction::SendTo(targets, payload)
    }

    async fn handle_create_group(
        &mut self,
        creator_id: ConnectionId,
        name: String,
        members: HashSet<ConnectionId>,
    ) -> ServerAction {
        let new_group_id = GroupId::new_v4();

        let mut final_member_set: HashSet<ConnectionId> = members.into_iter().collect();
        final_member_set.insert(creator_id);

        let db_result = groups::create_group(&self.db, new_group_id, &name).await;
        match db_result {
            Ok(()) => {
                // Salva il nuovo gruppo nello stato del server.
                self.groups.insert(new_group_id, final_member_set.clone());
                println!(
                    "Gruppo '{}' ({}) creato da {}",
                    name, new_group_id, creator_id
                );

                let final_members_vec: HashSet<ConnectionId> =
                    final_member_set.iter().cloned().collect();

                // Manda il GroupCreated solo al creatore del gruppo
                let payload = serde_json::to_string(&S2C::GroupCreated {
                    id: new_group_id,
                    name: name.clone(),
                    members: final_members_vec.clone(),
                })
                .unwrap();

                let target = final_member_set
                    .iter()
                    .filter(|&&cid| cid == creator_id) // PRENDE SOLO IL CREATORE
                    .filter_map(|cid| self.clients_connection_to_channel.get(cid).cloned())
                    .collect::<Vec<_>>();
                let action1 = ServerAction::SendTo(target, payload);

                // Manda il Join a tutti gli altri componenti del gruppo
                let payload = serde_json::to_string(&S2C::Join {
                    id: new_group_id,
                    name: name.clone(),
                    members: final_members_vec.clone(),
                })
                .unwrap();

                //Raccoglie i canali di comunicazione (Tx) di tutti i membri che sono attualmente connessi al server
                let targets = final_member_set
                    .iter()
                    .filter(|&&cid| cid != creator_id) //TUTTI TRANNE IL CREATORE
                    .filter_map(|cid| self.clients_connection_to_channel.get(cid).cloned())
                    .collect::<Vec<_>>();

                let action2 = ServerAction::SendTo(targets, payload);

                ServerAction::Multiple(vec![action1, action2])
            }
            Err(_) => {
                let action =
                    self.send_error_to(creator_id, "Gruppo non creato correttamente!".to_string());
                return action;
            }
        }
    }

    async fn handle_leave_group(
        &mut self,
        client_conn_id: ConnectionId,
        group_id: GroupId,
    ) -> ServerAction {
        // 1. Se la connessione è autenticata, prendo l'ID utente per aggiornale il DB
        if let Some(session) = self.get_session(client_conn_id) {
            if let Err(e) = groups::leave_group(&self.db, session.user_id, group_id).await {
                eprintln!(
                    "Errore DB durante leave_group (user_id={}, group_id={}): {e:?}",
                    session.user_id, group_id
                );
                // opzionale: puoi mandare un errore al client, invece di DoNothing
                return self.send_error_to(
                    client_conn_id,
                    "Errore interno: impossibile uscire dal gruppo.".to_string(),
                );
            }
        } else {
            // Non autenticato: in teoria qui non dovresti mai arrivare perché
            // process_command blocca già i non loggati.
            return self.send_error_to(
                client_conn_id,
                "Devi effettuare il login prima di uscire da un gruppo".into(),
            );
        }

        // 2. Aggiorna lo stato in memoria: rimuovi la connessione dal gruppo
        if let Some(members) = self.groups.get_mut(&group_id) {
            members.remove(&client_conn_id);
        }

        // 3. Rimuovi gruppi vuoti
        self.groups.retain(|_, members| !members.is_empty());

        ServerAction::DoNothing
    }

    pub async fn handle_group_msg(
        &self,
        from_conn: ConnectionId,
        group: GroupId,
        text: String,
        timestamp: DateTime<chrono::Local>,
    ) -> ServerAction {
        let session = match self.get_session(from_conn) {
            Some(s) => s,
            None => {
                return self.send_error_to(from_conn, "Non autenticato".into());
            }
        };
        let from_user: UserId = session.user_id;
        let from_username = session.username.clone();

        //Verifica che il gruppo esista e che il mittente sia membro.
        let members_conn = match self.groups.get(&group) {
            Some(m) if m.contains(&from_conn) => m,
            _ => {
                return self
                    .send_error_to(from_conn, "Gruppo inesistente o non sei membro".to_string());
            }
        };

        // Salva SEMPRE il messaggio nel DB.
        if let Err(e) = messages::save_message(
            &self.db,
            from_user,
            None,
            Some(group),
            text.clone(),
            timestamp,
        )
        .await
        {
            eprintln!(
                "Errore salvataggio messaggio gruppo (user={from_user}, group={group}): {e:?}"
            );
            return self.send_error_to(
                from_conn,
                "Errore interno: impossibile salvare il messaggio di gruppo.".to_string(),
            );
        }

        // 4. Costruisci il payload del messaggio (usa l'ID UTENTE come "from")
        let payload = serde_json::to_string(&S2C::GroupMsg {
            from: from_username,
            group,
            text,
            timestamp,
        })
        .expect("serializzazione S2C::GroupMsg");

        // 5. Trova TUTTE le connessioni online dei membri del gruppo (id utente → connessioni WS)
        let targets: Vec<Tx> = members_conn
            .iter()
            .filter(|&&conn_id| conn_id != from_conn) // niente echo al mittente
            .filter_map(|&conn_id| self.clients_connection_to_channel.get(&conn_id).cloned())
            .collect();

        // 6. Se nessuno è online → OK, messaggio persistito
        if targets.is_empty() {
            ServerAction::DoNothing
        } else {
            ServerAction::SendTo(targets, payload)
        }
    }

    fn handle_broadcast(&self, text: String) -> ServerAction {
        let payload = serde_json::to_string(&S2C::Sys { text }).unwrap();
        let targets = self.clients_connection_to_channel.values().cloned().collect();
        ServerAction::SendTo(targets, payload)
    }

    pub fn send_error_to(&self, client_id: ConnectionId, error_text: String) -> ServerAction {
        if let Some(tx) = self.clients_connection_to_channel.get(&client_id) {
            let payload = serde_json::to_string(&S2C::Err { text: error_text }).unwrap();
            ServerAction::SendToOne(tx.clone(), payload)
        } else {
            // Il client che ha causato l'errore si è disconnesso nel frattempo
            ServerAction::DoNothing
        }
    }

    pub fn get_client_list(&self) -> HashSet<ConnectionId> {
        self.clients_connection_to_channel.keys().cloned().collect()
    }

    pub async fn broadcast_client_list(&self) {
        let client_list = match clients::get_all_clients(&self.db).await {
            Ok(list) => list,
            Err(e) => {
                eprintln!("Errore recupero lista client dal DB: {:?}", e);
                return;
            }
        };

        let username_set: HashSet<String> = client_list
            .into_iter()
            .map(|client| client.nome_utente)
            .collect();

        let update_msg = S2C::UpdateLstClient {
            list: username_set,
        };

        let payload = match serde_json::to_string(&update_msg) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Errore serializzazione lista client: {}", e);
                return;
            }
        };

        // 4. Invia la mappa a tutti i client connessi
        for tx in self.clients_connection_to_channel.values() {
            let _ = tx.send(payload.clone());
        }
    }
}

pub async fn process_command(state: Arc<Mutex<ServerState>>, id: ConnectionId, cmd: C2S) {
    match cmd {
        C2S::Login { username, password } => {
            let mut st = state.lock().await;
            ServerState::handle_login(&mut st, id, username, password).await;
        }
        other => {
            // Tutti gli altri comandi passano da qui
            let action = {
                let mut st = state.lock().await;

                // blocca se non loggato
                if !st.is_authenticated(id) {
                    // ritorna una ServerAction che manda un errore a quel client
                    st.send_error_to(
                        id,
                        "Devi effettuare il login prima di usare questa operazione".into(),
                    )
                } else {
                    match other {
                        C2S::Broadcast { text } => st.handle_broadcast(text),
                        C2S::Dm {
                            to,
                            text,
                            timestamp,
                        } => st.handle_dm(id, to, text, timestamp).await,
                        C2S::Leave { group } => st.handle_leave_group(id, group).await,
                        C2S::GroupMsg {
                            group,
                            text,
                            timestamp,
                        } => st.handle_group_msg(id, group, text, timestamp).await,
                        C2S::CreateGroup {
                            id_creator,
                            name,
                            members,
                        } => {
                            // QUI in realtà il server dovrebbe usare l’utente loggato,
                            // non fidarsi di id_creator che manda il client,
                            // ma questo è un refactoring a parte.
                            st.handle_create_group(id_creator, name, members).await
                        }
                        _ => ServerAction::DoNothing,
                    }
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
    }
}
