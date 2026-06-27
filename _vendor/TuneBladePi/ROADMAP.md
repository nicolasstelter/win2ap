# TuneBladePi — Roadmap & prompt d'amélioration

> **Comment utiliser ce fichier.** Ce document est à la fois une feuille de route et un
> **prompt prêt à coller**. Pour faire avancer le projet, ouvre une session Claude Code à la
> racine du repo et donne-lui une (ou plusieurs) section(s) ci‑dessous comme consigne. Chaque
> item est volontairement concret : fichier(s) concerné(s), ce qu'il faut faire, et critères
> d'acceptation. Travaille **section par section**, en gardant le build vert et en committant
> chaque amélioration séparément.

---

## 0. Contexte (ne pas perdre de vue)

TuneBladePi est un **émetteur AirPlay 1 / RAOP** pour Windows écrit en C# (.NET 8). Il capte
l'audio système (WASAPI loopback) ou une tonalité de test, l'encode en ALAC « non compressé »,
et le diffuse en RTP/UDP vers un **Raspberry Pi à IP fixe `192.168.129.12`** faisant tourner
**shairport-sync** (base moOde). Il pousse aussi les métadonnées « now playing » (titre, artiste,
album, pochette, progression) via le canal DMAP standard de shairport, que l'écran de la Pi
(`nowplaying.py`) interprète.

**Stack :** WPF + WPF‑UI 4.3.0 (Fluent/Mica, thème sombre), CommunityToolkit.Mvvm 8.4.2,
NAudio 2.3.0, GSMTC (WinRT, TFM `net8.0-windows10.0.19041.0`).

**Architecture (déjà en place) :**

| Couche | Fichiers clés |
|---|---|
| Façade session | `Core/AirPlay/AirPlaySession.cs`, `AirPlayState.cs` |
| RTSP (handshake TCP) | `Core/Rtsp/RtspClient.cs`, `RtspResponse.cs`, `DmapWriter.cs` |
| RTP audio + horloge | `Core/Rtp/RtpAudioSender.cs`, `ControlSyncService.cs`, `TimingService.cs`, `AlacEncoder.cs`, `BitWriter.cs`, `NtpTime.cs` |
| Capture audio | `Core/Audio/IAudioSource.cs`, `WasapiLoopbackSource.cs`, `TestToneSource.cs` |
| Métadonnées Windows | `Core/Metadata/SystemMediaMonitor.cs` (GSMTC), `TrackMetadata.cs` |
| Config | `Core/Configuration/StreamSettings.cs`, `SettingsStore.cs` |
| UI | `App/MainWindow.xaml(.cs)`, `App/ViewModels/MainViewModel.cs`, `App/Converters/*` |
| Outil de test | `tools/LiveTest/Program.cs` |

### Règles d'or (contraintes du projet)

1. **NE PAS modifier le code de la Pi.** Tout doit rester compatible shairport‑sync « tel quel »
   (canal métadonnées DMAP, RAOP non chiffré). C'est une exigence explicite de l'utilisateur.
2. Le build complet (`dotnet build TuneBladePi.slnx`) doit rester **0 erreur / 0 warning**.
3. Garder la séparation **Core (sans UI, testable)** vs **App (WPF)**. Aucune dépendance WPF
   dans Core.
