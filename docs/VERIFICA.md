# Verifica tecnica · anteprima 0.1.0

## Scelte

Workspace Rust a pacchetto unico con libreria per modello, configurazione, Shell e renderer. Rust 1.100.1, Cargo.lock per le versioni esatte. Consultati wgpu 31.0.1 e windows 0.101.0. La variante [CompositionVisual](https://docs.rs/wgpu/31.0.1/wgpu/enum.SurfaceTargetUnsafe.html) usa un puntatore COM valido e richiede gestione esplicita della durata. Il percorso adottato usa windows-rs 0.62.2, compilato e provato localmente, e [DXGI per DirectComposition](https://learn.microsoft.com/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgifactory2-createswapchainforcomposition). Evita il runtime wgpu e un ulteriore strato di interop. Non è stato misurato un vantaggio rispetto a DX12. HLSL incorporato e compilato all’inizializzazione, BGRA premoltiplicato SDR, due buffer e vista riusata. Lente e bloom analitici, nessuna acquisizione. La texture del wallpaper richiederebbe mappatura per monitor, slideshow, modalità di riempimento e sincronizzazione. Non riprodurrebbe icone o wallpaper dinamici.

Finestra tool non attivante in fondo allo z-order, regione ellittica. Nessun reparenting a WorkerW o Progman. Non sostituisce la Shell. Gli angoli sono esclusi, l’area circolare interna resta interattiva anche nei punti quasi trasparenti. Possibili limiti con Mostra desktop, shell diverse, desktop virtuali, finestre sovrapposte o composizione HDR. Il controllo di occlusione cerca una singola finestra coprente. Gli eventi WinEvent sono fuori processo senza iniezione. Notifiche WTS, alimentazione, DPI, TaskbarCreated e Shell. Una perdita del dispositivo in draw comporta un tentativo di ricostruzione.

La massa logaritmica è interpolata sui diametri di riferimento, con smorzamento temporale. La capacità manuale equipara il pieno a 1 TB prima dei pesi. Le variazioni aggregate distinguono crescita e calo, senza attribuire una causa certa. Auto ed eco preferiscono l’uscita del monitor al momento della creazione, integrated/dedicated usano gli estremi di VRAM dedicata come euristica. Se manca il nome richiesto viene tentata la scelta automatica. Nessuna stima energetica tra adattatori.

## Prove locali

Windows 11 x64, RTX 4070 Ti. Nove test ordinari, inclusa regressione di 1.000 cicli, shader compilati, serializzazione, monotonia e selezione GPU simulata. Tre prove opt-in eseguite separatamente con cargo test --lib NOME -- --ignored --nocapture. Le due prove di riciclo lasciano file temporanei nel cestino se ripetute.

- hardware_preview ha prodotto un BMP tramite GPU. Controllata anche l’anteprima dell’eseguibile.
- temporary_recycle ha evidenziato un falso negativo per COPYENGINE_S_DONT_PROCESS_CHILDREN. Corretto verificando HRESULT riuscito e oggetto risultante. Ripetizione superata.
- ole_roundtrip ha usato IDataObject reale e chiamate dirette al target, rifiuto Shift e rilascio di 8.192 byte. Notifiche nell’app separata da 19 a 20 elementi. Ripristinati soltanto i quattro file di prova tramite Shell e rimossi dal percorso temporaneo. Ritorno a 16 elementi e impulso negativo osservato. Nessuno svuotamento effettuato.

Il target usa [FOFX_RECYCLEONDELETE](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags), veto in PreDeleteItem senza flag di riciclo, verifica PostDeleteItem, controllo di annullamento e DROPEFFECT_NONE in uscita per evitare una seconda eliminazione. Non c’è un ramo di eliminazione permanente. I controlli sui percorsi non eliminano le corse con modifiche concorrenti. Restano da qualificare quota esaurita, criteri che disabilitano il cestino, file grandi, percorsi lunghi, cartelle complesse, file bloccati, annullamenti e successi parziali. Usare un ambiente isolato e dati sacrificabili per queste prove.

## Prestazioni osservate

Campioni di sviluppo, diametro 74 px. CPU normalizzata a tutti i processori logici, intervallo centrale di 10 s su esecuzioni di 15 s. Le misure sono prese durante lo sviluppo e non costituiscono garanzie sul pacchetto finale.

| Condizione | CPU | Working set | Private bytes | Thread | Handle iniziali/finali | Frame |
|---|---:|---:|---:|---:|---:|---:|
| Coperto, inclusa notifica Shell | 0,016% | 49,85 MiB | 54,93 MiB | 28 | 488/488 | 1 iniziale |
| Rendering forzato 8 FPS | 0,047% | 52,92 MiB | 55,86 MiB | 29 | 493/493 | 117 |

Compact, 117 frame in 15 s, primo frame a 374 ms. Durata CPU di draw incluso Present P50/P95/P99 pari a 0,998/2,435/2,932 ms. Non misura la latenza del display. Contatori GPU Process Memory del PID 10.289.152 byte dedicati e 704.512 condivisi. Esempi GPU Engine 3D 0,0267–0,0269%. Render forzato, senza gioco. In una transizione 83 frame in 1,29 s contro una richiesta di 165 FPS. SetTimer limita la cadenza. Profilo release 620.032 byte contro compact 553.472 a parità di sorgente intermedia. Scelto compact con thin LTO, un’unità e stripping. Il target di memoria privata non è raggiunto.

## Copertura residua

Non qualificati Windows 10, iGPU reale, HDR, RustyFiles, input fisico e trascinamento da Explorer, finestre e menu interattivi, riavvio Explorer, blocco sessione, sospensione, hotplug monitor, perdita GPU, registro di avvio e pannello icone. Non misurati ETW, risvegli CPU, energia, permanenza in P-state, frame time dei giochi e stabilità prolungata. Il campione breve degli handle non esclude leak. Mancano risoluzione dinamica, adattamento al carico GPU, pannello grafico con controlli singoli, ripristino globale, diagnostica completa e benchmark gaming. Workflow GitHub predisposto per avvio manuale.
