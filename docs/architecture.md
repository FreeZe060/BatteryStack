# Architecture de Voltine

Ce document explique comment l'appli est construite, pour qu'un nouveau développeur s'y retrouve en quelques minutes. Pour lancer le projet, voir le [README](../README.md).

## En une phrase

Un programme Rust tourne en permanence sans fenêtre : il lit les batteries toutes les minutes et met à jour une icône par appareil dans la zone de notification. La fenêtre de réglages (React) n'existe que quand on l'ouvre.

## Les deux moitiés

| Dossier | Langage | Quand ça tourne | Rôle |
| --- | --- | --- | --- |
| `src-tauri/` | Rust | tout le temps | tray, lecture des batteries, notifications, réglages sur disque |
| `src/` | React + TypeScript | seulement quand la fenêtre est ouverte | interface des réglages |

Si tu viens de Node : `src-tauri/` joue le rôle d'un back qui tourne en continu, `src/` celui d'une page web qui l'appelle.

## Les modules Rust (`src-tauri/src/`)

| Fichier | Rôle | Dépend de Windows ? |
| --- | --- | --- |
| `main.rs` | lance `lib::run()`, rien d'autre | non |
| `lib.rs` | démarre Tauri, ses plugins, le tray et la boucle de lecture | non |
| `state.rs` | `AppState` : état partagé entre threads (réglages, dernière lecture…) | non |
| `poller.rs` | boucle de lecture + mise à jour de l'affichage | non |
| `alerts.rs` | règles « quand notifier une batterie faible » et « charge terminée » (logique pure, testée) | non |
| `game_mode.rs` | mode jeu : demande à Windows si une appli est en plein écran (`SHQueryUserNotificationState`) et met les notifications en file d'attente, regroupées à la sortie (file testée) | oui |
| `history.rs` | historique 7 jours : un point par changement (ou toutes les 30 min), purge, écriture de `history.json` au plus toutes les 15 min et à la fermeture (logique testée) | non |
| `report.rs` | bilan de la semaine sur l'historique : temps allumé, jours par charge, recharges ; texte de la notification du dimanche soir (19 h, heure locale via `GetLocalTime`), une fois par semaine, date du dernier envoi dans `report.json` (logique testée) | oui (heure locale) |
| `records.rs` | records et badges : carnet de compteurs par appareil mis à jour à chaque nouveau point (série sans 0 %, plus longue décharge en jours et en heures d'usage, recharges zen ou « sur le fil », utilisation totale) dans `records.json`, badges à trois paliers calculés à la volée (logique testée) | non |
| `health.rs` | santé de la batterie : registre mensuel (pourcentages perdus, temps d'usage) par appareil, 24 mois dans `health.json`, autonomie par charge et santé = dernier mois ÷ meilleur mois (logique testée) | non |
| `energy.rs` | bilan énergie : registre mensuel (recharges, % rechargés, recharges profondes, temps branché à 100 %) par appareil, 24 mois dans `energy.json`, Wh selon une capacité typique par type, durée de vie estimée selon les habitudes (logique testée) | non |
| `estimate.rs` | temps restant « à ton rythme » et temps avant la fin de la charge, appris sur l'historique (décharge pondérée, les dernières 24 h comptent double), arrondis et textes de l'infobulle (logique testée) | non |
| `known.rs` | appareils déjà vus (`known-devices.json`) : dernière batterie et dernière fois vu, pour les afficher « Non connecté » ; écriture immédiate pour un nouvel appareil, sinon au plus toutes les 15 min et à la fermeture (logique testée) | non |
| `local_api/http.rs` | API locale : lecture des requêtes, routes, contrôle d'accès (`Host` local ou jeton), JSON renvoyé (logique pure, testée) | non |
| `local_api/mod.rs` | serveur de l'API locale : `TcpListener` sur un thread qui dort dans `accept()`, démarré, arrêté ou redémarré quand ses réglages changent | non |
| `tray.rs` | une icône par appareil (emplacements stables), infobulle, menu clic droit | non |
| `icon.rs` | dessin des icônes : pictogramme au trait du type d'appareil et pourcentage en 7 segments, anticrénelés, à n'importe quelle taille (logique pure, testée) | non |
| `taskbar.rs` | thème clair/sombre (registre) et taille des icônes du tray selon le DPI | oui |
| `summary.rs` | raccourci clavier global (`RegisterHotKey` via le plugin `global-shortcut`) et panneau du résumé, créé à la demande en acrylique et détruit dès qu'il perd le focus | non |
| `peek.rs` | pop-up de survol du widget : ouverte après 350 ms sur une pastille, placée au-dessus, cachée 300 ms après le départ de la souris, gardée 30 s pour rouvrir sans attendre puis détruite ; ne prend jamais le focus | non |
| `mic.rs` | micro : couper tous les micros (`IAudioEndpointVolume`) ou une appli seulement (sessions de capture, `ISimpleAudioVolume`), regroupées par exécutable (regroupement et noms testés) | **oui** |
| `settings.rs` | réglages lus et écrits en JSON (testé) | non |
| `i18n.rs` | langue de l'interface : celle de Windows (`GetUserDefaultUILanguage`) ou celle forcée dans les réglages ; `tr("…", "…")` choisit le texte (choix testé) | non |
| `commands.rs` | fonctions appelées par React avec `invoke()` | non |
| `fw_alerts.rs` | alertes collectives de firmware : autonomie comptée version par version (`firmware-alerts.json`), lignes ajoutées au partage du comparateur, téléchargement quotidien de `data/firmware.json` (client HTTP WinRT), alertes « attends avant la mise à jour » / « ta version écourte l'autonomie », une notification par modèle et version (logique testée) | en partie |
| `contribute.rs` | base participative : liste les appareils HID branchés qu'aucune source ne lit (hors Bluetooth), prépare le rapport et l'adresse d'issue GitHub préremplie, et n'ouvre que cette adresse (`ShellExecuteW`) ; tout est testé sauf l'énumération HID | en partie |
| `diagnostic/` | écran « Diagnostic » : `link.rs` suit le temps de réponse de chaque appareil (durée de lecture de sa source) et ses décrochages (absent pendant que le PC est utilisé, `GetLastInputInfo`, puis de retour en moins de 3 min) ; `wifi.rs` lit le canal Wi-Fi (`WlanQueryInterface`, sans accès à la localisation) ; `software.rs` repère les logiciels des marques en cours (noms des .exe, `CreateToolhelp32Snapshot`) et ceux dont le dongle est branché sans batterie lue ; `placement.rs` remonte l'arbre CfgMgr32 de chaque dongle jusqu'à son hub (hub ajouté ou du PC, voisins et leurs pilotes, face du port lue dans le `_PLD` ACPI) ; `mod.rs` en tire un verdict et des conseils. Tout en mémoire | en partie |
| `widget/render.rs` | dessin du widget : pastilles en verre, pictogramme, pourcentage, jauge (testé sans Windows) | non |
| `widget/theme.rs` | thèmes du widget (classique, accent, néon, mono, fond d'écran) : couleurs, lisibilité, couleur dominante d'une image (testé sans Windows) | non |
| `widget/colors.rs` | couleur d'accent (registre) et fond d'écran (décodé par WIC sur un thread à part) | oui |
| `widget/win32.rs` | fenêtre native du widget : position, premier plan, plein écran, souris | oui |
| `window.rs` | ouverture de la fenêtre de réglages, sur l'écran demandé (réglages ou « Tous les appareils ») | non |
| `sources/mod.rs` | trait `BatterySource` + liste des sources actives | non |
| `sources/bluetooth.rs` | lecture de `DEVPKEY_Bluetooth_Battery` via SetupAPI | **oui** |
| `sources/playstation/protocol.rs` | octet de batterie dans les rapports DualShock 4 / DualSense (logique pure, testée) | non |
| `sources/playstation/mod.rs` | manettes Sony connues + lecture d'un rapport d'entrée via `hidapi` | **oui** |
| `sources/xbox.rs` | manettes Xbox via `Windows.Gaming.Input` (rapport de batterie en mWh) | **oui** |
| `sources/asus/protocol.rs` | requête « état d'énergie » des souris ROG / TUF et liste d'appairage du récepteur Omni (logique pure, testée) | non |
| `sources/asus/mod.rs` | souris ASUS connues (dongle, câble, récepteur Omni) + dialogue via `hidapi`, dernier niveau gardé pendant la veille | **oui** |
| `sources/razer/protocol.rs` | format des rapports HID Razer (logique pure, testée) | non |
| `sources/razer/mod.rs` | modèles Razer connus + dialogue avec le dongle via `hidapi` | **oui** |
| `sources/corsair/protocol.rs` | ancien protocole Corsair et protocole Bragi (logique pure, testée) | non |
| `sources/corsair/mod.rs` | casques Corsair connus + dialogue avec le dongle via `hidapi` | **oui** |
| `sources/turtle_beach/protocol.rs` | requêtes liaison radio et batterie de la Kone Pro Air (logique pure, testée) | non |
| `sources/turtle_beach/mod.rs` | souris Turtle Beach / ROCCAT connues (dongle et câble) + dialogue via `hidapi` | **oui** |
| `sources/hyperx/protocol.rs` | format des rapports HID HyperX (logique pure, testée) | non |
| `sources/hyperx/mod.rs` | modèles HyperX connus + dialogue avec le dongle via `hidapi` | **oui** |
| `sources/logitech/protocol.rs` | requêtes et réponses HID++ 2.0, conversion tension → % (logique pure, testée) | non |
| `sources/logitech/mod.rs` | récepteurs connus + dialogue HID++ via `hidapi`, nom et type lus sur l'appareil | **oui** |
| `sources/glorious/protocol.rs` | requête et réponse batterie des Model O / D Wireless en feature reports (logique pure, testée) | non |
| `sources/glorious/mod.rs` | souris Glorious connues (dongle et câble) + dialogue via `hidapi`, dernier niveau gardé pendant la veille | **oui** |
| `sources/demo.rs` | appareils factices du mode démo (logique pure, testée) | non |
| `sources/steelseries/protocol.rs` | requêtes et réponses des casques Arctis, une variante par génération (logique pure, testée) | non |
| `sources/steelseries/mod.rs` | modèles Arctis connus + dialogue avec le dongle via `hidapi` | **oui** |

Tout ce qui parle à Windows est isolé dans `sources/` derrière `#[cfg(windows)]`. Le reste est du Rust ordinaire.

## Le flux de données

```mermaid
flowchart LR
    subgraph Rust["Cœur Rust (toujours actif)"]
        S["sources/*<br/>read()"] --> P["poller.rs<br/>boucle toutes les N s"]
        P --> ST["state.rs<br/>dernière lecture"]
        ST --> D["refresh_display()"]
        D --> T["tray.rs<br/>icône + infobulle"]
        D --> A["alerts.rs<br/>notification"]
    end
    subgraph UI["Fenêtre React (à la demande)"]
        R["App.tsx"]
    end
    P -- "événement devices-updated" --> R
    R -- "invoke('save_settings')" --> C["commands.rs"]
    C --> ST
    C --> D
```

1. Le thread de `poller.rs` se réveille, appelle `read()` sur chaque source et obtient une liste de `Device`.
2. Si la liste a changé, il la stocke dans `AppState` et émet l'événement `devices-updated` vers React (s'il n'y a pas de fenêtre, personne n'écoute, ça ne coûte rien).
3. `refresh_display()` retire les appareils masqués, redessine les icônes **seulement si l'affichage change**, et demande à `alerts.rs` s'il faut notifier.
4. Dans l'autre sens, React appelle `save_settings`. Rust enregistre le JSON puis appelle `refresh_display()` : la dernière lecture est réaffichée sans interroger le matériel.

Les types sont partagés à la main entre `Device` / `Settings` (Rust) et `src/api.ts` (TypeScript). `#[serde(rename_all = "camelCase")]` convertit `low_battery_threshold` en `lowBatteryThreshold`. Le seuil d'un appareil se lit toujours avec `Settings::threshold_for(id)`, qui renvoie son seuil propre (`device_thresholds`) ou le seuil par défaut. Si tu modifies une struct, modifie le type TS dans la même PR.

## Une icône par appareil

Chaque `Device` porte un `kind` (casque, souris, manette, clavier, autre) qui choisit le pictogramme dessiné par `icon.rs`. Les sources de marque le connaissent (modèle Razer = souris), le Bluetooth le devine d'après le nom.

`Device` porte aussi `charging: Option<bool>` : `Some(true)` en charge, `Some(false)` sur batterie, `None` quand la source ne le sait pas (Bluetooth). `icon.rs` ajoute alors un éclair en haut à droite, et `alerts.rs` coupe l'alerte de batterie faible et prévient une fois à 100 %.

Windows reconnaît une icône de tray à l'exécutable et à un numéro attribué dans l'ordre de création ; c'est ce couple qui lui sert à retenir si l'utilisateur l'a sortie du menu `^`. `tray.rs` garde donc ce numéro stable :

- l'icône principale (une batterie sans pourcentage, affichée seulement quand aucun appareil n'est visible) est créée en premier ;
- chaque appareil reçoit un emplacement (`slot-0`, `slot-1`…) mémorisé dans `tray-slots.json` ;
- les emplacements sont créés dans l'ordre et jamais détruits : un appareil absent est seulement masqué (`set_visible(false)`).

Au-delà de 8 appareils, un nouveau venu reprend l'emplacement d'un appareil absent.

## Le widget de la barre des tâches

Optionnel (`taskbarWidget` dans les réglages). C'est une fenêtre Win32 sans WebView : `render.rs` produit une image BGRA prémultipliée, `win32.rs` la donne à Windows avec `UpdateLayeredWindow` (transparence par pixel). Le texte est dessiné par GDI en niveaux de gris puis colorié par nos soins ; tout le reste (pastilles, pictogrammes, jauges) vient de nos propres fonctions de dessin.

- Tout se passe sur le thread principal (celui de la boucle de messages) : `widget::update` y envoie les données avec `run_on_main_thread`.
- Position : à gauche de `TrayNotifyWnd` (la zone de notification), centré dans `Shell_TrayWnd` (la barre des tâches). Écran principal seulement.
- Fenêtre **enfant** de `Shell_TrayWnd` (`WS_CHILD`, comme la météo de Windows 11) : elle fait partie de la barre, donc tout ce qui passe devant la barre (onglet qu'on fait glisser, menu, vidéo en plein écran) passe aussi devant le widget. Parmi les fenêtres de la barre, on se remet au premier rang à chaque changement de fenêtre active (`SetWinEventHook`) et chaque seconde.
- Une fenêtre enfant « en couches » exige un exe déclaré compatible Windows 8+ : d'où `src-tauri/windows-app-manifest.xml` (manifeste de Tauri + `supportedOS`), branché dans `build.rs`. Si la création échoue quand même, repli sur l'ancienne fenêtre `WS_EX_TOPMOST` par-dessus la barre.
- Redémarrage de l'explorateur : la barre emporte notre fenêtre (`WM_NCDESTROY`) ; un minuteur la recrée chaque seconde jusqu'au retour de la barre.
- Caché en plein écran (`SHQueryUserNotificationState` et test de la fenêtre au premier plan). En masquage automatique, il glisse avec la barre (le repli, lui, se cache).
- Quand il est actif, `tray.rs` masque les icônes par appareil et garde l'icône principale pour le menu.
- Thèmes (`widgetTheme`) : `theme.rs` transforme le thème choisi en une `Palette` (couleurs du texte, des jauges, du survol, intensité du halo néon), calculée une fois par dessin complet et réutilisée par les images d'animation. Les couleurs empruntées à Windows sont rendues lisibles sur la barre (contraste 3:1 minimum) ; sous le seuil, l'alerte garde sa couleur dans tous les thèmes. Le fond d'écran n'est relu que s'il change (chemin + date de modification), sur un thread à part qui prévient le widget par `WM_COLORS_CHANGED` ; en attendant, le thème prend l'accent.
- Au survol d'une pastille, `win32.rs` passe à `peek.rs` l'identifiant de l'appareil et la place de la pastille à l'écran. La pop-up (WebView, `src/Peek.tsx`) montre la batterie, le temps restant, la courbe des 6 dernières heures et, pour un casque, le micro. Elle ne lit le micro que pendant qu'elle est visible (toutes les 1,5 s).
- Un casque dont le micro est coupé porte un badge rouge (micro barré) : `win32.rs` relit `mic::all_muted()` à chaque tic d'une seconde, seulement si un casque est affiché.

## Pourquoi c'est sobre

- **Pas de WebView au repos** : la fenêtre React est créée au clic et détruite à la fermeture. `lib.rs` empêche seulement l'appli de quitter quand cette fenêtre se ferme.
- **Un thread qui dort** : pas de runtime async, pas de timer qui tourne. Entre deux lectures, le thread est bloqué sur `recv_timeout` et ne consomme pas de CPU.
- **Rien n'est refait si rien ne change** : icône, infobulle et événement React ne sont mis à jour que si la lecture diffère de la précédente.
- **Lecture directe** de la propriété Windows, sans lancer PowerShell ni aucun processus.
- **Profil release** (`Cargo.toml`) : optimisé pour la taille (`opt-level = "s"`, LTO, symboles retirés).

À mesurer sur une vraie machine (Gestionnaire des tâches) et à noter ici : RAM au repos, taille du `.exe`, durée d'une lecture.

## Ajouter une source (une marque)

1. Créer `src-tauri/src/sources/ma_marque.rs` avec une struct qui implémente `BatterySource` :
   - `name()` renvoie un nom court (`"logitech"`), utilisé comme préfixe des identifiants ;
   - `read()` renvoie la liste des `Device` trouvés, ou une liste vide en cas d'échec (jamais de panique).
2. Dans `sources/mod.rs` : déclarer `mod ma_marque;` et l'ajouter dans `all_sources()`.
3. Mettre le code Windows ou HID derrière `#[cfg(windows)]` si besoin, comme dans `bluetooth.rs`.

Pour une marque à dongle, `sources/razer/` sert de modèle : le protocole (fabriquer et lire des octets) va dans un fichier sans dépendance au matériel, testé unitairement ; l'accès HID reste dans un petit module à part. Pour trouver les identifiants USB d'un appareil : `cargo run --example hid_scan`.

Tray, infobulle, notifications et réglages fonctionnent sans autre changement.

Pense aussi à `contribute::is_supported` : c'est elle qui retire un appareil de la liste « à signaler » une fois qu'une source sait le lire. Si la nouvelle source a une fonction `model_for`, ajoute-la dans son `match`.

## Limites connues

- Certains appareils Bluetooth Low Energy ne remplissent pas `DEVPKEY_Bluetooth_Battery`. Il faudra une source GATT (service « Battery ») s'ils sont concernés.
- La source Bluetooth parcourt tous les périphériques présents à chaque lecture. C'est rapide en pratique (quelques millisecondes attendues, à mesurer), mais on pourra la limiter aux énumérateurs Bluetooth si besoin.
- Deux appareils avec exactement le même nom sont fusionnés en un seul.
- Couper le micro d'une appli passe par sa session de capture Windows : une appli qui ouvre le micro en mode exclusif (rare) n'en a pas et n'apparaît pas dans la liste ; « Couper » (tous les micros) la coupe quand même. Pas encore vérifié sur la machine de Tim.
- Le widget ne s'affiche que sur la barre des tâches de l'écran principal. Si une autre appli place elle aussi quelque chose à gauche de la zone de notification, les deux peuvent se chevaucher.
