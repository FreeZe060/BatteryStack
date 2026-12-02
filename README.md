# BatteryStack

Affiche la batterie de tes périphériques sans fil (casque, manette, souris…) dans la zone de notification Windows, à côté de l'horloge : une icône par appareil, dans le style des icônes de Windows 11 (micro, volume). Le pictogramme de l'appareil (casque, souris, manette, clavier) prend presque toute la place, le pourcentage est écrit en petit dans le coin en bas à droite. Le pictogramme est blanc ou noir selon le thème de la barre des tâches, et l'icône est dessinée à la taille exacte de l'écran (100 %, 125 %, 150 %…) pour rester nette. Le nom de l'appareil s'affiche dans l'infobulle au survol.

Objectif : consommer le moins possible. Au repos, il n'y a ni fenêtre ni navigateur, seulement les icônes et un thread qui se réveille toutes les minutes.

| Couleur du pourcentage | Signification |
| --- | --- |
| Vert | plus de 50 % |
| Jaune (orangé sur barre claire) | entre le seuil d'alerte et 50 % |
| Rouge | sous le seuil d'alerte (20 % par défaut, réglable appareil par appareil), avec une notification Windows |

Un petit éclair vert en haut à droite de l'icône indique que l'appareil charge (casques HyperX et souris Razer ; le Bluetooth de Windows ne donne pas cette information). Quand il atteint 100 %, une notification « Charge terminée » te dit que tu peux le débrancher. Un appareil en charge ne déclenche jamais l'alerte de batterie faible.

Quand aucun appareil n'est détecté, une seule icône reste : une batterie vide, sans pourcentage.

Un appareil qui s'éteint ou qui est masqué dans les réglages voit son icône disparaître, puis revenir au même endroit. Clic gauche : réglages. Clic droit : Actualiser, Réglages, Quitter.

## Ce qui est géré aujourd'hui

- **Appareils Bluetooth** dont Windows connaît déjà la batterie, c'est-à-dire ceux dont le pourcentage apparaît dans Paramètres > Bluetooth et appareils. La valeur est lue directement dans la propriété Windows `DEVPKEY_Bluetooth_Battery`, sans PowerShell ni processus externe. Seuls les appareils connectés sont affichés.
- **Ctrl+Alt+B** (modifiable) : un panneau en verre affiche toutes les batteries d'un coup, au-dessus de la zone de notification. Échap ou un clic ailleurs le ferme.
- Mode jeu : aucune notification pendant un jeu, une vidéo ou une présentation en plein écran (Windows le signale lui-même, sans surveillance en tâche de fond). Elles arrivent à la sortie, regroupées.
- Historique : une courbe de batterie sur 7 jours par appareil, avec l'autonomie en usage, les recharges et une tendance d'usure (une batterie qui se vide de plus en plus vite).
- Réglages : seuil d'alerte (par défaut, et propre à chaque appareil si besoin : 15 % pour la souris, 30 % pour le casque…), notifications (batterie faible, charge terminée), fréquence de lecture, appareils à masquer, lancement au démarrage.

- **Casques HyperX avec dongle** : HyperX Cloud Alpha Wireless. Un casque éteint ou hors de portée disparaît du tray.
- **Souris Razer avec dongle** : Razer Naga V3 Pro (vérifiée), Razer Naga Pro (à confirmer). La batterie est demandée au dongle par le protocole HID de Razer.

