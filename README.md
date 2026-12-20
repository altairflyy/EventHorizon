# Event Horizon · 0.1.0 preview

Cestino animato per Windows x64. Estrai lo ZIP in una cartella scrivibile, avvia EventHorizon.exe e scopri il desktop. La posizione iniziale è (64, 64). Serve una GPU hardware Direct3D 11 con shader model 5. Il pacchetto è portatile, senza firma digitale. Mantieni disponibile l’icona originale durante la prova.

## Uso

- Trascina il buco nero per spostarlo. Doppio clic per aprire il cestino. Il menu destro contiene blocco posizione, pausa, impostazioni, diagnostica e uscita.
- Trascina da Explorer solo file locali su dischi fissi. In questa versione prova prima con dati sacrificabili. Il rilascio avvia una vera operazione di Windows. Shift e Ctrl vengono rifiutati. Al primo errore il gruppo si ferma. Verifica gli elementi nel cestino prima di riprovare.
- Ripristina dal cestino di Windows. Svuota cestino riguarda **tutte le unità** e usa le conferme della Shell.
- Impostazioni apre un editor TOML con cinque preset. Modifica i valori per un profilo personalizzato e premi Applica. Predefiniti reimposta anche la posizione. Per recuperare una finestra fuori schermo avvia `EventHorizon.exe --settings`.
- Avvio automatico gestisce, previa conferma, il valore EventHorizon nella chiave Run dell’utente. Disattivalo prima di spostare o rimuovere l’eseguibile. Icone desktop rimanda al pannello Windows per nascondere o ripristinare il Cestino. L’app non cambia autonomamente la visibilità dell’icona.
- Per disinstallare esci, ripristina le opzioni eventualmente cambiate e rimuovi la cartella portatile.

## Configurazione

Il file event-horizon.toml è salvato accanto all’eseguibile. Usare punti decimali. I preset sostituiscono i parametri, mantenendo posizione salvata, blocco e GPU. Con file illeggibile il programma usa i valori iniziali. Conserva una copia prima di modifiche manuali.

| Parametri | Significato |
|---|---|
| min, max, x, y | diametri logici scalati con DPI, posizione in pixel virtuali del desktop |
| alpha, beta, b0, n0, sensitivity | pesi di byte e numero, normalizzazioni, guadagno |
| capacity | capacità manuale complessiva in byte, zero per scala assoluta |
| gpu | auto, integrated, dedicated, eco o parte del nome DXGI |
| fps | limite nella transizione ordinaria. Inattivo fino a 8, interazione fino a 60, impulso fino al refresh richiesto. Eco limita a 15 |
| color, brightness, opacity, rotation | RGB normalizzato, luminosità, opacità, rotazione |
| quality, particles, lens, bloom | qualità da 0 a 3, quantità e intensità. 0 riduce il dettaglio |
| effects | somma dei bit disco 1, lente 2, anello 4, Doppler 8, alone 16, particelle 32, impulso 64 |
| debug, log_level | contorno di debug, 0 disattiva log, 1 eventi, da 2 anche dimensioni |
| gaming | include nella verifica di copertura anche finestre trasparenti in primo piano |

## Verifica e compilazione

Rust stable MSVC su Windows con Visual Studio Build Tools e Windows SDK. Esegui `./scripts/package.ps1` da PowerShell 7. Il workflow Windows è manuale. Per misurare usa `./scripts/measure.ps1` con desktop coperto e ripeti con `-Visible` per forzare il rendering. Se hai compilato solo compact, aggiungi `-Exe ./target/compact/EventHorizon.exe`. Chiudi prima il programma.

`--preview` crea preview.bmp renderizzando a 640 px su scacchiera, senza catturare lo schermo. `--benchmark` e `--bench-visible` terminano dopo circa 15 secondi. Il menu diagnostico salva diagnostic.txt con gli ultimi eventi. I log contengono quantità aggregate e modello GPU. Controllali prima di condividerli.

Consulta [Verifiche e limiti](VERIFICA.md) nello ZIP o [docs/VERIFICA.md](docs/VERIFICA.md) nel repository.
