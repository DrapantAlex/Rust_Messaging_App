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
    groups: HashMap<GroupId, HashSet<String>>,                // gruppo -> membri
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

    pub fn groups_ref(&mut self) -> &HashMap<GroupId, HashSet<String>> {
        &self.groups
    }

    pub fn groups_ref_mut(&mut self) -> &mut HashMap<GroupId, HashSet<String>> {
        &mut self.groups
    }

    pub fn members_ref(&self, g: &GroupId) -> Option<&HashSet<String>> {
        self.groups.get(g)
    }

    pub fn add_client(&mut self, id: ConnectionId, tx: Tx) {
        self.clients_connection_to_channel.insert(id, tx);
    }

    pub fn remove_client(&mut self, id: ConnectionId) {
        self.clients_connection_to_channel.remove(&id);
        self.sessions.remove(&id);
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
        let tx = match self
            .clients_connection_to_channel
            .get(&connection_id)
            .cloned()
        {
            Some(tx) => tx,
            None => {
                // Il client si è disconnesso
                return;
            }
        };

        println!("tx: {:?}", tx);

        // Chiamo il DB per autenticare l'utente
        let auth_result = clients::authenticate_client(&self.db, username, password).await;

        println!("Uscito da authenticate client {:?}", auth_result);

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
                println!("Chiamata a handle_get_user_groups");
                self.handle_get_user_groups(connection_id).await;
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
                return self.send_error_to(from, format!("Username '{}' non trovato", username));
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
        if let Err(e) = messages::save_message(
            &self.db,
            from_user,
            Some(to_user_id),
            None,
            text.clone(),
            timestamp,
        )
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
        members: HashSet<String>, // username dei membri invitati
    ) -> ServerAction {
        // 1. Controllo che il creatore sia autenticato
        let session = match self.get_session(creator_id) {
            Some(s) => s,
            None => {
                return self.send_error_to(creator_id, "Non autenticato".into());
            }
        };

        let creator_user: UserId = session.user_id;
        let creator_username = session.username.clone();

        // 2. Unisco gli username (membri + creatore) in un vettore per la query
        let mut target_usernames: Vec<String> = members.into_iter().collect();
        // Aggiungo il creatore se non c'è già
        if !target_usernames.contains(&creator_username) {
            target_usernames.push(creator_username.clone());
        }

        // 3. RECUPERO ID DAL DB (ANCHE OFFLINE)
        // Uso la funzione inversa che abbiamo creato
        let user_map = match clients::get_ids_for_usernames(&self.db, &target_usernames).await {
            Ok(map) => map,
            Err(e) => {
                eprintln!("Errore DB lookup usernames: {:?}", e);
                return self.send_error_to(creator_id, "Errore interno controllo utenti".into());
            }
        };

        // Estraggo gli ID validi trovati e ricreo la lista definitiva di username e ID
        let mut valid_member_ids: HashSet<UserId> = HashSet::new();
        let mut valid_member_usernames: HashSet<String> = HashSet::new();

        for (u_name, u_id) in user_map {
            valid_member_ids.insert(u_id);
            valid_member_usernames.insert(u_name);
        }

        // Verifica che il creatore esista (controllo di sicurezza)
        let creator_user_id =
            match clients::get_ids_for_usernames(&self.db, &[creator_username.clone()]).await {
                Ok(map) => map.get(&creator_username).cloned(),
                Err(_) => None,
            };

        // Se per assurdo non trovo l'ID del creatore (o l'utente non esisteva nel db)
        let creator_uuid = if let Some(uid) = creator_user_id {
            uid
        } else {
            // Fallback: usiamo quello in sessione se il DB fallisce la singola lookup,
            // ma idealmente dovrebbe essere nella map precedente.
            session.user_id
        };

        let new_group_id = GroupId::new_v4();

        // 4. Scrivo il gruppo nel DB
        // 4. Scrivo il gruppo nel DB
        if let Err(e) = groups::create_group(&self.db, new_group_id, &name).await {
            eprintln!("Errore creazione gruppo DB: {:?}", e);
            return self.send_error_to(creator_id, "Impossibile creare il gruppo".to_string());
        }

        // 5. Aggiungo TUTTI i membri trovati (Online e Offline) nel DB
        if let Err(e) =
            groups::add_members_group(&self.db, valid_member_ids.clone(), new_group_id).await
        {
            eprintln!("Errore aggiunta membri DB: {:?}", e);
            // Continuo, ma segnalo errore console
        }

        // 6. Aggiorno stato memoria Server
        self.groups
            .insert(new_group_id, valid_member_usernames.clone());

        println!(
            "Gruppo '{}' creato con {} membri.",
            name,
            valid_member_ids.len()
        );

        // 7. Notifiche Real-Time (Solo agli utenti ONLINE)
        let mut actions = Vec::new();

        // Payload per il creatore
        let payload_created = serde_json::to_string(&S2C::GroupCreated {
            id: new_group_id,
            name: name.clone(),
            members: valid_member_usernames.clone(),
        })
        .unwrap();

        // Payload per gli altri
        let payload_join = serde_json::to_string(&S2C::Join {
            id: new_group_id,
            name: name.clone(),
            members: valid_member_usernames.clone(),
        })
        .unwrap();

        // Scorro le sessioni attive e vedo se corrispondono agli ID del gruppo
        for (conn_id, sess) in self.sessions.iter() {
            if valid_member_ids.contains(&sess.user_id) {
                if let Some(tx) = self.clients_connection_to_channel.get(conn_id).cloned() {
                    if *conn_id == creator_id {
                        actions.push(ServerAction::SendToOne(tx, payload_created.clone()));
                    } else {
                        actions.push(ServerAction::SendToOne(tx, payload_join.clone()));
                    }
                }
            }
        }

        ServerAction::Multiple(actions)
    }

    async fn handle_leave_group(
        &mut self,
        client_conn_id: ConnectionId,
        group_id: GroupId,
    ) -> ServerAction {
        // 1. Prendo user_id e username PRIMA di qualsiasi borrow mutabile
        let (user_id, username) = match self.get_session(client_conn_id) {
            Some(session) => (session.user_id, session.username.clone()),
            None => {
                return self.send_error_to(
                    client_conn_id,
                    "Devi effettuare il login prima di uscire da un gruppo".into(),
                );
            }
        };

        // 2. Aggiorno il DB usando user_id
        if let Err(e) = groups::leave_group(&self.db, user_id, group_id).await {
            eprintln!(
                "Errore DB durante leave_group (user_id={}, group_id={}): {e:?}",
                user_id, group_id
            );
            return self.send_error_to(
                client_conn_id,
                "Errore interno: impossibile uscire dal gruppo.".to_string(),
            );
        }

        // 3. Raccogli i membri rimanenti PRIMA di rimuovere l'utente
        let remaining_members: Vec<String> = self
            .groups
            .get(&group_id)
            .map(|members| {
                members
                    .iter()
                    .filter(|&member| member != &username)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        // 4. Rimuovi l'utente dal gruppo in memoria
        if let Some(members) = self.groups.get_mut(&group_id) {
            members.remove(&username);
        }

        // 5. Rimuovi gruppi vuoti
        self.groups.retain(|_, members| !members.is_empty());

        // 6. Notifica gli altri membri del gruppo
        if !remaining_members.is_empty() {
            let payload = S2C::UserLeft {
                group: group_id,
                user: username,
            };

            // Trova le connessioni dei membri rimanenti
            let targets: Vec<Tx> = self
                .sessions
                .iter()
                .filter(|(_, session)| remaining_members.contains(&session.username))
                .filter_map(|(conn_id, _)| self.clients_connection_to_channel.get(conn_id).cloned())
                .collect();

            if !targets.is_empty() {
                return ServerAction::SendTo(targets, serde_json::to_string(&payload).unwrap());
            }
        }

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
        let member_usernames = match self.groups.get(&group) {
            Some(m) if m.contains(&from_username) => m,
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

        // 3. Traduco gli username in ConnectionId (solo utenti online)
        let mut member_conns: HashSet<ConnectionId> = HashSet::new();

        for (conn_id, sess) in self.sessions.iter() {
            // se lo username di quella sessione è uno di quelli del gruppo, aggiungo la connessione
            if member_usernames.contains(&sess.username) {
                member_conns.insert(*conn_id);
            }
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
        let targets: Vec<Tx> = member_conns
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
        let targets = self
            .clients_connection_to_channel
            .values()
            .cloned()
            .collect();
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
        println!("Entrato in broadcast client list");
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

        let update_msg = S2C::UpdateLstClient { list: username_set };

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

    pub async fn handle_get_chat_messages(&self, from_conn: ConnectionId, to: String) {
        println!("entrato in handle get messages");
        let session = match self.get_session(from_conn) {
            Some(s) => s,
            None => {
                return;
            }
        };
        let from_user: UserId = session.user_id;
        let from_username = session.username.clone();
        println!("2. OTTIENI L'UUID DELL'UTENTE to");
        // 2. OTTIENI L'UUID DELL'UTENTE "to"
        let to_client = match clients::get_client_by_username(&self.db, &to).await {
            Ok(Some(client)) => client,
            Ok(None) => {
                return;
            }
            Err(e) => {
                println!("Errore DB: {}", e);
                return;
            }
        };

        let to_user_id = to_client.id_client;

        println!("3. OTTIENI I MESSAGGI TRA from_user ↔ to_user");
        // 3. OTTIENI I MESSAGGI TRA from_user ↔ to_user
        let messages = match messages::get_mess_from_ids(&self.db, from_user, to_user_id).await {
            Ok(m) => m,
            Err(_) => {
                return;
            }
        };

        let mut id_set: HashSet<Uuid> = HashSet::new();
        for msg in &messages {
            id_set.insert(msg.from);
            id_set.insert(msg.to);
        }
        let ids: Vec<Uuid> = id_set.into_iter().collect();

        // 2) ottieni la mappa Uuid -> username in una singola query
        let username_map = match clients::get_usernames_for_ids(&self.db, &ids).await {
            Ok(m) => m,
            Err(e) => {
                eprintln!("Errore recupero username: {}", e);
                return;
            }
        };
        println!("Carica messages");
        let out_messages: Vec<protocol::MessageOut> = messages
            .into_iter()
            .map(|msg| {
                let from_name = username_map
                    .get(&msg.from)
                    .cloned()
                    .unwrap_or_else(|| "unknown".to_string());
                let to_name = username_map
                    .get(&msg.to)
                    .cloned()
                    .unwrap_or_else(|| "unknown".to_string());

                protocol::MessageOut {
                    //id_text: msg.id_text,
                    from: from_name,
                    to: to_name,
                    text: msg.text,
                    timestamp: msg.timestamp,
                }
            })
            .collect();

        println!("Messages: {:?}", out_messages.clone());
        let tx = match self.clients_connection_to_channel.get(&from_conn).cloned() {
            Some(tx) => tx,
            None => {
                // Il client si è disconnesso
                return;
            }
        };
        let msg = S2C::SendChatMessages {
            to: to_client.nome_utente,
            messages: out_messages,
        };
        println!("Pronto a mandare i messaggi!");
        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = tx.send(payload);
        }
    }

    /// Carica dal DB tutti i gruppi a cui appartiene l'utente loggato
    /// e li manda al client, aggiornando anche self.groups.
    pub async fn handle_get_user_groups(&mut self, from_conn: ConnectionId) {
        // 1) Verifica sessione
        println!("1. verifica sessione");
        let session = match self.get_session(from_conn) {
            Some(s) => s,
            None => {
                // non loggato: puoi anche usare send_error_to se vuoi
                return;
            }
        };

        let user_id = session.user_id;
        println!("2. Dal Db tutti i gruppi ");

        // 2) Dal DB: tutti i group_id a cui appartiene l'utente
        let group_ids = match groups::get_all_group_by_id(&self.db, user_id).await {
            Ok(ids) => ids,
            Err(e) => {
                eprintln!("Errore DB in get_all_group_by_id({}): {:?}", user_id, e);
                let _ = self.send_error_to(
                    from_conn,
                    "Errore interno: impossibile caricare i gruppi".to_string(),
                );
                return;
            }
        };

        println!("3");

        // 3) Per ogni gruppo, recupero i membri e costruisco la struttura da mandare al client
        let mut groups_out: Vec<protocol::GroupOut> = Vec::new();

        for group_id in group_ids {
            println!("3.a");

            // 3.a) Tutti i client (UUID) che appartengono al gruppo
            let member_ids = match groups::get_all_client_by_idgroup(&self.db, group_id).await {
                Ok(ids) => ids,
                Err(e) => {
                    eprintln!(
                        "Errore DB in get_all_client_by_idgroup(group_id={}): {:?}",
                        group_id, e
                    );
                    // salto questo gruppo ma continuo sugli altri
                    continue;
                }
            };

            if member_ids.is_empty() {
                // gruppo "vuoto" a livello di tabella members_group:
                // si può decidere se tenerlo lo stesso o ignorarlo
                continue;
            }
            println!("3.b");

            // 3.b) Risolvo gli UUID in username
            let usernames_map = match clients::get_usernames_for_ids(&self.db, &member_ids).await {
                Ok(m) => m,
                Err(e) => {
                    eprintln!(
                        "Errore DB in get_usernames_for_ids per group_id {}: {}",
                        group_id, e
                    );
                    continue;
                }
            };

            // converto in HashSet<String> di username
            let members_usernames: HashSet<String> = member_ids
                .iter()
                .map(|uid| {
                    usernames_map
                        .get(uid)
                        .cloned()
                        .unwrap_or_else(|| "unknown".to_string())
                })
                .collect();

            println!("3.c");
            // 3.c) Aggiorno lo stato in memoria (server usa username come chiave dei membri)
            self.groups.insert(group_id, members_usernames.clone());
            println!("3.d");

            // 3.d) Recupero il nome del gruppo dal DB (se hai una funzione per farlo)
            // Sostituisci con la tua funzione reale.
            let group_name = match groups::get_group_name_by_id(&self.db, group_id).await {
                Ok(name) => name,
                Err(e) => {
                    eprintln!(
                        "Errore DB in get_group_name_by_id(group_id={}): {:?}",
                        group_id, e
                    );
                    // Fallback: nome fittizio se non vuoi bloccare tutto
                    format!("group-{}", group_id)
                }
            };
            println!("3.e");

            // 3.e) Preparo l'oggetto da mandare al client
            groups_out.push(protocol::GroupOut {
                id: group_id,
                name: group_name,
                members: members_usernames,
            });
        }
        println!("4");

        // 4) Invia la risposta al client
        let tx = match self.clients_connection_to_channel.get(&from_conn).cloned() {
            Some(tx) => tx,
            None => {
                // il client si è disconnesso nel frattempo
                return;
            }
        };

        let msg = S2C::SendUserGroups { groups: groups_out };
        println!("Pronto a inviare {:?}", msg);
        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = tx.send(payload);
        }
    }

    /// Carica dal DB tutti (o parte) dei messaggi di un gruppo e li manda al client.
    pub async fn handle_get_group_messages(&self, from_conn: ConnectionId, group: GroupId) {
        // 1) Verifica sessione
        let session = match self.get_session(from_conn) {
            Some(s) => s,
            None => {
                // non loggato
                return;
            }
        };

        let username = session.username.clone();

        // 2) Verifica che l'utente sia membro del gruppo usando lo stato in memoria
        let members = match self.groups.get(&group) {
            Some(m) if m.contains(&username) => m,
            _ => {
                let _ = self.send_error_to(
                    from_conn,
                    "Gruppo inesistente o non sei membro del gruppo".to_string(),
                );
                return;
            }
        };

        // (members al momento non lo usiamo, ma rende chiaro il controllo)

        // 3) Recupera dal DB i messaggi del gruppo
        let db_msgs = match messages::get_all_mess_of_group(&self.db, group).await {
            Ok(ms) => ms,
            Err(e) => {
                eprintln!(
                    "Errore DB in get_messages_for_group(group_id={}): {:?}",
                    group, e
                );
                let _ = self.send_error_to(
                    from_conn,
                    "Errore interno: impossibile caricare i messaggi del gruppo".to_string(),
                );
                return;
            }
        };

        // 4) Preparo l'insieme di tutti gli UUID mittenti per risolvere gli username
        let mut id_set: HashSet<Uuid> = HashSet::new();
        for msg in &db_msgs {
            id_set.insert(msg.from);
        }
        let ids: Vec<Uuid> = id_set.into_iter().collect();

        let username_map = match clients::get_usernames_for_ids(&self.db, &ids).await {
            Ok(m) => m,
            Err(e) => {
                eprintln!("Errore recupero username per messaggi gruppo: {}", e);
                return;
            }
        };

        // 5) Converto in MessageOut (riuso lo stesso tipo usato per le chat)
        let out_messages: Vec<protocol::MessageOut> = db_msgs
            .into_iter()
            .map(|msg| {
                let from_name = username_map
                    .get(&msg.from)
                    .cloned()
                    .unwrap_or_else(|| "unknown".to_string());

                protocol::MessageOut {
                    from: from_name,
                    // per i messaggi di gruppo "to" è poco significativo;
                    // puoi usare il nome del gruppo, una stringa vuota, o il group_id come stringa.
                    to: String::new(),
                    text: msg.text,
                    timestamp: msg.timestamp,
                }
            })
            .collect();

        // 6) Invia al client
        let tx = match self.clients_connection_to_channel.get(&from_conn).cloned() {
            Some(tx) => tx,
            None => return,
        };

        let msg = S2C::SendGroupMessages {
            group,
            messages: out_messages,
        };

        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = tx.send(payload);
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
                        C2S::GetChatMessages { to } => {
                            println!("L'utente ha richiesto i messaggi di chat: [{}]", to);
                            st.handle_get_chat_messages(id, to).await;
                            println!("processo finito");
                            ServerAction::DoNothing
                        }
                        /*  C2S::GetUserGroups {} => {
                            st.handle_get_user_groups(id).await;
                            ServerAction::DoNothing
                        } */
                        C2S::GetGroupMessages { group } => {
                            st.handle_get_group_messages(id, group).await;
                            ServerAction::DoNothing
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
