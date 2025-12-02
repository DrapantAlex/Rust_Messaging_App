# Ruggine - App di Chat Testuale in Rust

**Ruggine** Descrizione


## Introduzione

Queso documento descrive il **Progetto 2.1 – Ruggine: App di Chat Testuale**, sviluppato per il corso di **Programmazione di sistema**. L'obiettivo di questo progetto è realizzare un'applicazione, dal titolo Ruggine, di tipo client/server per gestire una chat di scambio di messaggi testuali. 

### Partecipanti al gruppo
- **Simone Columbaro – s...**  
- **Alex Drapant – s...**  
- **Lorenzo Brasolin – s349526**  
- **Elia – s...**  

La documentazione prodotta è articolata in più sezioni, ciascuna finalizzata a descrivere il progetto da punti di vista differenti: dalla progettazione all'utilizzo.  


## Indice
- [Manuale Utente](#manuale-utente)
- [Manuale Progettista](#manuale-progettista)

# Manuale Utente

### 1 Introduzione
La chat prevede la possibilità di creare gruppi di utenti per la condivisione di messaggi. 
L'ammissione alla chat è effettuata al primo avvio del programma, inviando al server una richiesta di login, inserendo username e password, mentre l'ingresso in un gruppo avviene solo su invito.
Il programma prevede la possibilità di girare su almeno due diverse piattaforme (Windows, MacOS).
Nella parte finale di questo documento, saranno presenti le prestazioni del sistema in termini di consumo di tempo di CPU e di dimensione dell'applicativo. Vengono anche generati i file log, riportando i dettagli sull'utilizzo della CPU ogni 2 minuti.
#### Requisiti principali
Il sistema, quindi deve prevedere:
- Creare conversazioni individuali o di gruppo.
- Inviare e ricevere messaggi in tempo reale.
- Poter leggere conversazioni passate. Questo è possibile grazie al login.
- Il programma deve poter girare su almeno due diverse piattaforme, noi avviamo optato per : Windows e MacOS.
- La creazione di log con i dettagli dell'utilizzo della CPU e una dimensione non troppo elevata del file applicativo.

#### Requisiti tecnici 

**Sistema operativo** 
- Windows 10 o successivo.
- MacOS 12 o successivo.

**Connessione di rete**  
- Rete Wi-Fi generica.   

**Requisiti software**  
- Rust : ≥ 1.80+.
- Visual Studio Build Tools (C++ workload) su Windows mentre Xcode Command Line Tools su MacOS.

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
