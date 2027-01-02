Universal Screens knowledge base, Italian. Same articles, ids and order as en.md; see en.md for the format. The app's interface is in English, so the names of its buttons and menus are kept as they appear on screen.

---
id: what-is-screens
group: Le basi
title: Che cos'è Universal Screens?
summary: Un telefono o un browser come telecomando, touchpad, specchio, controllo remoto o schermo in più per il tuo computer.
---
Universal Screens permette a un altro dispositivo di usare lo schermo, il mouse e la tastiera del tuo computer. È fatta di due parti.

- **L'host** gira sul computer che vuoi raggiungere: un Mac, un PC Windows o una macchina Linux. Mostra un codice QR e un PIN di 4 cifre, e accetta connessioni solo finché la sua finestra è aperta.
- **Un client** è il dispositivo da cui ti colleghi: l'app per il telefono, oppure un browser web su un altro dispositivo.

## Cosa puoi farci

- **Clicker:** un telecomando per presentazioni con i pulsanti avanti, indietro e schermo nero, e le anteprime delle tue slide.
- **Trackpad:** usa il telefono come touchpad per muovere il puntatore, toccare e scorrere.
- **Mirror:** guarda lo schermo del computer, senza controllarlo.
- **Remote control:** vedi lo schermo e controllalo con mouse e tastiera.
- **Second screen:** usa il telefono come schermo aggiuntivo. Su Windows serve un driver per display virtuali installato sul PC.

L'app per il telefono le offre tutte e cinque. Il client browser offre Remote control, Mirror e Clicker.

---
id: connecting
group: Le basi
title: Come mi collego al mio computer?
summary: Scansiona il codice QR, scegli un computer nelle vicinanze oppure digita il suo indirizzo e il PIN.
---
Avvia prima l'host sul computer. Il tuo dispositivo e il computer devono essere sulla stessa rete, a meno che tu non usi un codice remoto (vedi sotto).

## Scansiona il codice QR

Nell'app per il telefono, tocca **Scan to connect** e inquadra con la fotocamera il codice QR nella finestra dell'host. Il codice contiene l'indirizzo del computer e il PIN, quindi non devi digitare nulla. Può contenere anche la rete Wi-Fi del computer: su Android 10 e versioni successive, l'app chiede allora di collegarsi a quella rete, e prima Android mostra la propria richiesta di conferma.

## Computer nelle vicinanze

Finché la schermata di connessione è aperta, l'app per il telefono elenca gli host che trova sulla tua rete. Toccane uno e digita il suo PIN, che l'host mostra nella sua finestra.

## Inserimento manuale

Nell'app per il telefono, **Advanced** ha i campi per l'indirizzo dell'host (per esempio 192.168.1.20:9000) e il suo PIN. Il client browser li chiede nella sua pagina principale.

## Computer salvati

Ogni computer a cui ti colleghi viene salvato, così la volta dopo basta un tocco. Nell'app per il telefono puoi rinominare, nascondere o eliminare un computer salvato, e **Remember next time?** ti evita di scegliere la modalità.

## Da un'altra rete

**Advanced ▸ Remote access** nella finestra dell'host (Mac, Windows o Linux) ti dà un codice. Inseriscilo nel client browser sotto **Remote (across networks)**, insieme al PIN dell'host. La connessione passa dal server di inoltro di UNI·SIM, quindi aspettati più ritardo che sulla tua rete.

---
id: the-pin
group: Come funziona
title: A cosa serve il PIN?
summary: Associa un dispositivo all'host la prima volta. Consenti la connessione facile e il dispositivo torna senza.
---
Un dispositivo ha bisogno del PIN di 4 cifre dell'host la prima volta che si collega. Scansionando il codice QR viene inserito per te.

Il PIN dimostra che il tuo dispositivo può entrare, e la connessione non lo invia mai. L'unica eccezione è scansionare il codice QR di un host della versione 0.8 o precedente con un telefono che non ha l'app: lo spiega l'articolo su cosa esce dalla tua rete. Una volta associato un dispositivo, il dispositivo e l'host si ricordano a vicenda. Il computer chiede allora **Allow easy connect?** Se rispondi sì, da quel momento quel dispositivo si ricollega senza PIN, anche dopo che il PIN cambia. Se scegli **Not now**, gli servirà il PIN ogni volta. L'articolo sulla cifratura spiega come.

## Un PIN nuovo ogni volta

A meno che tu non scelga il tuo, l'host genera un PIN nuovo a ogni avvio, dal generatore sicuro di numeri casuali del computer. Su un Mac o un PC Windows, **Actions ▸ Regenerate PIN** ne sceglie subito uno nuovo.

