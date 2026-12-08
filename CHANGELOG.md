# Changelog

Toutes les évolutions notables de Voltine (anciennement BatteryStack) sont notées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Non publié]

### Corrigé

- Micro par appli dans la pop-up du casque : couper une appli (Discord) pouvait couper aussi les autres (Claude). Voltine remet maintenant les autres applis comme elles étaient. Si Windows lie vraiment deux applis au même bouton muet, la pop-up le dit au lieu de laisser croire qu'elles se coupent séparément.

## [0.4.0] - 2026-12-08

### Ajouté

- Découverte automatique : au premier lancement, l'écran « Bienvenue » montre les appareils au fur et à mesure qu'ils sont reconnus (et signale ceux qui sont branchés mais pas encore lus). Pendant 3 jours, BatteryStack observe les sessions et la vitesse de décharge de chaque appareil, puis choisit son seuil d'alerte : ce que coûte une session type, plus 20 % de marge (entre 5 et 40 %). Un seuil réglé à la main n'est jamais écrasé. Une notification annonce le récap : stats d'usage, seuil choisi et sa raison, réglage en un geste. « Relancer la découverte » dans Général recommence sur l'historique déjà là. Les utilisateurs existants reçoivent le récap sans l'écran de bienvenue (`onboarding.json`).
- Sensibilité des souris Razer dans la pop-up de survol : la valeur actuelle est relue dans la souris, et cinq paliers (400 à 6 400 DPI) la changent en un clic.
- Réglages du casque HyperX dans la pop-up de survol : retour de voix (avec son volume), extinction automatique (jamais, 10, 20, 30 ou 60 min) et annonces vocales. Le casque ne sait pas relire ces réglages : Voltine affiche la dernière valeur envoyée, et prévient si le casque est éteint.
- Chiffres clés dans la pop-up de survol : sous la courbe, trois tuiles parmi l'heure où l'appareil sera vide (ou plein s'il charge), l'autonomie d'une charge, la santé de la batterie et l'usage de la semaine.
- Emplacement des dongles dans l'écran « Diagnostic » : Voltine remonte l'arbre USB de Windows pour chaque dongle et signale un hub chargé (3 autres appareils ou plus, ou une webcam, un disque, une carte son), un disque USB sur le même hub (bruit USB 3 autour de 2,4 GHz) et un port en façade quand le firmware du PC le précise. Chaque dongle est dessiné avec son chemin PC → hub → dongle et ses voisins, et chaque défaut donne un conseil.
- Diagnostic des logiciels des marques : l'écran « Diagnostic » repère Razer Synapse, Logitech G HUB et Options+, Corsair iCUE, SteelSeries GG, HyperX NGENUITY, Armoury Crate, Glorious CORE et Turtle Beach Swarm quand ils tournent. Si le dongle de la marque est branché mais qu'aucune batterie n'en sort, il explique quoi faire (quitter le logiciel, vérifier avec « Analyser », couper son lancement au démarrage, avec un bouton vers Paramètres > Applications > Démarrage) ; sinon il indique que le logiciel cohabite. Seuls les noms des exécutables en cours sont lus.
- Écran « Diagnostic » (depuis les réglages ou le menu du tray) : qualité de connexion de chaque appareil. Voltine mesure le temps de réponse du dongle à chaque lecture et compte les décrochages (l'appareil ne répond plus pendant que tu utilises le PC, puis revient), puis donne un verdict (« Connexion stable », « instable », « fragile ») et des conseils concrets, par exemple « Rapproche le dongle, ton Wi-Fi 2,4 GHz le brouille » quand le PC est connecté en Wi-Fi 2,4 GHz. Tout est mesuré en mémoire avec les lectures habituelles, rien de plus n'est envoyé aux appareils.
- API locale pour d'autres outils : Réglages > Intégrations > API locale ouvre une petite API HTTP en lecture seule sur `http://127.0.0.1:22880` (port modifiable) : liste des appareils avec pourcentage, charge, seuil et temps restant, un appareil, le plus bas, ou juste le pourcentage en texte brut. Coupée par défaut et limitée au PC ; l'option « Réseau local » l'ouvre à Home Assistant sur un autre appareil, avec un jeton obligatoire. La section donne des exemples prêts à copier, écrits avec tes appareils, pour Rainmeter, Home Assistant, Stream Deck et PowerShell. Documentation : `docs/local-api.md`.
- Plugin Stream Deck : une touche « Batterie » par appareil (ou pour le plus bas), avec son pictogramme, le pourcentage, une jauge colorée, l'éclair pendant la charge, grisée quand l'appareil est éteint. Le choix de l'appareil se fait dans les réglages de la touche (français ou anglais). Il lit l'API locale ; le fichier `.streamDeckPlugin` est joint à chaque Release. Sources dans `integrations/streamdeck`.
- Thèmes du widget de la barre des tâches, à choisir dans Réglages > Affichage avec un aperçu de chaque thème : « Classique » (le rendu actuel), « Accent Windows » (la couleur d'accent de Windows), « Néon » (couleurs vives qui brillent), « Mono » (une seule couleur) et « Fond d'écran » (la teinte dominante du fond d'écran, suivie quand il change). Les couleurs empruntées à Windows sont ajustées pour rester lisibles sur la barre claire ou sombre, et une batterie sous le seuil reste rouge quel que soit le thème.
- Comparateur d'autonomie réelle : nouvel écran « Comparer avec les autres utilisateurs » (sous la santé de la batterie). Pour chaque appareil, ton autonomie par charge posée sur la plage des autres utilisateurs du même modèle, et un bouton « Partager ma mesure » qui ouvre une issue GitHub préremplie (modèle, type, heures par charge sur les 3 derniers mois mesurés, santé), relue et envoyée par l'utilisateur. En dessous, tous les modèles mesurés, les plus endurants d'abord, avec recherche et filtre par type. La synthèse est recalculée par le workflow du site à chaque partage et publiée sur la page « Battery life » du site ; l'appli ne la télécharge qu'à l'ouverture de l'écran.
- Records et badges : nouvelle section des réglages avec, pour chaque appareil, sa plus longue autonomie sur une charge (en jours et en heures d'usage, avec la date), ses jours d'affilée sans tomber à 0 % et son temps d'utilisation total. Cinq badges à trois paliers (bronze, argent, or) se débloquent avec l'usage : « Jamais à plat » (7, 30, 100 jours sans 0 %), « Marathon » (2, 5, 10 jours sur une charge), « Fidèle » (25, 100, 500 h), « Recharge zen » (rechargé avant 20 %) et « Sur le fil » (rechargé entre 2 et 5 %). Les compteurs sont gardés dans `records.json` et démarrent avec l'historique des 7 derniers jours.
- Valeur de revente : la fiche de chaque appareil estime ce qu'il vaut d'occasion à partir de son prix d'achat (saisi, ou prix public conseillé pour la Naga V3 Pro et le Cloud Alpha Wireless), de son âge et de la santé de sa batterie, avec une fourchette et le détail du calcul. Le bouton « Créer le rapport d'état » produit une image à joindre à une annonce (santé mesurée, autonomie, firmware, estimation), à copier ou à enregistrer dans Téléchargements.
- Batterie de rechange : la fiche de chaque appareil dit si sa batterie se remplace (piles, guide pas à pas, ou batterie interne à faire changer par la marque), avec la référence et la difficulté quand elles sont connues, et des boutons vers le guide, la pièce ou une recherche iFixit. Quand la santé passe sous 80 %, un rappel apparaît en tête. Fiches vérifiées pour les manettes Xbox, DualSense, DualSense Edge, DualShock 4, Razer Naga V3 Pro et HyperX Cloud Alpha Wireless ; conseils par type d'appareil pour les autres.
- Journal de chaque appareil : dans « Tous les appareils », un clic sur un appareil ouvre sa fiche, avec son âge, sa version de firmware, une ligne de vie de son arrivée à aujourd'hui et un journal écrit tout seul : nouvel appareil, renommé, firmware mis à jour (« de v1.02 à v1.04 »), de retour après au moins 7 jours d'absence, et batterie remplacée, déduite d'un bond de l'autonomie par charge alors que la batterie était usée. Gardé dans `journal.json` ; au premier lancement, les appareils déjà connus y entrent à leur date d'arrivée.
- Pop-up au survol du widget : laisser la souris sur une pastille ouvre, juste au-dessus, une petite carte en verre avec la batterie, le temps restant et la courbe des 6 dernières heures. Pour un casque, elle contrôle aussi le micro : « Couper » coupe tous les micros d'un clic, et la liste des applis qui ont le micro ouvert (Discord, Chrome, OBS…) permet d'en couper une seule. La carte ne prend jamais le focus (rien ne sort d'un jeu), se cache dès que la souris s'en va et n'existe pas au repos. Un casque dont le micro est coupé porte un petit badge rouge dans le widget.
- Garantie : dans « Santé de la batterie », chaque appareil accepte sa date d'achat et la durée de sa garantie (2 ans par défaut, la garantie légale en Europe). Voltine affiche la date de fin, le temps restant et si l'usure est normale pour l'âge de la batterie (moins de 10 points de santé perdus par an, avec 5 points de marge). Dans les 60 derniers jours, si l'usure est anormale, une notification conseille de contacter le fabricant, une seule fois par date de fin (`warranty.json`).
- Détection de décharge inhabituelle : quand un appareil se vide au moins deux fois plus vite que d'habitude sur les 3 dernières heures, sa carte affiche un encart (« Se vide 2,6× plus vite que d'habitude », vitesse actuelle et habituelle) avec la cause probable : usage plus intense (éclairage RGB, fréquence d'interrogation, volume), firmware ou logiciel si la hausse dure depuis plus d'un jour, ou batterie qui fatigue si la jauge chute par à-coups ou que la santé est sous 80 %. Une notification part au plus une fois par jour et par appareil ; réglage « Décharge inhabituelle » pour la couper.
- Prévision de fin de vie : dès trois mois mesurés, la section « Santé de la batterie » prolonge la tendance de l'autonomie et annonce quand la batterie passera sous 70 % de sa meilleure autonomie (seuil de fin de vie des fabricants), ex. « Sous 70 % vers mars 2028 · dans 15 mois », avec les points de santé perdus par an et une frise. Une batterie qui ne s'use pas, ou trop lentement pour passer sous 70 % avant 10 ans, n'a pas de date.
- Bilan énergie : nouvelle section dans les réglages avec l'électricité tirée de la prise par tous les appareils (en kWh, comparée à des recharges de smartphone) et le nombre de recharges par mois. Pour chaque appareil : son rythme de recharge, deux habitudes qui comptent pour la batterie (rebranché sous 10 %, laissé branché à 100 %) et une durée de vie estimée à ce rythme, comparée à celle d'habitudes idéales, avec un conseil. Registre mensuel gardé 24 mois dans `energy.json`, démarré avec l'historique des 7 derniers jours. Les kWh sont estimés avec la capacité d'un appareil typique, et c'est écrit dans l'interface.
- Base d'appareils participative : dans « Tous les appareils », la section « Contribuer » cherche les appareils branchés que Voltine ne sait pas encore lire et permet d'en signaler un en un clic. Le texte exact du rapport (identifiants USB, marque, modèle, collections HID) s'affiche avant l'envoi ; le bouton ouvre une issue GitHub préremplie que l'utilisateur relit et envoie lui-même. Ni numéro de série, ni nom d'utilisateur, ni appareil Bluetooth. Accessible aussi depuis l'état « Aucun appareil détecté ».
- Bilan de la semaine : nouvelle section « Cette semaine » dans les réglages, avec le temps d'utilisation sur 7 jours, une barre par jour, et pour chaque appareil combien de jours une charge a tenu et le nombre de recharges. Le dimanche à partir de 19 h, une notification résume la semaine (« 18 h d'utilisation. Ta souris a tenu 3,2 jours par charge, ton casque 1,1 jour. »), une seule fois par semaine ; réglage « Rapport du dimanche soir » pour la couper.
- Santé de la batterie, mois après mois : Voltine mesure combien de temps chaque batterie tient sur une charge complète et le note chaque mois (24 mois gardés dans `health.json`). Les réglages montrent une barre par mois, la meilleure autonomie en pointillés et un verdict (« Comme neuve », « Bonne », « Fatiguée », « Usée ») dès le deuxième mois mesuré. Au premier lancement, le registre démarre avec l'historique des 7 derniers jours.
- Temps restant « à ton rythme » : Voltine apprend la consommation de chaque appareil sur son historique (les jours récents comptent le plus) et affiche combien de temps il va encore tenir, ex. « Souris : 64 % · ≈ 6 h 20 restantes ». Pendant la charge : « plein dans ≈ 40 min ». Visible dans l'infobulle du tray, sur les cartes des réglages et dans le résumé. Rien ne s'affiche tant qu'il n'y a pas assez de mesures (2 h d'usage).
- Annonce vocale : Ctrl+Alt+V (modifiable dans Réglages > Général > Annonce vocale) fait dire à Windows le niveau de chaque batterie, ex. « Casque, 40 pour cent. Souris, 15 pour cent, à recharger. », pratique en jeu sans quitter l'écran. La voix est celle de Windows, dans la langue de l'appli (une voix française si elle est installée, sinon la voix par défaut). Réappuyer coupe l'annonce. Aussi depuis le menu du tray (« Annoncer les batteries ») et le bouton « Écouter » des réglages, qui s'anime pendant l'annonce.

### Modifié

- L'installateur s'appelle maintenant Voltine (`Voltine_x.y.z_x64-setup.exe`) et installe `voltine.exe` dans `%LOCALAPPDATA%\Voltine`. S'il trouve une installation de BatteryStack, il la ferme et la désinstalle en gardant les réglages, l'historique et le lancement au démarrage, que Voltine reprend à son premier lancement. L'entrée du menu Démarrer, d'« Applications installées » et du Gestionnaire des tâches devient Voltine. Le plugin Stream Deck s'affiche sous le nom Voltine (les touches déjà posées restent en place).
- La fenêtre ne relit plus que les données de l'écran ouvert à chaque lecture des batteries (par exemple la courbe et la semaine dans l'onglet « Aperçu »), au lieu des 9 registres à chaque fois. Changer d'écran charge ce qui lui manque.
- BatteryStack devient **Voltine**, avec une nouvelle identité : logo en gélule-pile qui se remplit (mandarine et grenadine), police de marque Outfit embarquée pour les titres, les valeurs et les pourcentages (le texte reste en Segoe UI Variable), accent brique en thème clair et mandarine en thème sombre. Le nom change dans l'infobulle et le menu du tray, les fenêtres, le widget, les rapports d'état, le README et le site. Les réglages, l'historique et le lancement au démarrage ne bougent pas ; le nom de l'installateur et du dossier d'installation suivra dans une mise à jour à part.
- La fiche d'un appareil s'ouvre de partout : un clic sur sa pastille du widget, sur son icône dans la zone de notification ou sur sa ligne dans le résumé Ctrl+Alt+B, et le bouton « Ouvrir la fiche » de la pop-up de survol. Dans le menu du tray, « Tous les appareils… » devient « Mes appareils… ».
- Nouvelle interface organisée par appareil. La fenêtre s'ouvre sur « Mes appareils » : un bloc « À regarder » regroupe les alertes du moment (batterie faible, décharge inhabituelle), puis les appareils connectés, ceux hors ligne et trois chiffres de la semaine. Un clic sur un appareil ouvre sa fiche, avec un grand pourcentage, son temps restant et trois onglets : « Aperçu » (décharge inhabituelle, courbe, sa semaine), « Santé » (santé et garantie, records, énergie, comparaison, journal, revente, pièces) et « Réglages » (son seuil d'alerte, son icône dans la barre des tâches, l'oublier). Les réglages communs (alertes, widget, raccourcis, langue…) passent derrière l'icône en haut à droite. L'écran « Tous les appareils » est fondu dans l'accueil, et chaque écran a son adresse : F5 et le bouton précédent restent au même endroit.
- Widget : un appareil qui s'éteint ou dont le dongle est débranché ne disparaît plus de la barre des tâches. Il garde sa place, avec son pictogramme estompé et un petit logo rouge « prise débranchée » à la place du pourcentage et de la jauge. Les pastilles suivent l'ordre dans lequel Voltine a découvert les appareils, pour que rien ne bouge quand l'un se déconnecte. « Oublier » ou « Masquer » retire la pastille.

### Corrigé

- Le widget de la barre des tâches fait maintenant partie de la barre, comme la météo de Windows 11, au lieu d'être posé par-dessus tout l'écran. Un onglet qu'on fait glisser sur la barre passe devant lui, et quand une fenêtre passe en plein écran il disparaît avec la barre, sans attendre qu'on clique dessus. En masquage automatique, il glisse avec la barre.

## [0.3.1] - 2026-12-05

### Modifié

- Les animations (widget, réglages, résumé) jouent maintenant même quand les effets d'animation de Windows sont désactivés : avant, elles étaient toutes coupées.

## [0.3.0] - 2026-12-05

### Ajouté

- Interface en anglais : réglages, résumé, menu et infobulles du tray, notifications. La langue suit celle de Windows (français si Windows est en français, anglais sinon) et peut être forcée dans Réglages > Général > Langue.
- BatteryStack se souvient des appareils déjà détectés : quand l'un d'eux est éteint ou débranché, il reste dans les réglages, marqué « Non connecté », avec sa dernière batterie connue et l'heure à laquelle il a été vu.
- Écran « Tous les appareils » (depuis les réglages ou le menu du tray) : appareils connectés et non connectés, et un bouton pour oublier un appareil qui ne sert plus.
- Le widget de la barre des tâches montre quand un appareil charge : un petit éclair vert apparaît juste après son pourcentage, le même que sur les icônes du tray, et la jauge s'allonge dessous.
- Widget animé : au survol, le fond et le contour de la pastille apparaissent en fondu ; quand le pourcentage change, les chiffres qui changent roulent comme un compteur et la jauge glisse jusqu'à sa nouvelle longueur ; pendant la charge, un reflet parcourt la jauge ; le widget apparaît en fondu. Tout est instantané si les effets d'animation de Windows sont désactivés, et rien ne tourne quand rien ne bouge.
- Réglages et résumé animés : les pourcentages roulent comme un compteur quand ils changent, la page et les cartes apparaissent en glissant l'une après l'autre, le liseré des cartes s'éclaire au survol et un halo respire autour de la pastille « en charge ». Tout est coupé si Windows demande moins d'animations.

### Corrigé

- Mettre à jour BatteryStack ne demande plus de désinstaller l'ancienne version ni de lancer l'installateur en administrateur : l'installateur ferme l'appli, remplace les fichiers en place (même dossier, sans redemander où installer) puis propose de la relancer.
- Le widget de la barre des tâches ne clignote plus et ne se replace plus par-dessus la météo quand on ouvre la météo ou un menu de la barre des tâches.

## [0.2.0] - 2026-12-04

### Ajouté

- Source Glorious : batterie des souris Model O, O-, D et D- Wireless (première génération) via leur dongle ou leur câble ; la souris reste affichée pendant sa mise en veille et charge quand elle est branchée. Non vérifié sur du vrai matériel.
- Site vitrine sur GitHub Pages (`site/`) avec une page par marque, un plan du site et une image de partage pour les réseaux sociaux.
- Source ASUS : batterie et état de charge des souris sans fil ROG et TUF Gaming (Keris, Gladius, Chakram, Harpe, Pugio II, Spatha X, Strix Impact, Strix Carry, TUF M4…) via leur dongle, le récepteur Omni ou le câble ; la souris reste affichée pendant sa mise en veille. Non vérifié sur du vrai matériel.
- Source Turtle Beach : batterie de la souris Kone Pro Air (gamme ROCCAT) via son dongle ou son câble ; la souris disparaît du tray quand elle est éteinte. Non vérifié sur du vrai matériel.

### Modifié

- Les pastilles du widget de la barre des tâches adoptent le style des boutons de Windows 11 : plus de contour au repos, coins de 4 px, et au survol un fond discret avec un liseré plus clair en haut.

### Corrigé

- Le widget de la barre des tâches disparaît aussitôt qu'un jeu passe en plein écran (Alt+Tab compris), au lieu de rester visible plusieurs secondes, et revient tout aussi vite à la sortie.
- Le raccourci du résumé (Ctrl+Alt+B) ouvre bien le panneau : il ne bloquait plus en silence ; une notification prévient si le raccourci est déjà pris par une autre appli.
- « Lancer au démarrage de Windows » relance bien l'appli à l'ouverture de session : le chemin de l'exe est maintenant écrit entre guillemets dans le registre, une entrée désactivée dans le Gestionnaire des tâches est réactivée quand on coche la case, et une ancienne entrée cassée est réparée au lancement suivant.
- La Razer Naga V3 Pro reste détectée quand on la branche directement en câble, sans le dongle : son identifiant USB câble est reconnu, et une souris Razer connue est aussi retrouvée par son nom USB. Elle garde le même nom et les mêmes réglages qu'en sans-fil.
- Le widget de la barre des tâches ne recouvre plus la météo de Windows 11 quand les icônes sont alignées à gauche : il se place juste à sa gauche et suit ses changements de largeur.

## [0.1.0] - 2026-12-02

### Ajouté

- Icône dans la zone de notification avec le pourcentage de l'appareil le plus faible, colorée selon le niveau.
- Infobulle avec la batterie de chaque appareil.
- Menu clic droit : Actualiser, Réglages, Quitter.
- Source Bluetooth : lecture de `DEVPKEY_Bluetooth_Battery` via SetupAPI, sans PowerShell.
- Structure de sources extensible pour ajouter des marques (dongles 2,4 GHz).
- Fenêtre de réglages React : seuil d'alerte, notifications, fréquence de lecture, appareils masqués, lancement au démarrage.
- Notification Windows quand une batterie passe sous le seuil.
- Exemple `scan` pour diagnostiquer ce que Windows remonte.
- Source Razer : batterie de la Razer Naga V3 Pro (et de la Naga Pro, à confirmer) via son dongle HyperSpeed, par le protocole HID de Razer.
- Exemple `hid_scan` pour lister les périphériques HID et tester la commande batterie Razer.
- Source HyperX : batterie du HyperX Cloud Alpha Wireless via son dongle ; le casque disparaît du tray quand il est éteint.
- Source Logitech : batterie et état de charge des appareils HID++ 2.0 (souris, claviers, casques) derrière un récepteur Unifying, Bolt ou Lightspeed, ou branchés en USB ; nom et type lus sur l'appareil. Non vérifié sur du vrai matériel.
- `hid_scan` teste aussi les commandes HyperX et affiche les réponses brutes.
- Source SteelSeries : batterie et état de charge des casques sans fil Arctis (7, 1, 7X, 7P, 9, 7+, Nova 5, Nova 7, Nova Pro Wireless) via leur dongle. Non vérifié sur du vrai matériel.
- Une icône par appareil dans la zone de notification, avec un pictogramme selon le type (casque, souris, manette, clavier) et le pourcentage ; chaque appareil garde le même emplacement d'un lancement à l'autre.
- Source Corsair : batterie des casques sans fil Corsair (Void, Void Pro, Void Elite, HS70, Void Wireless v2, Virtuoso Max, HS80 Max) via leur dongle. Non vérifié sur du vrai matériel.
- Icônes du tray dans le style de Windows 11 : grand pictogramme au trait, blanc ou noir selon le thème de la barre des tâches, pourcentage en petit et coloré dans le coin, dessin à la taille exacte de l'écran (125 %, 150 %…).
- Widget optionnel dans la barre des tâches : une pastille translucide par appareil (pictogramme, pourcentage, jauge) à gauche de la zone de notification, caché en plein écran.
- Source Xbox : batterie et état de charge des manettes Xbox (adaptateur sans fil, Bluetooth ou câble) via l'API Windows des manettes, sans processus externe. Non vérifié sur du vrai matériel.
- État de charge : éclair sur l'icône et dans les réglages quand un appareil charge (HyperX, Razer), notification « Charge terminée » à 100 %, et pas d'alerte de batterie faible pendant la charge.
- Source PlayStation : batterie et état de charge des manettes DualShock 4 et DualSense en USB ou avec l'adaptateur sans fil DualShock 4 ; en Bluetooth, seulement si un autre logiciel (Steam…) a déjà activé les rapports complets. Non vérifié sur du vrai matériel.
- Seuil d'alerte par appareil : chaque appareil peut avoir son propre seuil, réglé sur une jauge dans les réglages ; les autres suivent le seuil par défaut.
- Raccourci clavier global (Ctrl+Alt+B par défaut, modifiable dans les réglages) qui ouvre un résumé de toutes les batteries : panneau en verre acrylique au-dessus de la zone de notification, une cellule remplie par appareil, fermé par Échap ou un clic ailleurs.
- Mode jeu (activé par défaut) : aucune notification tant qu'un jeu, une vidéo ou une présentation est en plein écran ; elles partent à la sortie, regroupées en une seule.
- Historique sur 7 jours : courbe de batterie par appareil dans les réglages (recharges en vert, seuil en pointillés, survol pour lire un point), autonomie en usage, nombre de recharges et tendance d'usure. Fichier compact `history.json`, écrit au plus toutes les 15 minutes, points de plus de 7 jours supprimés.
- Mode démo (`npm run dev:demo`) : appareils factices qui varient toutes les 3 secondes, pour tester l'interface sans périphériques.
- Fenêtre de réglages au style de Windows 11 : fond Mica natif (Windows 11), cartes en verre dépoli, thèmes clair et sombre, police Segoe UI Variable.
- Carte par appareil avec pictogramme, grand pourcentage et jauge en forme de pile ; un repère sur chaque jauge suit le seuil d'alerte en direct.
- Interrupteurs, curseur et liste déroulante dessinés comme ceux de Windows 11, avec focus clavier visible et prise en charge du contraste élevé.

[Non publié]: https://github.com/FreeZe060/BatteryStack/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/FreeZe060/BatteryStack/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/FreeZe060/BatteryStack/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/FreeZe060/BatteryStack/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/FreeZe060/BatteryStack/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/FreeZe060/BatteryStack/releases/tag/v0.1.0