4. Un **commit par fonctionnalité/correctif**, message en anglais comme l'historique existant.
5. UI : l'utilisateur veut **sombre + moderne + pro**. Les textes UI peuvent être en **français**
   (l'utilisateur est francophone) ; le code et les commentaires restent en anglais.
6. Tester en réel quand c'est possible :
   `dotnet run --project tools/LiveTest/LiveTest.csproj -- 192.168.129.12 6`.

### Légende des priorités

- **P0** — Bug réel ou risque de plantage / mauvaise expérience immédiate. À faire en premier.
- **P1** — Forte valeur (fonctionnalité attendue ou robustesse importante).
- **P2** — Polish, confort, « nice to have ».

---

## 1. Bugs & robustesse — prévention (P0 en priorité)

> Ce sont des défauts identifiés en lisant le code actuel. À traiter avant d'ajouter des
> fonctionnalités.

### 1.1 — `IPAddress.Parse` plante sur un hostname ou une saisie invalide **(P0)**
- **Où :** `AirPlaySession.ConnectAsync` (`var host = IPAddress.Parse(_settings.ReceiverHost);`)
  et `RtspClient.ConnectAsync` (`IPAddress.Parse(_host)`).
- **Problème :** si l'utilisateur tape `raspberrypi.local`, `pi`, une IP mal formée ou laisse un
  espace, `Parse` lève une exception. Elle est attrapée plus haut mais affichée brute, et aucune
  résolution DNS n'est tentée.
- **À faire :** ajouter une résolution robuste : `IPAddress.TryParse` d'abord, sinon
  `Dns.GetHostAddressesAsync` (préférer une adresse IPv4), avec timeout. Message clair si échec
  (« Hôte introuvable : … »). Réutiliser l'adresse résolue partout (la passer à `RtspClient`).
- **Acceptation :** saisir un hostname résolvable fonctionne ; une saisie invalide donne un
  message lisible, pas une stack trace, et l'état repasse `Disconnected`/`Error` proprement.

### 1.2 — Aucun timeout de connexion TCP **(P0)**
- **Où :** `RtspClient.ConnectAsync` → `_tcp.ConnectAsync(...)`.
- **Problème :** si la Pi est éteinte/injoignable, le `connect` peut bloquer ~20 s (défaut OS),
  UI figée en « Connecting… » sans recours.
- **À faire :** appliquer un timeout (ex. 5 s) via `CancellationTokenSource` lié au `ct`, et
  remonter un message « Connexion à {host}:{port} expirée ».
- **Acceptation :** Pi éteinte → échec en ≤ 5 s avec message clair.

### 1.3 — Aucun timeout de lecture RTSP **(P0)**
- **Où :** `RtspClient.ReadResponseAsync` (lecture octet par octet, sans deadline).
- **Problème :** si la Pi accepte le TCP mais ne répond pas (process bloqué), l'`await` ne se
  termine jamais → session coincée.
- **À faire :** wrapper chaque échange requête/réponse dans un timeout (CTS), et/ou poser
  `Socket.ReceiveTimeout`. Annuler proprement et passer en `Error`.

### 1.4 — Le bouton **Muet** n'éteint probablement pas le son **(P0 — à confirmer puis corriger)**
- **Où :** `MainViewModel.ToggleMute` met `VolumeDb = -144`, mais le `Slider` est borné
  `Minimum="-30"` dans `MainWindow.xaml`, avec un binding **TwoWay**.
- **Problème suspecté :** WPF *coerce* `Value` dans `[Min,Max]`, donc `-144` est ramené à `-30`
  et réécrit dans `VolumeDb` (TwoWay). De plus `OnVolumeDbChanged(-30)` voit `-30 > -144` et
  remet aussitôt `IsMuted = false`. Résultat : le label affiche « Muted » un instant mais le
  receiver reçoit `-30 dB`, pas le mute réel.
- **À faire :** découpler l'état « muet » de la valeur du slider. Options : garder la valeur du
  slider intacte et envoyer séparément `SetVolumeAsync(-144)` au receiver quand muet (sans
  toucher `VolumeDb`), ou utiliser une propriété `EffectiveVolumeDb` distincte de la position du
  slider. Vérifier le comportement réel d'abord (log de la valeur envoyée).
- **Acceptation :** Muet → le receiver reçoit bien `-144` ; démuet → restaure exactement la
  valeur précédente ; le slider ne « saute » pas.

### 1.5 — Aucune détection de coupure du flux côté réseau **(P0)**
- **Où :** `RtpAudioSender.PumpLoop` (`catch (SocketException) { }` silencieux) +
  `TimingService` (compte les requêtes mais personne ne réagit à leur absence).
- **Problème :** si la Pi disparaît en cours de stream (Wi‑Fi, reboot), l'app continue d'émettre
  de l'UDP « dans le vide » indéfiniment ; l'état reste `Streaming`. Rien ne déclenche la
  reconnexion automatique car aucune exception ne remonte.
- **À faire :** **watchdog de liveness** basé sur `TimingService.RequestsReceived` : si aucune
  requête de timing reçue depuis N secondes (ex. 5–8 s) alors qu'on est `Streaming`, déclarer le
  lien mort → `Error`/`Disconnected` → laisser l'auto‑reconnect agir. Exposer le `DateTime` de
  la dernière requête depuis `TimingService`.
- **Acceptation :** débrancher/rebooter la Pi pendant un stream → l'app détecte la perte en
  quelques secondes et (si activé) se reconnecte.

### 1.6 — `Dispose()` synchrone sur de l'async → risque de blocage UI **(P1)**
- **Où :** `AirPlaySession.Dispose()` fait `DisconnectAsync().GetAwaiter().GetResult()`.
- **Problème :** appelé sur le thread UI (ou avec contexte capturé), peut bloquer/deadlock ; en
  plus `Stop()` des services fait des `Thread.Join` (300–500 ms) qui gèlent l'UI.
- **À faire :** privilégier un `DisconnectAsync` explicite (déjà appelé par le VM), et faire en
  sorte que `Dispose` n'attende pas sur le thread UI (ex. `ConfigureAwait(false)` partout dans
  le chemin de teardown, ou pattern `IAsyncDisposable`). S'assurer que la fermeture de la fenêtre
  déclenche un disconnect propre (hook `Closing`).