## Scegliere il tuo

I dispositivi con connessione facile si ricollegano comunque senza PIN. Un PIN tuo serve se vuoi associare nuovi dispositivi senza leggerne uno nuovo sullo schermo, e per le app della versione 0.3 e precedenti, che chiedono ancora il PIN attuale ogni volta. Lo imposti con **Actions ▸ Use my own PIN** su un Mac o un PC Windows, oppure sotto **Settings** su Linux. È disattivato per impostazione predefinita. 0000 non è ammesso, perché nella connessione significa «nessun PIN». Un PIN scelto da te resta valido finché non lo cambi, per chiunque lo abbia scoperto.

## Dispositivi associati

**Actions ▸ Paired devices** su un Mac o un PC Windows, oppure sotto **Settings** su Linux, elenca i dispositivi associati al computer. Un segno di spunta indica la connessione facile: togli la spunta a un dispositivo e gli servirà di nuovo il PIN. **Forget all paired devices** costringe ognuno di loro a inserire di nuovo il PIN. Fallo se un telefono o un computer associato va perso, o non è più tuo. Ogni volta che un dispositivo si collega con la connessione facile, il computer lo segnala nella sua finestra e, su un Mac o un PC Windows, anche con una notifica. Fai clic su **Manage paired devices**, o sulla notifica, per aprire questo elenco.

Finché un dispositivo ha la connessione facile, chiudere la finestra su un Mac o un PC Windows lascia l'host in esecuzione (nel Dock su un Mac, ridotto a icona sulla barra delle applicazioni su Windows), e si avvia quando accedi al computer, così il telefono può collegarsi in qualsiasi momento. Due interruttori sotto **Paired devices** disattivano ciascuna di queste cose. Su Linux è lo stesso, con la finestra ridotta a icona.

## Tentativi sbagliati

I primi tre PIN sbagliati di fila non costano nulla, così un errore di battitura non ti blocca. Dopo, l'host smette di accettare connessioni per 1 secondo, poi 2, raddoppiando ogni volta fino a 5 minuti. Il PIN giusto azzera il conteggio, e lo stesso fa un'ora senza errori. La pausa vale per tutti: finché qualcuno continua a tentare, anche i tuoi dispositivi devono aspettare.

## Chi lo conosce

Chiunque abbia il PIN, o una foto del codice QR, può associare un dispositivo e controllare il computer. Solo tu puoi consentire la connessione facile, dal computer, quindi a un dispositivo che non hai consentito servirà di nuovo il PIN la volta successiva. Dopo aver condiviso lo schermo con qualcuno, genera un PIN nuovo e dimentica i dispositivi associati che non riconosci.

---
id: encryption
group: Come funziona
title: La connessione è cifrata?
summary: Sì, end-to-end. La connessione non invia mai il tuo PIN, e una registrazione della connessione non permette di ricavarlo.
---
Sì. Appena il tuo dispositivo raggiunge l'host, i due eseguono uno scambio iniziale del Noise Protocol Framework, un progetto pubblico per connessioni cifrate. Tutto ciò che segue viaggia nel tunnel cifrato: l'immagine dello schermo, e i tasti premuti e il testo.

## Il ruolo del PIN

La prima volta che un dispositivo si collega, si associa all'host con il PIN. L'associazione usa SPAKE2, uno scambio di chiavi autenticato da password: ciascun lato mescola il PIN in un nuovo scambio di chiavi, così i due possono dimostrare di conoscere lo stesso PIN senza inviarlo, né inviare nulla che si possa calcolare dal solo PIN. Chi registra la connessione non può usare la registrazione per indovinare il PIN. Chi tenta dal vivo ha un tentativo per connessione, e la pausa dell'host dopo i PIN sbagliati limita quei tentativi.

Durante l'associazione, l'host e il dispositivo si scambiano chiavi permanenti e si ricordano a vicenda. Una volta consentita la connessione facile, le connessioni successive usano quelle chiavi al posto del PIN, così il dispositivo si ricollega senza, e chi non ha una di quelle chiavi non può mettersi in mezzo alla connessione. Ogni connessione crea inoltre chiavi nuove e usa e getta, quindi una registrazione resta illeggibile anche se una chiave o il PIN vengono scoperti in seguito.

## Attraverso il server di inoltro

Con un codice remoto, la connessione passa dal server di inoltro di UNI·SIM. Il browser e l'host cifrano comunque end-to-end, quindi il server inoltra solo dati cifrati che non può leggere.

## Versioni precedenti