Pas encore géré : les autres marques à dongle 2,4 GHz (Logitech, SteelSeries, Corsair…). Chaque marque a son protocole et arrive comme une nouvelle « source » (voir [Architecture](#architecture)).

## Installer et lancer

### Prérequis (une seule fois)

1. **Rust** : installe [rustup](https://rustup.rs/). Sous Windows, il propose d'installer les « Build Tools » de Visual Studio (C++). Accepte, c'est le compilateur dont Rust a besoin.
2. **Node.js** 20 ou plus (uniquement pour compiler la fenêtre de réglages, pas pour faire tourner l'appli).
3. **WebView2** : déjà présent sur Windows 10 à jour et Windows 11.

### Développement

```powershell
npm install
npm run tauri dev
```

La première compilation Rust prend quelques minutes, les suivantes quelques secondes. L'icône apparaît dans la zone de notification. En mode dev, une console reste ouverte avec les logs.

### Tester l'interface sans appareils (mode démo)

```powershell
npm run dev:demo
```

Comme `npm run tauri dev`, mais avec trois appareils factices relus toutes les 3 secondes, au lieu de tes vrais périphériques :

- **Casque démo** descend de 100 % à 0 % puis repart : son icône passe du vert à l'orange puis au rouge, et une notification part sous le seuil ;
- **Souris démo** charge de 64 % à 100 % (éclair sur l'icône, puis notification « Charge terminée »), reste branchée un moment, est débranchée, puis recommence ;
- **Manette démo** (35 %) se déconnecte et revient régulièrement : son icône disparaît puis réapparaît.

Tu vois donc trois icônes (casque, souris, manette). Survole une icône pour l'infobulle, clic gauche pour les réglages, clic droit pour le menu. Les modifications du code React ou Rust se rechargent comme en dev normal. Pense à quitter la version installée avant, sinon la version de dev se ferme (une seule instance à la fois).

On peut aussi activer ce mode avec l'argument `--demo` ou la variable d'environnement `BATTERYSTACK_DEMO=1`.

### Diagnostic Bluetooth

Pour voir ce que Windows remonte pour tes appareils, sans lancer l'appli :

```powershell
cd src-tauri
cargo run --example scan
```

Pour les périphériques à dongle (USB HID), l'équivalent est :

```powershell
cd src-tauri
cargo run --example hid_scan
```

Il liste les périphériques HID (identifiants fabricant et produit) et teste les commandes batterie sur les périphériques Razer et HyperX.

### Installateur

```powershell
npm run tauri build
```

L'installateur est créé dans `src-tauri/target/release/bundle/nsis/`, et le `.exe` seul dans `src-tauri/target/release/`. Il s'installe pour l'utilisateur courant, sans droits administrateur.

Chaque push sur `main` compile aussi l'appli sous Windows : le `.exe` est téléchargeable dans l'onglet **Actions**, sur le run concerné, rubrique « Artifacts ». Pour une autre branche, lance le workflow **CI** à la main (bouton « Run workflow »). Sur les pull requests, la CI se limite au format, au lint et aux tests, pour aller plus vite.

## Widget dans la barre des tâches

Dans les réglages, **Affichage > Widget dans la barre des tâches** remplace les icônes par appareil par une rangée de pastilles posée juste à gauche de la zone de notification, comme le widget météo : pictogramme, pourcentage et petite jauge colorée pour chaque appareil. Le fond des pastilles est translucide, on voit la barre des tâches au travers.

- Survol : la pastille s'éclaire. Clic : ouvre les réglages. Le menu (Actualiser, Quitter) reste sur l'icône BatteryStack de la zone de notification, dont l'infobulle liste les appareils.
- Il suit le thème clair ou sombre et l'échelle de l'écran.
- Il se cache quand une appli est en plein écran (jeu, vidéo) et quand la barre des tâches est en masquage automatique.
- C'est une fenêtre Windows native, sans navigateur : elle ne coûte presque rien en mémoire et ne fait rien tant que les batteries ne changent pas.

## Windows 11 : les icônes sont cachées au premier lancement

Sur Windows 11, toute nouvelle icône de la zone de notification est rangée derrière la flèche `^`. Aucune application ne peut forcer son affichage, c'est un choix de Windows. Pour la garder visible :

- **Paramètres > Personnalisation > Barre des tâches > Autres icônes de la barre d'état système**, puis active **BatteryStack** ;
- ou fais glisser chaque icône depuis la flèche `^` vers la barre des tâches.

C'est à faire une seule fois par appareil : BatteryStack attribue à chaque appareil le même emplacement d'un lancement à l'autre (fichier `tray-slots.json` à côté des réglages), donc Windows se souvient de ton choix.

## Architecture

```
src-tauri/src/
  lib.rs                 démarrage de Tauri et branchement des modules
  state.rs               état partagé entre threads
  poller.rs              boucle de lecture toutes les N secondes
  alerts.rs              quand notifier une batterie faible
  tray.rs                une icône par appareil, infobulle, menu clic droit
  icon.rs                dessin des icônes (pictogramme + pourcentage)
  taskbar.rs             thème clair/sombre et taille des icônes du tray
  settings.rs            réglages en JSON (%APPDATA%\fr.freeze060.batterystack)
  commands.rs            fonctions appelées par React
  widget/                widget de la barre des tâches (dessin + fenêtre Win32)
  window.rs              fenêtre de réglages, créée à la demande
  sources/mod.rs         trait BatterySource + liste des sources actives
  sources/bluetooth.rs   source Bluetooth (DEVPKEY_Bluetooth_Battery)
  sources/razer/         source Razer (protocol.rs : format des rapports HID)
  sources/hyperx/        source HyperX (même découpage)
src-tauri/examples/      outils de diagnostic (scan, hid_scan)
src/                     fenêtre de réglages React
```

Le détail (rôle de chaque module, flux de données, choix de sobriété) est dans [docs/architecture.md](docs/architecture.md).

Pourquoi ces choix :

- **Rust + Tauri v2** plutôt qu'Electron : un `.exe` de quelques Mo, quelques Mo de RAM au repos, pas de runtime Node.
- **React** seulement pour les réglages : la WebView est créée à l'ouverture de la fenêtre et détruite à sa fermeture.
- **Lecture toutes les 60 secondes** par défaut : la batterie évolue lentement, interroger plus souvent ne sert à rien.

### Ajouter une source (une marque de dongle)

1. Crée `src-tauri/src/sources/ma_marque.rs` avec une struct qui implémente `BatterySource` (`name()` et `read()`).
2. Déclare le module dans `src-tauri/src/sources/mod.rs` et ajoute-le dans `all_sources()`.

Le tray, l'infobulle, les notifications et les réglages fonctionnent sans autre changement.

## Contribuer

Convention de commits, branches et versions : voir [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE)