### 1.7 — Gestionnaires d'exceptions non gérées absents **(P1)**
- **Où :** `App.xaml.cs` est vide.
- **À faire :** ajouter `DispatcherUnhandledException`, `AppDomain.CurrentDomain.UnhandledException`
  et `TaskScheduler.UnobservedTaskException` → logguer + boîte de dialogue WPF‑UI conviviale au
  lieu d'un crash silencieux. Écrire la trace dans un fichier log (cf. §7.4).

### 1.8 — Garde « instance unique » **(P1)**
- **Problème :** lancer deux fois l'app = deux émetteurs qui se battent pour la même session
  RAOP et le même port de timing.
- **À faire :** `Mutex` nommé au démarrage ; si déjà lancé, ramener la fenêtre existante au
  premier plan et quitter.

### 1.9 — Fire‑and‑forget non observés **(P2)**
- **Où :** nombreux `_ = XxxAsync()` (`PushProgressAsync`, `RefreshAsync`, `AutoReconnectAsync`,
  `OnMediaChanged`).
- **À faire :** helper `SafeFireAndForget` qui loggue toute exception, pour éviter de masquer
  des erreurs. (Beaucoup sont déjà try/catch en interne — vérifier la couverture.)

### 1.10 — Tearing potentiel sur compteurs partagés **(P2)**
- **Où :** `RtpAudioSender.PacketsSent` (`long` non volatile) écrit sur le thread audio, lu sur
  le thread UI (`OnUiTick`).
- **À faire :** `Interlocked.Increment` / `Volatile.Read`, ou accepter (x64). Faible risque mais
  trivial à durcir.

### 1.11 — Reconnexion auto trop naïve **(P1)**
- **Où :** `MainViewModel.AutoReconnectAsync` (délai fixe 3 s, illimité).
- **À faire :** **backoff exponentiel** (3 s → 6 → 12 …, plafonné ~30 s), compteur de tentatives
  visible dans l'UI (« Reconnexion… tentative 3 »), et bouton **Annuler**. Stopper après un
  plafond raisonnable ou laisser tourner mais en l'affichant.

---