La versione 0.3 e le precedenti si associavano in un altro modo, con una chiave ricavata dal solo PIN. Chi registrava una di quelle connessioni poteva provare tutti i 10.000 PIN sulla registrazione e trovare il tuo. Gli host attuali fanno ancora entrare quelle app vecchie, così niente smette di funzionare, e registrano un avviso quando se ne collega una. Aggiornale.

Un'app attuale per telefono o computer non torna mai al vecchio metodo: se l'host è della versione 0.3 o precedente, ti chiede di aggiornarlo. Il client browser usa il vecchio metodo solo quando l'host dice di non saper fare altro, lo indica nel registro della sessione e non lo fa mai con un host a cui si è già associato con il metodo attuale. Le versioni precedenti alla cifratura si collegano senza, e anche questo compare nel registro.

## Per chi ama i dettagli tecnici

L'associazione esegue SPAKE2 (gruppo Ed25519) sul PIN, poi Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s con una chiave derivata dal risultato di SPAKE2 come chiave precondivisa. La riconnessione esegue Noise_XX_25519_ChaChaPoly_BLAKE2s con le chiavi memorizzate. La versione 0.3 e le precedenti usavano Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s con una chiave derivata dal PIN come chiave precondivisa.

---
id: what-leaves-your-network
group: Privacy e sicurezza
title: Cosa esce dalla tua rete?
summary: Il tuo schermo va solo al dispositivo abbinato. Ecco tutto il resto, e dove va.
---
Il tuo schermo non viene mai caricato su UNI·SIM. Sulla tua rete va direttamente dall'host al dispositivo che hai abbinato, e da nessun'altra parte.

## Cosa resta sulla tua rete

- L'immagine dello schermo, i tasti premuti e quello che fai con il mouse o al tocco.
- L'annuncio dell'host ai dispositivi vicini, che contiene il suo nome e la porta perché i telefoni sulla stessa rete possano elencarlo.
- L'elenco delle connessioni recenti dell'host, che puoi cancellare dal suo menu Actions.

## Cosa va a UNI·SIM, e quando

- **Il tuo Universal ID, se accedi.** L'articolo sull'accesso elenca esattamente cosa viene conservato.
- **L'accesso remoto.** Una sessione con codice remoto passa dal server di inoltro di UNI·SIM. È cifrata end-to-end, quindi il server non può leggerla.
- **Cast to a browser screen.** Quando l'app per il telefono comanda così una scheda del browser, i suoi comandi di touchpad e telecomando passano dallo stesso server. Sono protetti lungo il percorso, ma non sono cifrati end-to-end. Nessuna immagine del tuo schermo viene inviata.
- **Un conteggio giornaliero delle aperture, solo dal client browser.** La prima volta che usi il client browser in una giornata, aggiunge uno a un conteggio anonimo di quante volte Screens viene aperto quel giorno, come fa ogni app web della suite. Non invia alcun ID, mai il tuo account, e niente sul tuo schermo, sul tuo PIN o sui tuoi computer. Le app per il telefono e l'host non inviano alcun conteggio.

Su una rete senza connessione a Internet non viene inviato nulla di tutto questo, e Screens funziona esattamente allo stesso modo.

## Scansione con la fotocamera del telefono

Il codice QR dell'host è un indirizzo web. Se lo scansioni con la fotocamera del telefono e l'app non è installata, il browser apre quella pagina, e il sito riceve l'indirizzo locale dell'host. Se l'host è della versione 0.8 o precedente, il sito riceve anche il PIN. Dalla versione successiva, il PIN si trova nella parte dell'indirizzo che i browser non inviano mai. Una password Wi-Fi, se il codice ne contiene una, è sempre stata in quella parte.

---
id: signing-in
group: Privacy e sicurezza
title: A cosa serve accedere?
summary: È facoltativo. Con l'accesso puoi scegliere di sincronizzare i tuoi computer salvati, ma i PIN mai.
---
Per collegarti ai tuoi computer non serve nessun account. Accedere con il tuo Universal ID permette a un telefono o a un browser nuovo di conoscere già i tuoi computer, ma solo se scegli di sincronizzarli.

## Cosa viene sincronizzato

La sincronizzazione è disattivata finché non spunti **Sync saved computers to my account** nella finestra di accesso dell'app Android o del client browser. Il solo accesso non invia nessuno dei tuoi computer. Una volta attivata, per ogni computer salvato si tratta di:

- il suo indirizzo sulla tua rete
- il nome e il sistema operativo del computer
- il nome che gli hai dato, se c'è
- quando ti sei collegato l'ultima volta

Se elimini un computer salvato mentre la sincronizzazione è attiva, viene tolto anche dal tuo account. Togli la spunta e la sincronizzazione si ferma, e i tuoi computer salvati vengono eliminati dal tuo account; restano sul dispositivo.

