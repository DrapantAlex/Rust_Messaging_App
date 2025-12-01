# Ruggine - App di Chat Testuale in Rust

**Ruggine** Descrizione


## Introduzione

Queso documento descrive il **Progetto 2.1 – Ruggine: App di Chat Testuale**, sviluppato per il corso di **Programmazione di sistema**. L'obiettivo di questo progetto è realizzare un'applicazione, dal titolo Ruggine, di tipo client/server per gestire una chat di scambio di messaggi testuali. La chat prevede la possibilità di creare gruppi di utenti per la condivisione di messaggi. 
L'ammissione alla chat è effettuata al primo avvio del programma, inviando al server una richiesta di login, inserendo username e password, mentre l'ingresso in un gruppo avviene solo su invito.
Il programma prevede la possibilità di girare su almeno 2 diverse piattaforme (Windows, MacOS).
Infine, nella parte finale del README, saranno presenti le prestazioni del sistema in termini di consumo di tempo di CPU e di dimensione dell'applicativo. Vengono anche generati i file log, riportando i dettagli sull'utilizzo della CPU ogni 2 minuti.


## Indice
- [Manuale Utente](#manuale-utente)
- [Manuale Progettista](#manuale-progettista)

# Manuale Utente

### 1 Introduzione
#### Requisiti principali

### 2 Installazione

#### 2.1 Download e setup

#### 2.2 Avvio e accesso

### Funzionalità

- **Autenticazione:** Login, gestione credenziali db
- **Messaggistica:** Scambio dei messaggi tra chat private e gruppi, protocol.rs
- **Gestione Gruppi:** Gruppi privati solo su invito
- **Monitoring & Logging:** Contenuto del file di log

### Flusso di utilizzo tipico

## Manuale del progettista

### Struttura del Progetto
Il progetto è organizzato come un **Rust Workspace** suddiviso in tre crate principali:

- **`protocol/`**
- **`server/`**
- **`client/`**

### Architettura del sistema


### Struttura dei componenti

#### Frontend (client/)
##### Gestione messaggi, gruppi

#### Backend (server/) 
come gestisce tutto, spawn del thread, gestione database...

#### Gestione comunicazioni server-client (protocol/)
descrizione anche del flusso dei dati

### Analisi e valutazione 

### Interfaccia grafica
Screenshots

### Eseguibile
- Dimensione dell'eseguibile
- Piattaforme su cui può essere eseguito 
