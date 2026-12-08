<div align="center">

<img src="app-icon.png" width="96" alt="Icône de Voltine">

# Voltine

<sub>Anciennement BatteryStack</sub>

**La batterie de ta souris, ton casque, ta manette et ton clavier sans fil, directement dans la barre des tâches de Windows 11 et Windows 10.**

Razer, Logitech, HyperX, SteelSeries, Corsair, Xbox, PlayStation et Bluetooth : une petite icône par appareil, à côté de l'horloge, dans le style de Windows 11.
Sans logiciel constructeur, sans Electron, sans navigateur en tâche de fond.

[**Télécharger pour Windows**](https://github.com/FreeZe060/BatteryStack/releases/latest) ·
[Site web](https://freeze060.github.io/BatteryStack/) ·
[Appareils pris en charge](#appareils-pris-en-charge) ·
[FAQ](#faq) ·
[English version](README.md)

![Widget de la barre des tâches avec la batterie du casque, de la souris, de la manette et du clavier](docs/images/taskbar-widget-dark.png)

</div>

## Pourquoi

Razer Synapse, HyperX NGENUITY, Logitech G HUB, SteelSeries GG, iCUE… chaque marque veut son logiciel lourd lancé toute la journée, juste pour te dire que ton casque va s'éteindre. Windows, lui, n'affiche que la batterie des appareils Bluetooth, cachée dans les Paramètres.

Voltine lit la batterie directement sur le dongle USB ou auprès de Windows, et l'affiche là où tu regardes déjà : la barre des tâches.

## Fonctionnalités

- **Une icône par appareil** dans la zone de notification, dessinée comme les icônes de Windows 11 : grand pictogramme au trait (casque, souris, manette, clavier) et pourcentage en petit, coloré selon le niveau. Nette à toutes les échelles d'écran (100 %, 125 %, 150 %…), blanche ou noire selon le thème de la barre des tâches.
- **Widget optionnel dans la barre des tâches** : des pastilles translucides à côté de la zone de notification, comme le widget météo. Un appareil éteint garde sa place avec un logo rouge de déconnexion. Caché quand un jeu ou une vidéo est en plein écran. Cinq thèmes : classique, accent Windows, néon, mono, ou la couleur de ton fond d'écran.
- **Alertes de batterie faible** avec un seuil par appareil (15 % pour la souris, 30 % pour le casque…), et une notification « Charge terminée » pour savoir quand débrancher.
- **Indicateur de charge** : un petit éclair sur l'icône pendant la charge. Dans le widget de la barre des tâches, l'éclair et la jauge passent à l'orange au-delà de 85 % pour signaler qu'on peut débrancher et ménager la batterie.
- **Mode jeu** : aucune notification pendant un jeu, une vidéo ou une présentation en plein écran. Elles arrivent regroupées à la sortie.
- **Ctrl+Alt+B** (modifiable) ouvre un panneau en verre avec toutes les batteries d'un coup.
- **Ctrl+Alt+V** (modifiable) fait dire à Windows « Casque, 40 pour cent. Souris, 15 pour cent. », pratique en jeu sans quitter l'écran.
- **Historique sur 7 jours** : courbe de batterie par appareil, autonomie réelle, nombre de recharges et tendance d'usure.
- **Signaler un appareil manquant en un clic** : « Tous les appareils » > Contribuer liste les appareils branchés que Voltine ne sait pas encore lire et ouvre une issue GitHub préremplie avec leurs identifiants USB. Tu la relis et l'envoies toi-même ; ni numéro de série, ni nom d'utilisateur.
- **API locale pour tes autres outils** : Rainmeter, Stream Deck, Home Assistant ou un script lisent tes batteries via une petite API HTTP en lecture seule (coupée par défaut, limitée au PC sauf si tu autorises ton réseau). Les réglages écrivent des exemples prêts à copier avec tes appareils, et un [plugin Stream Deck](integrations/streamdeck/README.md) met une batterie sur une touche. Voir [docs/local-api.md](docs/local-api.md) (en anglais).
- **Fenêtre de réglages** au style de Windows 11 : fond Mica natif, thèmes clair et sombre, utilisable au clavier, contraste élevé pris en charge.

<table>
  <tr>
    <td><img src="docs/images/tray-icons-dark.png" alt="Icônes de la zone de notification"></td>
    <td><img src="docs/images/summary-shortcut.png" alt="Résumé Ctrl+Alt+B"></td>
  </tr>
  <tr>
    <td align="center">Icônes de la zone de notification</td>
    <td align="center">Résumé Ctrl+Alt+B</td>
  </tr>
  <tr>
    <td><img src="docs/images/settings-dark.png" width="360" alt="Fenêtre de réglages"></td>
    <td><img src="docs/images/history.png" alt="Historique sur 7 jours"></td>
  </tr>
  <tr>
    <td align="center">Réglages</td>
    <td align="center">Historique sur 7 jours</td>
  </tr>
</table>

## Léger par conception

| | Voltine | Logiciel constructeur typique (Electron ou équivalent) |
| --- | --- | --- |
| Moteur | Rust natif, ni Node ni PowerShell | Chromium et Node embarqués |
| Fenêtre au repos | Aucune : seulement les icônes | Fenêtre cachée ou navigateur en tâche de fond |
| Réglages | WebView créée à l'ouverture, détruite à la fermeture | Toujours chargés |
| Lecture | Une fois par minute par défaut (réglable) | Variable |
| Installation | Utilisateur courant, sans droits administrateur | Souvent un service système |

La batterie évolue lentement, donc Voltine dort presque tout le temps : un seul thread se réveille, lit chaque source, met à jour les icônes et se rendort.

## Installer

1. Télécharge `Voltine_x.y.z_x64-setup.exe` dans la [dernière version](https://github.com/FreeZe060/BatteryStack/releases/latest).
2. Lance-le. Il s'installe pour ton utilisateur seulement, sans droits administrateur. Si Windows affiche une fenêtre bleue SmartScreen, voir la [FAQ](#windows-a-protégé-votre-ordinateur-smartscreen).
3. Voltine démarre dans la zone de notification. Clic gauche : réglages. Clic droit : menu.
4. Pour le lancer avec Windows : dans les réglages, active **Général > Lancer au démarrage de Windows**.

Configuration requise : Windows 10 ou 11, x64. WebView2 est déjà présent sur Windows 11 et Windows 10 à jour ; sinon l'installateur le télécharge.

Désinstallation : **Paramètres Windows > Applications > Applications installées > Voltine**.

## Appareils pris en charge

« Testé » veut dire confirmé sur du vrai matériel. « Non testé » veut dire écrit d'après la documentation publique du protocole et couvert par des tests unitaires, mais personne ne l'a encore confirmé. Si tu as l'un de ces appareils, [dis-nous s'il marche](https://github.com/FreeZe060/BatteryStack/issues/new/choose) !

| Marque | Appareils | Connexion | État de charge | Statut |
| --- | --- | --- | --- | --- |
| Razer | Naga V3 Pro | Dongle HyperSpeed | Oui | ✅ Testé |
| Razer | Naga Pro | Dongle HyperSpeed | Oui | ❔ Non testé |
| ASUS | ROG Keris, Keris II Ace / Origin, Gladius II / III, Chakram, Chakram X, Harpe Ace, Harpe II Ace, Pugio II, Spatha X, Strix Impact II / III, Strix Carry, TUF Gaming M4 Wireless | Dongle, récepteur Omni ou câble | Oui | ❔ Non testé |
| HyperX | Cloud Alpha Wireless | Dongle | Oui | ✅ Testé |
| Bluetooth | Tout appareil dont la batterie apparaît dans Paramètres > Bluetooth et appareils | Bluetooth | Non (Windows ne le donne pas) | ✅ Testé |
| Logitech | Souris, claviers et casques HID++ 2.0 (nom et type lus sur l'appareil) | Récepteur Unifying, Bolt, Lightspeed ou USB | Oui | ❔ Non testé |
| SteelSeries | Arctis 1, 7, 7X, 7P, 9, 7+, Nova 5 / 5X, Nova 7 / 7X / 7P / 7 Gen 2, Nova Pro Wireless | Dongle | Oui | ❔ Non testé |
| Glorious | Model O, O-, D, D- Wireless (première génération) | Dongle ou câble | Oui (câble) | ❔ Non testé |
| Corsair | Void, Void Pro, Void Elite, HS70, Void Wireless v2, Virtuoso Max, HS80 Max | Dongle | Non | ❔ Non testé |
| Turtle Beach (ROCCAT) | Kone Pro Air | Dongle ou câble | Oui (câble) | ❔ Non testé |
| Sony | DualShock 4, DualSense, DualSense Edge | USB, adaptateur sans fil DS4, Bluetooth\* | Oui | ❔ Non testé |
| Microsoft | Manettes Xbox | Adaptateur sans fil Xbox, Bluetooth, câble | Oui | ❔ Non testé |

\* En Bluetooth, les manettes PlayStation ne donnent leur batterie qu'une fois qu'un autre logiciel (Steam, par exemple) a activé leurs rapports complets.

Ton appareil manque ? Dans l'appli, ouvre **Tous les appareils**, puis **Contribuer > Chercher** et appuie sur **Signaler** : une issue GitHub s'ouvre, préremplie avec ses identifiants USB, prête à envoyer. Sans l'appli, [ouvre une issue « Appareil non détecté »](https://github.com/FreeZe060/BatteryStack/issues/new?template=device-not-detected.yml). Avec ses identifiants USB, un appareil peut souvent être ajouté vite.

## FAQ

### « Windows a protégé votre ordinateur » (SmartScreen)

Voltine n'est pas encore signé avec un certificat payant, donc Windows ne connaît pas le fichier. Clique sur **Informations complémentaires**, puis **Exécuter quand même**. L'installateur est compilé par [GitHub Actions](.github/workflows/release.yml) directement depuis le code source de la version taguée, et tu peux le compiler toi-même (voir [Compiler depuis les sources](#compiler-depuis-les-sources)).

### Les icônes sont cachées derrière la flèche `^`

Sur Windows 11, toute nouvelle icône de la zone de notification est d'abord cachée, aucune appli ne peut forcer son affichage. Va dans **Paramètres > Personnalisation > Barre des tâches > Autres icônes de la barre d'état système** et active **Voltine**, ou fais glisser les icônes depuis la flèche `^` vers la barre des tâches. C'est à faire une fois par appareil : chacun garde le même emplacement d'un lancement à l'autre, donc Windows s'en souvient.

### Mon appareil n'est pas détecté

Vérifie que le dongle est branché et l'appareil allumé. Un appareil Bluetooth n'apparaît que si Windows affiche lui-même sa batterie. Sinon, ouvre une issue avec le [modèle prévu](https://github.com/FreeZe060/BatteryStack/issues/new?template=device-not-detected.yml).

### Est-ce que ça gêne le logiciel du constructeur ?

Normalement non : Voltine envoie seulement la demande de batterie que le logiciel du constructeur envoie aussi. Si tu vois un souci quand les deux tournent, signale-le.

### Est-ce que des données sont envoyées ?

Non. Pas de télémétrie, pas de compte, aucune connexion à Internet. L'API locale, optionnelle et coupée par défaut, ne répond qu'à ton PC, ou à ton réseau local avec un jeton si tu l'autorises. Seule exception, et c'est toi qui décides : **Signaler** sur un appareil non reconnu ouvre une page GitHub dans ton navigateur, et rien ne part tant que tu n'appuies pas sur Create. Les réglages et l'historique restent dans `%APPDATA%\fr.freeze060.batterystack`.

## Compiler depuis les sources

Il faut [Rust](https://rustup.rs/) (avec les Build Tools C++ de Visual Studio qu'il propose d'installer) et Node.js 20 ou plus (seulement pour compiler la fenêtre de réglages).

```powershell
npm install
npm run tauri dev     # lancer en développement
npm run dev:demo      # lancer avec des appareils factices qui changent toutes les 3 secondes
npm run tauri build   # installateur NSIS dans src-tauri/target/release/bundle/nsis/
```

Le détail de l'architecture est dans [docs/architecture.md](docs/architecture.md).

### Diagnostic

```powershell
cd src-tauri
cargo run --example scan       # ce que Windows remonte pour les appareils Bluetooth
cargo run --example hid_scan   # périphériques USB HID (dongles) et réponses aux commandes batterie
```

## Contribuer

La contribution la plus utile, c'est **la prise en charge d'un nouvel appareil**. Chaque marque est une « source » qui implémente le trait `BatterySource` dans `src-tauri/src/sources/`.

1. Branche le dongle et lance `cargo run --example hid_scan` dans `src-tauri/`. Il liste chaque périphérique HID avec son identifiant fabricant, produit et sa collection, et essaie les commandes batterie connues.
2. Trouve le protocole de l'appareil dans une documentation publique (par exemple [Solaar](https://github.com/pwr-Solaar/Solaar) pour Logitech, [OpenRazer](https://github.com/openrazer/openrazer) pour Razer, [HeadsetControl](https://github.com/Sapd/HeadsetControl) pour les casques). Lis et réécris : ne copie pas de code GPL dans ce projet MIT.
3. Ajoute le modèle à une source existante, ou crée `src-tauri/src/sources/<marque>/` avec une struct qui implémente `name()` et `read()`, puis déclare-la dans `all_sources()` de `sources/mod.rs`. Le tray, l'infobulle, les notifications et les réglages marchent sans autre changement.

Branches, commits et versions : voir [CONTRIBUTING.md](CONTRIBUTING.md).

Tu peux aussi aider en testant un appareil « Non testé », en traduisant l'interface, ou en mettant une étoile au dépôt pour que d'autres le trouvent.

## Licence

[MIT](LICENSE) © Tim Vannson