## Cosa no

- **Il PIN.** L'accesso e la sincronizzazione non lo inviano mai, nemmeno cifrato. L'app per il telefono lo tiene sul telefono insieme a ogni computer salvato. Il client browser non lo salva affatto. Quello che un dispositivo conserva dopo l'associazione è la sua chiave e le chiavi dei computer a cui è associato, per ricollegarsi senza PIN. Restano sul dispositivo.
- Nell'app per il telefono, la modalità scelta e il fatto di aver nascosto un computer restano sul telefono.
- Niente che riguardi il tuo schermo.

## Sul computer

L'host accede solo per identificarti. Non ha un elenco di computer da sincronizzare, perché è lui stesso il computer: le sue connessioni recenti appartengono a quel computer, non a te. L'host non invia né il conteggio degli utenti né dati di utilizzo.

## Dove si creano gli account

Screens può accedere solo a un Universal ID che esiste già. Ne crei uno, gratis, su app.unisim.co.uk, così un indirizzo email scritto male non può mai creare un account per sbaglio.

---
id: email-code-sign-in
group: Privacy e sicurezza
title: Perché non c'è «Accedi con Google»?
summary: Screens ti fa accedere con un codice inviato via email, l'unico metodo che funziona in tutti i client.
---
Per accedere, digiti il tuo indirizzo email, ricevi un codice di 6 cifre e lo digiti. Non c'è nessuna password.

## Perché non Google

Il client browser si apre da un computer della tua rete, a un semplice indirizzo http://. Non può essere altrimenti: i browser impediscono a una pagina sicura https:// di aprire il tipo di connessione locale che il client usa per raggiungere l'host. Google consente il suo accesso solo su indirizzi web sicuri registrati in anticipo, e un indirizzo della rete di casa o dell'ufficio non potrà mai esserlo. Per questo Screens usa il codice via email ovunque: nell'app per il telefono, nel browser e sul computer.

## Dopo l'accesso

Resti collegato su quel dispositivo finché non esci. Se l'accesso non può più essere rinnovato, per esempio perché l'account è stato eliminato, l'app ti fa uscire su quel dispositivo. La connessione ai tuoi computer non dipende mai da questo.

---
id: saved-computers-file
group: Privacy e sicurezza
title: Come porto i miei computer salvati su un altro dispositivo?
summary: Accedi e sincronizzali, oppure salvali in un file e apri quel file sull'altro dispositivo. Il file non contiene mai i tuoi PIN.
---
Ci sono due modi, entrambi facoltativi. Con l'accesso al tuo Universal ID puoi sincronizzarli tra i tuoi dispositivi; l'articolo sull'accesso dice cosa viene conservato. Oppure, senza account, li sposti tu, in un file.

## Come fare

1. Sul dispositivo che li ha, scegli **Save saved computers to a file**. Nell'app Android si trova in Advanced; nel client browser, sotto le connessioni salvate.
2. Porta il file sull'altro dispositivo come preferisci: per email, con un archivio cloud o su una chiavetta USB.
3. Sull'altro dispositivo, scegli **Open a file of saved computers** e seleziona il file.

Aprire un file aggiunge i computer che non hai ancora. Un computer che hai già mantiene la tua copia, a meno che quella nel file non sia stata usata più di recente. Non viene cancellato niente. L'app Android e il client browser aprono l'uno i file dell'altro.

## Cosa c'è nel file

Per ogni computer salvato:

- il suo indirizzo sulla tua rete
- il nome e il sistema operativo del computer
- il nome che gli hai dato, se c'è
- quando ti sei collegato l'ultima volta

## Cosa no

- **Il PIN.** Non è mai nel file, nemmeno cifrato. L'app per il telefono lo tiene sul telefono insieme a ogni computer salvato. Il client browser non lo salva affatto. Quello che un dispositivo conserva dopo l'associazione è la sua chiave e le chiavi dei computer a cui è associato, per ricollegarsi senza PIN. Restano su quel dispositivo: la prima volta che ti colleghi da quello nuovo, quindi, digiti il PIN o scansioni il codice dell'host.
- Nell'app per il telefono, la modalità scelta e il fatto di aver nascosto un computer restano sul telefono.
- Niente che riguardi il tuo schermo.

Il file elenca comunque gli indirizzi dei computer della tua rete, quindi tienilo in un posto riservato.

## Sul computer

L'host non ha niente da spostare: le sue connessioni recenti appartengono a quel computer, non a te. Non invia né il conteggio degli utenti né dati di utilizzo.
