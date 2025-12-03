# Ruggine - App di Chat Testuale in Rust

**Ruggine** Descrizione


## Introduzione

Questo documento descrive il **Progetto 2.1 – Ruggine: App di Chat Testuale**, sviluppato per il corso di **Programmazione di sistema**. L'obiettivo di questo progetto è realizzare un'applicazione, dal titolo Ruggine, di tipo client/server per gestire una chat di scambio di messaggi testuali. 

### Partecipanti al gruppo
- **Simone Columbaro – s343584**  
- **Alex Drapant – s...**  
- **Lorenzo Brasolin – s349526**  
- **Elia Francesco Vigè – s339126**  

La documentazione prodotta è articolata in più sezioni, ciascuna finalizzata a descrivere il progetto da punti di vista differenti: dalla progettazione all'utilizzo.  


## Indice
- [Manuale Utente](#manuale-utente)
- [Manuale Progettista](#manuale-progettista)

# Manuale Utente

### 1. Introduzione
L'applicazione prevede la possibilità di creare gruppi di utenti per la condivisione di messaggi. 
L'ammissione alla chat è effettuata al primo avvio del programma, inviando al server una richiesta di login, inserendo username e password, mentre l'ingresso in un gruppo avviene solo su invito.
Il programma prevede la possibilità di girare su almeno due diverse piattaforme (Windows, MacOS).
Nella parte finale di questo documento, saranno presenti le prestazioni del sistema in termini di consumo di tempo di CPU e di dimensione dell'applicativo. Vengono anche generati i file log, riportando i dettagli sull'utilizzo della CPU ogni 2 minuti.
#### 1.1 Requisiti principali
Il sistema, quindi, deve prevedere:
- Creare conversazioni individuali o di gruppo.
- Inviare e ricevere messaggi in tempo reale.
- Poter leggere conversazioni passate. Questo è possibile grazie al login.
- Il programma deve poter girare su almeno due diverse piattaforme, noi avviamo optato per : Windows e MacOS.
- La creazione di log con i dettagli dell'utilizzo della CPU e una dimensione non troppo elevata del file applicativo.

#### 1.2 Requisiti tecnici 

**Sistema operativo** 
- Windows 10 o successivo.
- MacOS 12 o successivo.

**Connessione di rete**  
- Rete Wi-Fi generica.   

**Requisiti software**  
- Rust : ≥ 1.80+.
- Visual Studio Build Tools (C++ workload) su Windows mentre Xcode Command Line Tools su MacOS.

### 2. Installazione
In questa sezione vedremo come installare e far partire correttamente l'applicazione 

#### 2.1 Download e setup
- Scaricare l'applicazione dal Repository ufficiale: 
TODO AGGIUNGERE LINK
- Aprire il progetto in Visual Studio Code o in qualunque altra idee.
- Il progetto è suddiviso in due cartelle principali:
  - `client/` → cartella contenente Client  
  - `server/` → cartella contenente la logica di gestione delle risorse  

#### 2.2 Avvio e accesso
1. Avviare il server aprendo il terminale e usare i seguenti comandi in bash:
  - cd server
  - cargo run (questo comando installerà autonomamente tutte le librerie necessarie per il corretto funzionamento dell'applicazione)
2. Avviare il client aprendo un nuovo terminale, diverso da quello in cui si è avviato il client, e usare i seguenti comandi in bash:
  - cd client
  - cargo run (questo comando installerà autonomamente tutte le librerie necessarie per il corretto funzionamento dell'applicazione)
3. Inserire una delle seguenti credenziali:
  - username: `simone`, password: `password`
  - username: `alex`, password: `password`
  - username: `lorenzo`, password: `password`
  - username: `elia`, password: `password`


### 3. Funzionalità 

- **Autenticazione:** 
  - Login tramite credenziali
- **Messaggistica:** 
  - Scambio messaggi con altri client
  - Scambio messaggi all'interno di un gruppo
- **Gestione Gruppi:** 
  - Creazione gruppo
  - Abbandonare un gruppo
- **Monitoraggio CPU:** 
  - Logging utilizzo CPU e memoria

## Manuale del progettista

### 1. Struttura del Progetto
Il progetto è organizzato come un **Rust Workspace** suddiviso in quattro crate principali:

- **`protocol/`**
- **`server/`**
- **`client/`**
- **`hw-monitoring/`**

### 2. Architettura del sistema
TODO: AGGIUNGERE LA STRUTTURA DEL SISTEMA

### 3. Struttura dei componenti

#### 3.1 Frontend (client/) TODO SIMO AGGIUNGI QUELLO CHE MANCA
##### Gestione messaggi, gruppi

#### 3.2 Backend (server/) 
SCRIVERE COSA FANNO I VARI FILE TIPO MAIN.RS E SERVER.RS
#### 3.2.1 I componenti principali sono all'interno della cartella src/
##### Cartella contenente Database e API per interagire con il Database (db/)
Dentro questa cartella sono presenti le api principali per interagire con il database, divise per logica:
- `client.rs`: ottenere tutti i record riguardanti tutti i client registrati, autenticare il client, ottenere tutti e solo gli username degli utenti, ottenere l'id partendo dall'username e infine ottenere un record specifico di un utente partendo dall'id. TODO ELIA: NON SO SE AGGIUNGERE TUTTE LE FUNZIONI ANCHE QUELLE NON USATE
- `groups.rs`: creare un gruppo, aggiungere membri al gruppo, ottenere tutti i gruppi di appartenenza di uno specifico user, ottenere tutti i componenti di uno specifico gruppo, abbandonare il gruppo e infine ricevere il nome del gruppo partendo dall'id.
- `messages.rs`: ottenere tutti i messaggi scambiati da due client, salvare un messaggio nel DB e per ultimo prendere tutti i messaggi di un gruppo.
- `mod.rs`: si occupa semplicemente di inizializzare il pool tramite un api che verrà successivamente chiamata nel `main.rs`

#### 3.2.2 File `database1.sqlite`
Questo file contiene il database ed è suddiviso nel seguente modo:
- La struttura della tabella "clients" include le colonne : `id_client`, `nome_utente`, `password`, `salt`

#### 3.3 Gestione comunicazioni server-client (protocol/)
Questo file si occupa di definire le strutture dati necessarie per la corretta formattazione dei messaggi scambiati tra client-server e tra database-server:
- struct Message: serve per ottenere i messaggi dal database 
- struct MessageOut: TODOALEX PER CONFERMA
- struct GroupOut: ...
- struct ClientToServer: definisce la tipologia di comunicazione dal client al server (Broadcast, Dm, Join, Leave, GroupMsg, CreateGroup, GetChatMessages, GetGroupMessages, Login) 
- struct ServerToClient: definisce la tipologia di comunicazione dal server al client (Welcome, Dm, GroupCreated, Join, GroupMsg, UserLeft, UpdateLstClient, SendChatMessages, SendGroupMessages, SendUserGroups, LoginSuccess, LoginFailed, Sys, Err)

#### n.n Monitoraggio risorse hardware
**Struttura:** <br>
- Crate separato hw-monitoring con dipendenze: sysinfo, chrono, tokio, fs2
- Struct CpuMonitor che traccia nome processo, path log, e System di sysinfo
  
**Funzionamento:** <br>
  - **Inizializzazione** *(CpuMonitor::new)*: riceve il nome del processo a cui aggiunge il PID, definisce dove scrivere il log e crea l'oggetto che leggerà dati quali CPU e memoria dal sistema operativo, racchiuso in Arc < Mutex > per un async sicuro
  - **Monitoraggio** *(start_monitoring)*: funzione async che ogni 2 minuti fa refresh dei processi, legge il PID corrente che usa per ottenere la CPU usage e la memoria (fisica in RAM) del processo con quel PID
  - **Scrittura** *(write_to_log)*: crea la direcotry logs/ se non esiste e apre il file cpu_usage-log in modalità append. Utilizza un lock esclusivo (fs2::FileExt) per evitare race conditions, di modo che più processi possano scrive sullo stesso file
  
**Integrazione in server e client:** <br>
  - Dopo l'avvio del processo principale nel main.rs viene spawnato un task asincrono separato che monitora le risorse in background, questo per ogni nuova istanza di server o client avviata

### 4. Analisi e valutazione 
TODO METTERE GLI SCREENSHOT DEI LOG PER LE PRESTAZIONI, MAGARI VEDENDO CHE CON UN UTILIZZO DELLA GUI CLIENT AUMENTA L'USO DELLA CPU, OPPURE QUANDO SI INVIANO RISCHIESTE DA PROCESSARE AL SERVER AUMENTA L'USO PER IL SERVER

### 5. Interfaccia grafica
SCREENSHOT

### 6. Eseguibile
- Dimensione dell'eseguibile
- Piattaforme su cui può essere eseguito 