## 2. Réseau & protocole RAOP — fonctionnement interne (P1)

### 2.1 — Découverte des receivers via mDNS / Bonjour **(P1, gros gain UX)**
- **Problème :** l'IP est saisie à la main. Les vrais émetteurs AirPlay découvrent les services
  `_raop._tcp` sur le réseau.
- **À faire :** ajouter une découverte mDNS (NuGet `Makaretu.Dns` ou `Zeroconf`) qui liste les
  receivers `_raop._tcp.local` avec nom + IP + port, et une **liste déroulante** dans l'UI pour
  choisir (tout en gardant la saisie manuelle). Voir aussi §5/§6 (page « Appareils »).
- **Acceptation :** la Pi apparaît automatiquement dans la liste sans taper son IP.

### 2.2 — Gestion des demandes de retransmission (anti‑coupure Wi‑Fi) **(P1)**
- **Où :** `ControlSyncService` ignore explicitement les paquets de resend du receiver.
- **Problème :** sur Wi‑Fi un peu chargé, les pertes UDP provoquent des trous audio que
  shairport pourrait combler s'il pouvait redemander les paquets.
- **À faire :** garder un **ring buffer** des derniers paquets RTP émis (par n° de séquence) dans
  `RtpAudioSender`, écouter sur le socket de contrôle les requêtes de resend (type `0x55`,
  contient seq de départ + nombre), et réémettre les paquets demandés (avec l'en‑tête de resend
  approprié). C'est le levier #1 de qualité audio sur Wi‑Fi.
- **Acceptation :** sur réseau dégradé, nette réduction des micro‑coupures.

### 2.3 — Dérive d'horloge capture vs émission **(P1)**
- **Où :** `RtpAudioSender.PumpLoop` cadence sur `Stopwatch` (horloge murale) ;
  `WasapiLoopbackSource` resample 48 k→44,1 k et `BufferedWaveProvider` **jette en cas
  d'overflow** (`DiscardOnBufferOverflow = true`).
- **Problème :** la carte son et l'horloge d'émission n'avancent pas exactement au même rythme.
  Sur de longues sessions, le tampon se vide (silence/underrun) ou déborde (audio jeté) →
  désync lente / glitchs périodiques.
- **À faire :** surveiller `BufferedWaveProvider.BufferedDuration` et micro‑ajuster (resampling
  adaptatif, ou ajustement fin de la cadence d'émission) pour maintenir le tampon autour d'une
  cible. Exposer la profondeur du tampon en diagnostic.

### 2.4 — Sécuriser/valider la source des paquets de timing **(P2)**
- **Où :** `TimingService.Loop` répond à `IPAddress.Any` (au dernier expéditeur).
- **À faire :** ignorer les paquets dont la source n'est pas l'IP du receiver courant
  (anti‑bruit / petite mesure défensive).

### 2.5 — Vraie compression ALAC (optionnel) **(P2)**
- **Où :** `AlacEncoder` envoie du PCM verbatim (flag « uncompressed ») → ~1,4 Mbps.
- **À faire :** implémenter une vraie compression ALAC pour ~diviser par 2 la bande passante
  (utile en Wi‑Fi). Travail conséquent ; à peser face au gain réel sur un LAN.

### 2.6 — Multi‑room / multi‑receivers (optionnel) **(P2)**
- **Idée :** diffuser simultanément vers plusieurs receivers (plusieurs `AirPlaySession`
  partageant une source). Gros chantier ; backlog.

---

## 3. Audio — capture & qualité (P1)

### 3.1 — Choix du périphérique de capture **(P1)**
- **Où :** `WasapiLoopbackSource` prend toujours le **endpoint de rendu par défaut**.
- **À faire :** énumérer les périphériques de rendu (`MMDeviceEnumerator`) et permettre à
  l'utilisateur d'en choisir un (combo dans les réglages). Gérer le changement de périphérique
  par défaut à chaud (événement de NAudio) → réouvrir la capture.
- **Acceptation :** on peut capter une sortie précise (ex. « Casque » vs « HP »).

### 3.2 — Downmix surround correct **(P1, bug qualité)**
- **Où :** `StereoFromMultiChannel` prend bêtement les canaux 0 et 1 et **jette le reste**
  (dont le canal central = dialogues).
- **À faire :** vrai downmix ITU : `L' = L + 0.707·C + 0.707·LS`, `R' = R + 0.707·C + 0.707·RS`
  (avec normalisation anti‑clipping). Au minimum réintégrer le canal central.
- **Acceptation :** un contenu 5.1 garde la voix/dialogue audible en stéréo.

### 3.3 — Détection de silence → pause automatique **(P1)**
- **Problème :** quand rien ne joue, l'app envoie du **silence** en continu (bande passante
  gaspillée, la Pi reste « en lecture »).
