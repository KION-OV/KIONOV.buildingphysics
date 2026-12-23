# KIONOV.buildingphysics

[Download](https://github.com/KION-OV/KIONOV.buildingphysics/releases/tag/v0.6.0) · [Codici SHA-256](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0/SHA256SUMS) · [Licenze](../THIRD_PARTY_NOTICES.md) · [Deutsch](README.md)

Verifica il codice SHA-256 dell’archivio prima di estrarlo. I pacchetti pubblici includono l’applicazione, il solutore e gli esempi. Per i progetti nativi di KIONOV.plan occorrono programmi separati. Per l’esportazione ufficiale servono ProCasaClima ed Excel su Windows. Questa versione preliminare non è certificata.

**0.6.0** · Nel [dossier](KlimaHaus.md#projektmappe-pläne-und-belege) usa **Apri riepilogo** per confrontare le varianti, consultare le tavole e verificare quali documenti mancano. Per il pavimento F2, conserva sia il progetto XLSM originale sia l’esportazione XLSX. In KIONOV su Windows usa **Confronta pavimento, clima e testi** per verificare i campi e le 8.760 ore della stazione. Dopo il salvataggio [controlla la reimportazione](KlimaHaus.md#bodenplatte-f2-und-mobilität-prüfen) su Windows o Linux. In **CasaClima → Calcolo → Verifica reimportazione** seleziona l’originale, il file XLSX e il progetto reimportato di A. Scegli [Confronta due importazioni](KlimaHaus.md#zwei-rückimporte-vergleichen) e aggiungi i file di B. Se hai importato due volte lo stesso file, attiva **Usa originale e XLSX di A**. In **Dati** puoi cercare una cella come `D20` e vedere come è cambiata la durata del calcolo economico. **Verifica solo A** e **Verifica solo B** aprono il dettaglio di ciascuna importazione. Con Esc torni al confronto. Lo studio resta invariato.

Da **CasaClima → Bilancio annuale → Freddo non coperto** puoi verificare [potenza e ore di calcolo del mese](KlimaHaus.md#monatliche-kühlleistung-nachprüfen). Per un refrigeratore elettrico la prova sulla cella J42 lascia invariati i dati del progetto.

In **Apri → Esempi CasaClima → Studi di progetto** trovi [Nature · FV, ventilazione e raffrescamento](KlimaHaus.md#nature-mit-mehr-zuluft-und-pv). Nel bilancio annuale scegli **Verifiche → Ricambio · unità 1 → Modifica portata**. Puoi provare un valore nella bozza e confermarlo con **Applica e verifica**. Nel bilancio annuale e nel PDF trovi insieme la [classe di calcolo e la classe invernale](KlimaHaus.md#gerätepunkt-und-winterklasse-vergleichen). La dicitura **A · Inverno B** indica che la classe invernale è B.

In [Nature · Zoccolo e posa A.11](KlimaHaus.md#nature-mit-sockel-und-einbau) la voce **Ponti termici** mostra come i 120 nodi di ogni variante entrano nel bilancio annuale. All’inizio a ogni nodo è assegnato il valore sostitutivo di 1 W/(mK). La verifica preliminare delle temperature non esclude alcun nodo dal bilancio. Su Windows e Linux puoi generare lo studio dall’esempio degli elementi con `--kh-nature-details-example`.

In **Apri → Esempi CasaClima → Anno meteo** puoi verificare un CSV locale per Bolzano e scegliere un anno UTC completo. Apri quindi l’esempio desiderato. Il [calcolo orario separato](KlimaHaus.md#wetterjahr-für-das-stundenmodell-wählen) usa le 8.760 o 8.784 ore selezionate per entrambe le varianti. La stazione di ProCasaClima per il bilancio annuale si sceglie separatamente.

In **CasaClima → Calcolo → ProCasaClima e XLSX → [Mostra corrispondenze](KlimaHaus.md#feldzuordnung-vor-dem-export)** puoi verificare quali dati hanno una cella di destinazione nota prima di esportarli. L’anteprima distingue il formato di Excel con 17 fogli da quello del launcher con 16. Per i progetti con dati sui costi usa **ESPORTA** in Excel. Crea un progetto vuoto nel launcher, aprilo in Excel e usa **IMPORTA**. Conserva il file XLSM originale per il confronto.

Dopo **Confronta XLSX e dati applicati → Verifica esportazione**, scegli [Confronta clima orario](KlimaHaus.md#stundenklima-beim-export-vergleichen) per vedere come cambiano i risultati annuali locali passando dal modello alla stazione selezionata. Il file XLSX non documenta il clima orario. Per verificare tutte le 8.760 ore confronta i file XLSM salvati prima e dopo l’importazione.

Su Windows, in **CasaClima → Calcolo → Confronto Excel** puoi scegliere [Calcola copia Excel](KlimaHaus.md#excel-kopie-aus-der-app-prüfen) anche se hai avviato l’app da PowerShell 7. La verifica richiede Excel e ProCasaClima 1.3.7. Il calcolo della copia avviene con le macro disattivate.

Dopo [IMPORTA con confronto originale](KlimaHaus.md#ergebnis-von-importa-lesen), la voce **Dati climatici orari** indica se ProCasaClima ha ricaricato la stazione. Dei 154 campi verificati puoi vedere quanti contengono valori, risultati vuoti o errori Excel. Apri **Celle interessate** per gli indirizzi. Controlla il progetto in Excel e salvalo nello stesso percorso. Scegli **Verifica importazione salvata** per confrontare i tre file senza selezionarli di nuovo. La dicitura **Nessun file di stazione verificato** indica che i dati orari coincidono con quelli del modello. La [verifica delle fonti](KlimaHaus.md#stundenquelle-beim-rückimport-prüfen) controlla i dati di entrambe le varianti rispetto al modello o al file della stazione.

Quali elementi incidono di più sull’ICC? In **CasaClima → Calcolo → Bilancio annuale → Bilancio ambientale → [ICC per prodotto](KlimaHaus.md#icc-nach-produkt)** trovi i contributi su 100 anni. Scegli un prodotto e poi uno strato per controllare quantità, sostituzioni e fonte dei dati. Il PDF riporta i tre contributi principali. Il file `Umweltbeitraege.csv` rimanda alle voci del computo.

Nel ramo di sviluppo puoi limitare [il ricambio notturno e l’ombreggiamento](KlimaHaus.md#sommerbetrieb-im-stundenmodell) ai mesi da maggio a settembre in **Locali e zone → Proprietà**. Le due opzioni sono indipendenti e riguardano il calcolo orario. In **CasaClima → Confronto → Ipotesi** vedi il numero di zone interessate.

In **CasaClima → Tavole → Superfici** seleziona **Volumi e solai** per verificare il volume lordo e il volume d’aria di ogni piano. Le tavole distinguono la proiezione orizzontale dalla superficie inclinata del tetto. **Involucro** mostra le pareti con le aperture. Puoi esportare le tavole in PDF e DXF oppure aprire una copia modificabile in KIONOV.plan.

**Alpha 12** · [Posa e prova triennale](Beispiel/Details12/README.md) · Avviare `Dettagli-posa.cmd` oppure `sh Linux/Dettagli-posa.sh`.

[Avvia 120 nodi](Tutti-nodi.cmd) · [Metodo e limiti](Anschlussfeuchte.md) · [Dati dei produttori](fixtures/Produkte.json)

[Finestre e basamento](Finestre-Basamento.cmd) · [Balcone](Balcone.cmd) · [Tampere](fixtures/Tampere/README.md)

[Umidità dei nodi](Umidita-nodi.cmd) · [Procedura e limiti](Anschlussfeuchte.md#italiano)

**[Casa con più tipi di parete](Elementi.cmd)** · [Anteprima della libreria](Einblick.html#Bauteilliste) · [Libreria condivisa](../Bibliothek/Bibliothek.md#italiano)

[Anteprima degli elementi](Einblick.html#Bauteilliste) · [Bilancio e stratigrafie in PDF](Beispiel/Bauteile/Italiano/Relazione-IT.pdf) · [Tutti gli strati](Beispiel/Bauteile/Italiano/Strati-IT.csv) · [Bande di ottava](Beispiel/Bauteile/Italiano/Dati-acustici-IT.csv)

Con **Elementi → Apri libreria** scegli pareti, solai, coperture, pavimenti a terra, porte e finestre. Nella variante B seleziona un elemento oppure un gruppo, poi **Assegna → Applica**. **Dati acustici** confronta sette ottave. In **Isolamento termico → Involucro** controlla il bilancio e in **Parete in dettaglio** il singolo profilo. L’esempio contiene 60 assegnazioni per variante e dati sintetici. Su Linux avvia `sh Elementi.sh`. Su Windows `Plan-und-Bauphysik.cmd --it` apre anche KIONOV.plan con la stessa copia di lavoro. I menu di Plan restano in tedesco.

[KIONOV.plan](Gemeinsames-Modell.md) · Su Windows trascina il file .kplan salvato su Plan-Suedtirol.cmd e salva lo studio .kionovbp. Riapri questo studio per ricevere le revisioni salvate. Su Linux con KIONOV-PlanReader usa `sh Plan-Suedtirol.sh Casa.kplan --it`. Senza il lettore aggiorna il file .bp-plan.json. Un normale JSON resta una copia statica. Risolvi i conflitti nel pannello di verifica e ripeti i calcoli interessati.


[Verifiche per l’Alto Adige](Suedtirol-IT-BZ.md) · [Importa da KIONOV.plan](Plan-Suedtirol.cmd)

Esporta il modello in formato JSON da Analisi. Su Windows apri il comando indicato e scegli il file. Su Linux usa `sh Plan-Suedtirol.sh Analisi.json --it`. Conferma il comune, le coordinate e l’orientamento. Verifica le trasmittanze importate e completa materiali, clima, orari e dati acustici. Salva il progetto con un nuovo nome. Lo studio segue automaticamente le revisioni salvate nei file .kplan con il lettore installato e nei file .bp-plan.json su entrambe le piattaforme. L’esportazione JSON ordinaria resta una copia statica.

Applicazione locale in Rust · **0.6.0** · [Deutsch](README.md) · [Anteprima](Einblick.html)

## Avvio

Per iniziare scarica il pacchetto per [Windows x86-64](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0/KIONOV.buildingphysics-0.6.0-Windows-x86_64.zip) oppure per [Linux x86-64](https://github.com/KION-OV/KIONOV.buildingphysics/releases/download/v0.6.0/KIONOV.buildingphysics-0.6.0-Linux-x86_64.tar.gz). Estrai l’intera cartella prima di avviare l’applicazione. Su Linux, nello stesso percorso del programma, `sh Esempio.sh` apre direttamente il progetto calcolato. Su Windows avvia **Avvia-IT.cmd** e apri il file [Haus-am-Hof-IT.kionovbp](Beispiel/Haus-am-Hof-IT.kionovbp) con **Ctrl+O**.

Nell’[anteprima locale](Einblick.html) seleziona **IT** per vedere 59 immagini dell’interfaccia italiana, incluse [pianta](Einblick.html#KH-Grundriss), [sezione](Einblick.html#KH-Schnitt) e [facciata](Einblick.html#KH-Fassade). Per modificare i dati apri l’applicazione Rust.

Su Windows apri `KIONOV-buildingphysics.exe` e seleziona **IT** in alto. Se il driver grafico non è compatibile, avvia [Grafik-ohne-OpenGL.cmd](Grafik-ohne-OpenGL.cmd) dalla stessa cartella. Per avviare direttamente in italiano puoi usare [Avvia-IT.cmd](Avvia-IT.cmd). Non è necessario installare Rust.

Se utilizzi la cartella **Linux** dei sorgenti, esegui `chmod +x KIONOV-buildingphysics` e poi `sh Start.sh --it`. L’eseguibile portatile disegna tramite la CPU e richiede una sessione X11 locale o Xwayland. L’avvio nelle due lingue è stato verificato in un ambiente isolato con Niri e Xwayland dell’immagine di prova di Grat. La sessione personale è rimasta inalterata. Per il calcolo igrotermico è incluso [Hygro3D, solutore 64](Hygro3D.md).

## Primo progetto

1. **Edificio** apre la casa di esempio. Trascina per ruotare il modello, usa la rotella per lo zoom e fai doppio clic per adattare la vista. Seleziona un locale, una parete o una finestra. Per trovare F-21 usa **Ctrl+K**.
2. **A** è il riferimento. Nella variante **B** la larghezza di F-21 passa da 2,00 a 2,20 m. L’area aumenta da 3,00 a 3,30 m². L’area opaca della parete W-05 scende da 22,80 a 22,50 m². B comprende anche altre modifiche. Per isolare un solo effetto duplica A e modifica esclusivamente il parametro da studiare.
3. In **Materiali** verifica gli strati dall’esterno verso l’interno. Puoi visualizzare le curve igrometriche e assegnare alla finitura interna riflessione luminosa e assorbimento acustico in bande d’ottava.
4. In **Sito e utilizzo** imposta Paese, territorio, comune, orientamento, data e tipo di intervento. In **Locali e zone** controlla i profili di occupazione, la ventilazione e le temperature. In **Dati climatici** carica una serie oraria locale in formato CSV e conferma l’associazione con il sito. Il [file di esempio](fixtures/Bozen-24h.csv) copre solo un giorno.
5. Le viste termiche mostrano stratigrafia, ponti termici, sezioni, griglia, isoterme e punti di misura. Per l’igrotermia apri [l’esempio già calcolato](Beispiel/Haus-am-Hof-IT.kionovbp) oppure apri [Igrotermia.cmd](Igrotermia.cmd) e scegli **Avvia simulazione**. Puoi interrompere il processo avviato dall’applicazione.
6. Energia e clima interno usano le stesse zone. Per luce naturale e acustica seleziona il locale. I sei ambiti acustici comprendono riverbero, isolamento ai rumori aerei, calpestio, impianti, rumore esterno e serramenti. I valori del [modello CSV](fixtures/Pruefdaten-Akustik.csv) sono ipotetici. Le serie mancanti escludono i percorsi interessati.
7. In **Varianti** confronta i risultati con A. **Controlli** segnala dati mancanti e risultati da aggiornare. **Verifiche** raccoglie i riferimenti e le questioni aperte. **Relazione** esporta PDF, CSV e JSON in una nuova cartella. [Apri la relazione di esempio](Beispiel/Italiano/Relazione-IT.pdf).

Con **Ctrl+N** crea un edificio di più locali e piani oppure un singolo elemento. Con **Ctrl+O** apri un progetto locale, un’esportazione di analisi `KIONOV.plan Studie 1` o un file pilota supportato. Salva il progetto con **Ctrl+S** in formato `.kionovbp`. **F1** mostra i percorsi, le fonti e l’opzione per ridurre le animazioni. **Esc** chiude il dialogo.

## Stato della verifica

La lingua dell’interfaccia è indipendente dal Paese del progetto. Germania, Austria e Italia hanno ciascuna 13 temi di verifica. Tutte le 39 combinazioni sono in attesa di valutazione tecnica. Nessuna relazione è un certificato o un’attestazione di conformità. I risultati dell’esempio dipendono da ipotesi e da un breve intervallo meteorologico. Non sono valori annuali. Il processo di validazione di Hygro3D prosegue separatamente.

Documentazione tecnica in tedesco disponibile in [Verfahren.md](Verfahren.md), [Pruefung.md](Pruefung.md) e [Architektur.md](Architektur.md).