- **À faire :** détecter un silence prolongé (via les peaks déjà calculés dans `ComputePeaks`) →
  passer en pause (stopper l'émission RTP + envoyer l'état pause/`pend` à la Pi, cf. §4.1), et
  reprendre dès qu'un signal réapparaît. Paramétrable (seuil + délai).
- **Acceptation :** musique en pause sur Windows → la Pi affiche « en pause », l'émission cesse,
  et reprend instantanément à la lecture.

### 3.4 — DSP optionnel (EQ / normalisation / ReplayGain) **(P2)**
- **Idée :** chaîne DSP simple optionnelle (gain de pré‑ampli, normalisation douce). Backlog.

---

## 4. Métadonnées vers la Pi — « interpréter le son actuel » (P1)

> L'utilisateur veut que la Pi reflète **en direct** ce qui joue. Le texte/pochette/progression
> marchent déjà ; il manque surtout l'**état lecture/pause**.

### 4.1 — Forwarder l'état Lecture/Pause/Stop **(P1)**
- **Où :** `TrackMetadata.IsPlaying` existe mais n'est **jamais** transmis. `AirPlaySession`
  n'envoie pas `pbeg`/`prsm` (play) ni `pend`/`paus`/`pfls` (stop/pause), que `nowplaying.py`
  sait interpréter.
- **À faire :** ajouter à `RtspClient` un envoi d'état de lecture (via le canal DMAP/ssnc
  approprié, ou les codes `pbeg`/`pend`), et l'appeler depuis `AirPlaySession.OnMediaChanged`
  quand `IsPlaying` change. Coupler à la pause automatique (§3.3).
- **Acceptation :** play/pause sur Windows se reflète à l'écran de la Pi.

### 4.2 — Redimensionner la pochette avant envoi **(P1)**
- **Où :** `SystemMediaMonitor.ReadThumbnailAsync` accepte jusqu'à **4 Mo** ; `PushMetadataAsync`
  envoie l'image telle quelle.
- **Problème :** l'écran de la Pi est petit ; envoyer 4 Mo coûte de la latence/bande passante.
- **À faire :** redimensionner/recompresser la pochette (ex. max 600 px, JPEG qualité ~85) côté
  Windows avant `SendArtworkAsync`. Garder le ratio. (Attention : Core ne doit pas dépendre de
  WPF — utiliser `System.Drawing`/`ImageSharp` ou faire le resize côté App avant de pousser.)
- **Acceptation :** pochette nette sur la Pi, payload réduit (≤ ~100–200 Ko).

### 4.3 — Anti‑renvoi de pochette plus robuste **(P2)**
- **Où :** `PushMetadataAsync` compare la pochette par `ReferenceEquals` au dernier tableau.
- **Problème :** si la même image revient dans un **nouveau** tableau (re‑fetch), elle est
  renvoyée inutilement.
- **À faire :** comparer par hash (ex. SHA‑1 court) ou par (longueur + quelques octets).

### 4.4 — Enrichir les métadonnées **(P2)**
- **Idée :** envoyer aussi genre, n° de piste, identifiant persistant (`mper`) si dispo via
  GSMTC. Utile si l'affichage Pi évolue.

### 4.5 — Coalescer la rafale d'événements GSMTC **(P2)**
- **Où :** `SystemMediaMonitor` : `MediaPropertiesChanged` + `PlaybackInfoChanged` +
  `TimelinePropertiesChanged` déclenchent chacun `RefreshAsync` (donc plusieurs lectures de
  vignette quasi simultanées).
- **À faire :** debounce (~150–250 ms) pour ne garder qu'un refresh par rafale.

---

## 5. Connexion & diagnostic — lever les pièges (P0/P1)

### 5.1 — Intégrer la configuration du pare‑feu **(P0 — piège #1 en conditions réelles)**
- **Contexte :** le flux est **silencieux** si le Pare‑feu Windows bloque l'UDP entrant des
  requêtes de timing (cause racine déjà rencontrée). Le script `tools/Setup-Firewall.ps1` existe
  mais reste invisible pour un utilisateur normal.
- **À faire :** au démarrage du stream, si **aucune requête de timing** n'est reçue après ~3 s
  (`TimingService.RequestsReceived == 0`) alors qu'on est `Streaming`, afficher une **bannière
  d'alerte** dans l'UI : « L'audio ne joue pas : le Pare‑feu Windows bloque peut‑être la
  réception. [Ajouter la règle] ». Le bouton lance la création de règle (élévation UAC, logique
  de `Setup-Firewall.ps1`, portée à l'IP du receiver). Idéalement, détecter aussi l'état de la
  règle au lancement.
- **Acceptation :** un nouvel utilisateur sans config pare‑feu est guidé en un clic, sans avoir à
  connaître le problème.

### 5.2 — Bouton « Tester la connexion » **(P1)**
- **À faire :** un bouton qui (a) résout l'hôte, (b) teste l'ouverture du port RTSP (TCP
  connect), (c) éventuellement un ping, et renvoie un diagnostic clair (« Port 5000 fermé »,
  « Hôte injoignable », « OK »). Sans lancer le stream.

### 5.3 — Messages d'erreur conviviaux **(P1)**
- **Où :** `AirPlaySession` remonte le `ex.Message` brut (souvent du jargon socket).
- **À faire :** mapper les erreurs fréquentes (timeout, refus de connexion, hôte introuvable,
  ANNOUNCE/SETUP refusé) vers des messages actionnables en français. Garder le détail technique
  dans le log.

---

## 6. UX — confort & usage quotidien (P1)

### 6.1 — Icône de notification (tray) + minimiser dans la zone de notif **(P1, très demandé pour ce type d'app)**
- **À faire :** icône systray avec menu (Connecter/Déconnecter, volume, muet, ouvrir, quitter),
  option « réduire dans la zone de notification » et « démarrer réduit ». Pour un streamer
  « pose‑et‑oublie », c'est un gros plus.

### 6.2 — Connexion automatique au lancement **(P1)**
- **À faire :** option « se reconnecter au dernier appareil au démarrage » + « démarrer avec
  Windows » (clé Run ou tâche planifiée). `StreamSettings` a déjà la persistance JSON.

### 6.3 — Bouton Connexion unique (toggle) **(P2)**
- **Où :** `MainWindow.xaml` a deux boutons Connect/Disconnect.
- **À faire :** un seul bouton dont le libellé/icône reflète l'état (Connecter ↔ Déconnecter),
  avec état « Connexion… » désactivé. Plus lisible.

### 6.4 — Journal d'activité utilisable **(P1)**
- **Où :** `MainWindow.xaml` → `ListView` brut lié à `LogLines`.
- **À faire :** auto‑scroll vers le bas, bouton **Copier**, **Effacer**, **Enregistrer dans un
  fichier**, filtrage par niveau, et coloration (info/avertissement/erreur). Introduire des
  niveaux de log dans le `Log` du Core.

### 6.5 — Notifications toast **(P2)**
- **À faire :** toast Windows « Connecté à {appareil} » / « Connexion perdue, reconnexion… ».

### 6.6 — Réglages : validation inline + aide **(P1)**
- **Où :** champs IP/port/latence dans `MainWindow.xaml` (aucune validation).
- **À faire :** validation à la frappe (IP/port valides → bordure rouge + message sinon),
  `INotifyDataErrorInfo` côté VM, et **tooltips** explicatifs (c'est quoi la latence ? la
  tonalité de test ?). Bloquer Connect tant que la saisie est invalide.

### 6.7 — Accès rapides **(P2)**
- **À faire :** « Ouvrir le fichier de réglages », « Réinitialiser les réglages », « Ouvrir le
  dossier de logs », touches média globales (lecture/pause), molette sur le slider de volume.

---

## 7. Design UI — sombre, moderne, pro (P1/P2)

### 7.1 — Navigation à plusieurs pages **(P2)**
- **À faire :** remplacer la colonne unique scrollable par un `ui:NavigationView` (WPF‑UI) :
  **Lecture en cours** / **Appareils** (cf. mDNS §2.1) / **Réglages** / **Journal**. Sensation
  plus « application » qu'« écran unique ».

### 7.2 — Fond pochette floutée + accent dynamique **(P2, effet « waouh »)**
- **À faire :** dans le hero « now playing », afficher la pochette **floutée/assombrie** en
  arrière‑plan et dériver la **couleur d'accent** de la pochette (comme l'écran de la Pi), pour
  un rendu cohérent et premium. Mettre à jour `Wpf.Ui` `ApplicationAccentColorManager` ou les
  brushes d'accent.

### 7.3 — VU‑mètres premium **(P2)**
- **Où :** `MainWindow.xaml` utilise de simples `ProgressBar` liées à `PeakLeft/PeakRight`.
- **À faire :** VU stéréo custom : dégradé vert→jaune→rouge, **peak‑hold** (petite barre qui
  retombe), graduations dB, voire corrélation stéréo. `RtpAudioSender.ComputePeaks` fournit déjà
  les niveaux (attaque rapide / release lent) ; exposer aussi un peak‑hold.

### 7.4 — Branding : icône d'app + fenêtre **(P1)**
- **À faire :** créer une icône (`.ico`) et la déclarer (`ApplicationIcon` dans le csproj +
  `Icon` de la fenêtre). Aujourd'hui c'est l'icône .NET par défaut dans la barre des tâches.

### 7.5 — Bascule de thème Clair/Sombre/Système **(P2)**
- **Où :** `App.xaml` force `Theme="Dark"`.
- **À faire :** réglage Clair/Sombre/Système (WPF‑UI `ApplicationThemeManager.Apply`), persisté.
  (Par défaut sombre, conformément à la demande.)

### 7.6 — Internationalisation (FR/EN) **(P2)**
- **À faire :** externaliser les chaînes UI en `.resx` (fr + en), suivre la culture système.
  L'utilisateur étant francophone, fournir au minimum une UI **française** complète.

### 7.7 — État vide illustré + responsive **(P2)**
- **À faire :** un visuel/illustration pour « Aucun média détecté » (pas juste du texte), et
  vérifier le rendu aux petites hauteurs (les cartes se tassent sous ~600 px).

### 7.8 — Accessibilité **(P2)**
- **À faire :** `AutomationProperties.Name` sur les contrôles clés, navigation clavier complète,
  contraste suffisant, support High‑Contrast. (Cf. aussi tests d'accessibilité §8.)

---

## 8. Tests & qualité de code (P1)

### 8.1 — Projet de tests unitaires **(P1)**
- **Problème :** il n'existe qu'un harnais live (`tools/LiveTest`), aucun test unitaire.
- **À faire :** ajouter `tests/TuneBladePi.Core.Tests` (xUnit) couvrant la logique pure :
  - `DmapWriter.BuildMetadata` : layout d'octets exact (tags `minm`/`asar`/`asal`, longueurs BE).
  - `AlacEncoder.Encode` : disposition binaire (en‑tête de bits, PCM big‑endian, end tag), et
    `MaxFrameSize`.
  - `NtpTime` : round‑trip écriture/relecture.
  - `SettingsStore` : round‑trip JSON + fallback sur fichier corrompu.
  - `MainViewModel.FriendlySource` (déplacer la logique dans Core si besoin pour la tester).
  - `RtspResponse`/parsing d'en‑têtes (extraire un parseur testable de `RtspClient`).
  - `ComputePeaks` : attaque/release, mono vs stéréo.
- **Acceptation :** `dotnet test` vert, intégré au build.

### 8.2 — Analyzers & style **(P2)**
- **À faire :** `.editorconfig`, activer les analyzers .NET, `TreatWarningsAsErrors` en CI,
  nullable déjà activé (bien). Uniformiser le style.

### 8.3 — Revue de concurrence **(P1)**
- **À faire :** auditer les accès partagés VM↔session (cycle de vie `_session`, lecture des
  compteurs sur le thread UI, réentrance Connect/AutoReconnect). Protéger par un verrou clair ou
  documenter l'affinité de thread.

---

## 9. Packaging, CI & distribution (P1/P2)

### 9.1 — Intégration continue GitHub Actions **(P1)**
- **À faire :** workflow `build + test` sur push/PR (Windows runner). Repo de l'utilisateur :
  github.com/guinic.

### 9.2 — Publication self‑contained + installeur **(P1)**
- **À faire :** profil de publication single‑file self‑contained (`win-x64`, éventuellement
  ReadyToRun/trim prudent vu WPF). Puis un installeur/auto‑update (MSIX, ou Velopack/Squirrel)
  pour livrer des releases GitHub. Voir aussi les skills WinUI packaging si migration future.

### 9.3 — Signature de code **(P2)**
- **À faire :** signer le binaire/installeur (certificat) pour éviter les avertissements
  SmartScreen.

### 9.4 — Documentation **(P1)**
- **À faire :** un `README.md` (le repo n'en a aucun) : but du projet, prérequis (la **règle
  pare‑feu** !), comment lancer/configurer, comment tester avec `LiveTest`, schéma d'architecture.
  Ajouter un écran « À propos » avec la version.

---

## 10. Ordre conseillé d'exécution

1. **§1 (P0)** : 1.1 → 1.5 (parsing/timeouts/mute/watchdog) puis **§5.1** (bannière pare‑feu).
   → Ce sont les vrais bugs qui cassent l'expérience « ça marche pas et on ne sait pas pourquoi ».
2. **§4.1 + §3.3** : play/pause forwardé + pause auto sur silence (le cœur de « la Pi interprète
   le son actuel »).
3. **§1.6, §1.7, §1.11** : teardown propre, crash handlers, backoff de reconnexion.
4. **§2.1** : découverte mDNS + **§6.1** tray → l'app devient « grand public ».
5. **§4.2, §3.1, §3.2** : pochette redimensionnée, choix du périphérique, downmix correct.
6. **§7.4, §6.4, §6.6** : icône, journal utilisable, validation des réglages.
7. **§2.2, §2.3** : anti‑coupure Wi‑Fi (resend) + anti‑dérive d'horloge (qualité audio long terme).
8. **§8** : tests unitaires + audit concurrence.
9. **§7.1, §7.2, §7.3, §7.5, §7.6** : polish visuel (nav, fond pochette, VU premium, thème, i18n).
10. **§9** : CI, packaging, installeur, README.

> **Rappel :** un commit par item, build vert à chaque étape, et tester en réel contre
> `192.168.129.12` dès que l'item touche au réseau/audio/métadonnées. Ne jamais modifier la Pi.
