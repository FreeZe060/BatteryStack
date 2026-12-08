# Design system de la fenêtre de réglages

La fenêtre de réglages ressemble à une appli native de Windows 11 (Paramètres,
WinUI 3) : du verre dépoli posé sur le matériau **Mica** du système. Ce guide
liste les jetons et les composants à réutiliser pour tout nouvel écran, afin que
l'appli garde une seule apparence.

## Principes

1. **Windows dessine le fond.** Sous Windows 11, `src-tauri/src/window.rs`
   active Mica sur la fenêtre (effet natif, aucun flou CSS, aucun coût pour
   l'appli) et le front reçoit la classe `mica` sur `<html>`. Sous Windows 10 ou
   dans un navigateur, `--backdrop` peint un fond opaque. Ne jamais ajouter de
   `backdrop-filter` : il coûte cher et Mica fait déjà le travail.
2. **Trois couches, pas plus.** Fond Mica → carte de réglages (`.card`,
   `--layer`) → carte mise en avant (`.device-card`, `--layer-raised`, ombre
   plus marquée, rayon 12 px). Plus une couche est haute, plus elle est opaque,
   arrondie et ombrée.
3. **Un seul élément phare par écran.** Ici, la jauge de batterie et son repère
   de seuil. Le reste reste calme : lignes de réglages façon Paramètres.
4. **Les couleurs de niveau sont celles du tray.** Vert, orange, rouge viennent
   de `src-tauri/src/icon.rs` (palettes `LIGHT` et `DARK`). Les changer des deux
   côtés à la fois.
   La charge se signale partout par le même éclair vert (`good`) : en haut à
   droite des icônes du tray, juste après le pourcentage dans le widget de la
   barre des tâches (`icon::bolt_coverage`).
5. **Le thème suit Windows.** Clair ou sombre via `prefers-color-scheme` : on
   ne redéfinit que les variables dans le bloc sombre, jamais les composants.
6. **Des micro-animations courtes et calmes.** À l'ouverture, les blocs de
   la page glissent en place l'un après l'autre et les jauges se remplissent.
   Ensuite, un mouvement ne vient que d'un changement : chiffres qui roulent
   quand le pourcentage change (`RollingNumber`, même mouvement que le widget
   de la barre des tâches), liseré qui s'éclaire au survol d'une carte, halo
   qui respire autour de la pastille « en charge », reflet sur la jauge
   pendant la charge. Toujours la courbe `--ease`, jamais plus de 0,5 s
   (sauf les boucles de charge), jamais de saut ni de rebond. Elles restent
   actives même si Windows demande moins d'animations (choix assumé : aucune
   règle `prefers-reduced-motion`) ; d'où l'exigence de mouvements courts,
   sans clignotement ni grand déplacement.

## Identité Voltine

- **Logo** : une gélule-pile qui se remplit (contour blanc, borne à droite,
  niveau plein aux deux tiers) sur un carré arrondi en dégradé mandarine
  `#FF9A4D` → grenadine `#FF5E7A`. Composant `src/components/BrandMark.tsx`, source de l'icône
  `app-icon.png` (régénérer les icônes avec `npx tauri icon app-icon.png`).
- **Accent** : brique `#C2410C` en clair, mandarine `#FF9A4D` en sombre. Il sert
  aux contrôles et aux liens, jamais aux niveaux de batterie.
- **Prune** `#2A1B3D` et **crème** `#FFF4EA` pour les supports de marque (site,
  images de partage).

## Jetons (`src/styles.css`, en tête de fichier)

| Groupe | Variables | Usage |
| --- | --- | --- |
| Police | `--font`, `--font-display` | Segoe UI Variable Text pour le texte ; Outfit (police de marque, embarquée dans `src/assets/fonts`) pour les titres, valeurs et pourcentages de 20 px et plus |
| Texte | `--text`, `--text-secondary`, `--text-tertiary` | Titres, descriptions, indications |
| Couches | `--layer`, `--layer-raised`, `--layer-stroke`, `--layer-highlight`, `--divider`, `--subtle` | Cartes, séparateurs, fonds discrets (tuile, piste) |
| Ombres | `--shadow-layer`, `--shadow-raised` | Carte posée, carte surélevée |
| Contrôles | `--control`, `--control-hover`, `--control-stroke`, `--control-stroke-bottom`, `--control-strong`, `--accent`, `--accent-hover`, `--on-accent`, `--focus` | Boutons, listes, interrupteurs, curseurs |
| Niveaux | `--good`, `--warning`, `--critical` (texte) et `--*-fill` (remplissage) | Batterie |
| Rayons | `--radius-control` 4 px, `--radius-card` 8 px, `--radius-raised` 12 px | Selon l'importance |
| Espacement | `--space-1` à `--space-6` (4 à 24 px) | Multiples de 4, comme WinUI |
| Mouvement | `--ease` | Décélération Fluent |

Échelle typographique : 12/16 (description), 14/20 (texte, titre de section en
600), 20/28 (valeur), 28/36 (titre de page, Display 600), 32/40 (pourcentage).

## Composants

### `src/components/controls.tsx`

| Composant | Rôle | Notes |
| --- | --- | --- |
| `Section` | Titre de groupe (`h2`) + contenu | Titre en casse normale, pas de majuscules |
| `SettingRow` | Ligne « titre + description à gauche, contrôle à droite » | `below` pour un contrôle large (curseur). À mettre dans une `.card`, les séparateurs sont automatiques |
| `Switch` | Interrupteur on/off | `<input type="checkbox" role="switch">`, donc clavier et lecteur d'écran gratuits. `label` obligatoire |
| `Slider` | Curseur | `onInput` pendant le glissement, `onCommit` au relâchement (une seule écriture des réglages) |
| `Select` | Liste déroulante | Chevron dessiné en CSS : la CSP interdit les images `data:` |
| `Segmented` | Choix exclusif en ligne (2 à 4 options), pastille qui glisse sous l'option cochée | Vrais boutons radio ; `icon` et `hint` (petite étiquette d'accent) optionnels. Utilisé pour la langue |

Classes CSS utiles sans composant : `.card` (couche de réglages), `.button`
(bouton standard ; ajouter `.spinning` pour faire tourner son icône, `.danger`
pour une action destructrice confirmée), `.icon-button` (bouton discret à
icône seule, `aria-label` obligatoire),
`.value-badge` (valeur numérique à droite d'une ligne), `.info-bar` (erreur en
haut de page, `role="alert"`), `.empty` (état vide dans une carte).

### `src/components/DeviceCard.tsx`

- `DeviceCard` : la carte d'un appareil (tuile avec pictogramme, nom, type et
  source, grand pourcentage, jauge, interrupteur du tray).
- `BatteryGauge` : jauge en forme de pile avec le repère du seuil. Réutilisable
  seule (par exemple dans un historique ou une liste compacte).
- `batteryLevel(percent, threshold)` : `"good" | "warning" | "critical"`, mêmes
  règles que le tray.
- `describeDevice(device)` : « Casque, dongle HyperX ».
- `HourglassIcon` : petit sablier au trait devant un temps restant. La ligne
  sous le nom d'un appareil montre le temps restant « à ton rythme » dès que
  l'historique suffit (`.device-estimate` : durée en 600, « à ton rythme » en
  `--text-tertiary`), sinon le type et la source. Les durées passent par
  `t.duration(minutes)`, même rendu que les infobulles du tray.

### `src/components/RollingNumber.tsx`

- `RollingNumber` : affiche un nombre dont les chiffres qui changent roulent
  (vers le haut quand il monte, vers le bas quand il descend). À utiliser pour
  tout pourcentage affiché en grand.

### Écrans de la fenêtre (`src/screens/`, `src/router.ts`)

Une info sur un appareil vit dans la fiche de cet appareil, nulle part
ailleurs. Chaque écran a son ancre dans l'adresse (`src/router.ts`), donc F5,
le bouton précédent et Rust (`open_settings_at`) tombent au bon endroit :

- `#` **Accueil « Mes appareils »** (`Home.tsx`) : en-tête avec deux
  boutons-icônes (`.header-icon` : Actualiser, Réglages), bloc « À regarder »
  (`.attention`, toutes les alertes du moment, chacune mène à la fiche),
  cartes cliquables des appareils connectés (`.home-device`), liste « Hors
  ligne » (`KnownDeviceRow`), trois chiffres de la semaine (`.stat-strip`).
- `#appareil/<id>/<onglet>` **Fiche d'un appareil** (`DevicePage.tsx`) :
  fil d'Ariane (`.crumbs`), en-tête (`.device-hero` : tuile 56 px, grand
  pourcentage 56 px, temps restant, jauge), onglets façon Windows 11
  (`.device-tabs` : trait d'accent arrondi sous l'actif, flèches au clavier)
  « Aperçu », « Santé », « Réglages ». Les blocs réutilisés (santé, records,
  semaine, vie) ne répètent pas le nom de l'appareil dans la fiche.
- `#reglages` **Réglages de l'appli** (`AppSettings.tsx`) : ce qui vaut pour
  tous les appareils.
- `#comparer` (`Compare.tsx`) et `#signaler` (`ReportScreen.tsx`).

Un nouvel écran ou un nouveau bloc sur un appareil va dans un onglet de la
fiche, pas dans une nouvelle section de l'accueil. Textes des écrans :
`src/screens/messages.ts` (FR et EN).

- `KnownDeviceRow` : une ligne compacte par appareil, dans une `.card
  .known-list`. Pastille de présence sur la tuile (verte = connecté).
  Non connecté (`.away`) : tuile en pointillés, pastille creuse, pourcentage
  et mini-jauge en gris (la dernière batterie connue), « vu il y a… ».
  Oublier demande une confirmation dans la ligne (`.known-confirm`,
  `.button.danger`), jamais une boîte de dialogue.
- `src/known.ts` : `seenAgo` (« il y a 3 h », « hier à 18:04 »…) et les
  regroupements, fonctions pures.

### `src/components/ReportDevices.tsx` (section « Contribuer »)

Écran « Signaler un appareil » (`#signaler`, lien en bas de l'accueil) : signaler un appareil que Voltine ne
sait pas encore lire. L'en-tête porte une **balise** (tuile en pointillés
d'accent dont les ondes s'allument pendant la recherche) et le seul bouton
d'accent de l'écran (`.button.accent`, « Chercher »). Les résultats sont des
lignes de `.known-list`, tuile en pointillés (appareil inconnu).

- **Consentement dans la ligne**, jamais dans une boîte de dialogue :
  « Signaler » ouvre sous la ligne l'aperçu de l'issue (`.report-ticket`,
  texte exact en police à chasse fixe), trois engagements cochés en vert,
  puis « Annuler » et « Ouvrir sur GitHub » (accent, flèche sortante).
- Signalé : la tuile devient une coche verte pleine et la ligne dit merci.
- Les appareils « probables » (marques de jeu ou audio, nom qui évoque le
  sans-fil) sont montrés d'office ; un interrupteur montre les autres.
- `.link-button` : lien discret sous un état vide (« Ton appareil n'est pas
  reconnu ? Signale-le »), qui ouvre l'écran sur cette section.

### `src/Diagnostic.tsx` (écran « Diagnostic »)

Écran secondaire (`#diagnostic`), ouvert par une `.nav-row` sous « Tous les
appareils » ou par le menu du tray. Son élément phare est le **signal** de
l'en-tête (`.diag-hero`) : quatre barres qui s'allument selon le verdict
(4 stable, 2 instable, 1 fragile, balayage pendant l'analyse), dans une tuile
teintée et un halo de la même couleur (`--diag`). Dessous, les conseils
(`.diag-advice` : liseré gauche du ton, icône, étapes numérotées) puis une
ligne par appareil (`.diag-row` : pastille de verdict, mini-courbe des temps de
réponse avec les réponses lentes en orange).

### `src/Summary.tsx` (fenêtre « summary »)

Le résumé ouvert par le raccourci clavier. Même page que les réglages,
choisie dans `src/main.tsx` d'après le label de la fenêtre. Le fond est
l'**acrylique** de Windows 11 (celui des panneaux volume et réseau). Son
élément phare est la **pile de cellules** : une ligne par appareil, remplie
à hauteur de sa batterie avec la couleur du niveau, et un bord lumineux à
la surface. Seul mouvement : le panneau glisse vers le haut et les cellules
se remplissent l'une après l'autre à l'ouverture.

- `Keycaps` : un raccourci (« Ctrl+Alt+B ») dessiné touche par touche.
- `src/components/ShortcutField.tsx` : champ qui enregistre un raccourci
  (clic, puis la combinaison ; Échap annule, Retour arrière désactive).

### `src/components/HistoryChart.tsx`

- `HistoryChart` : la courbe de 7 jours d'un appareil, avec des onglets pour
  passer d'un appareil à l'autre. Une seule série par courbe, en `--accent`
  (pas de légende) ; recharges en bandes `--good-fill` très légères, seuil
  d'alerte en pointillés `--critical`. Les textes (repères 100/50, jours,
  bulle de survol) sont en HTML pour rester nets quelle que soit la largeur.
- Les calculs (autonomie, recharges, usure) sont dans `src/history.ts`,
  fonctions pures.

### `src/components/WeekReport.tsx`

- `WeekReport` : section « Cette semaine ». En haut, le temps d'utilisation
  en grand (`.week-number`, dégradé du texte vers `--accent`) et une barre
  par jour pour l'appareil le plus utilisé, aujourd'hui en plein ; puis une
  ligne par appareil (`.week-device`) avec « jours par charge » à droite ;
  en bas, l'interrupteur de la notification du dimanche (un `SettingRow`
  passé en `footer`). Mêmes chiffres que la notification (`report.rs`).
- `dailyHours(samples, today)` : heures d'utilisation par jour local.
### `src/components/BatteryHealth.tsx`

- `BatteryHealth` : section « Santé de la batterie ». Une ligne par appareil
  (`.health-row`) : en-tête comme une carte d'appareil, santé en grand à
  droite avec son verdict, puis une barre par mois (12 au plus) pour
  l'autonomie par charge. La meilleure autonomie est une ligne pointillée ;
  le dernier mois mesuré est plein (`.latest`), les autres en retrait ; un
  mois sans assez d'usage est hachuré. L'échelle va de la moitié du meilleur
  mois au meilleur, pour que l'usure se voie.
- `healthGrade(health)` : `"new" | "good" | "tired" | "worn"` (95, 85, 75 %),
  colorés avec les niveaux de batterie (vert, vert, orange, rouge).

### `src/components/Records.tsx`

- `Records` : section « Records et badges ». En haut, l'**étagère des
  badges** (`.badge-shelf`) : les deux records (« Jamais à plat »,
  « Marathon ») en grand sur la première ligne, les trois habitudes plus
  compactes dessous. Chaque badge prend la couleur de son palier (jetons
  `--bronze`, `--silver`, `--gold` et leurs `-fill`, clair et sombre) et
  porte une **petite pile** à trois cellules qui se remplit palier après
  palier, la cellule en cours à hauteur de la progression. À l'ouverture, les
  cellules se chargent l'une après l'autre (`cell-charge`), le seul
  mouvement de la section. Un badge verrouillé est au trait, en pointillés.
  Dessous, une ligne par appareil (`.records-device`) : plus longue charge,
  série sans 0 %, utilisation, en trois colonnes (`.records-facts`) ; une
  pastille verte « en cours » (`.record-live`) quand la charge actuelle bat
  déjà le record.
- `cellFills(badge)` : remplissage (0 à 1) de chaque cellule.

### `src/components/Pictogram.tsx`

Pictogrammes au trait des types d'appareil, sur la même grille 24 × 24 que les
icônes du tray. Ils prennent la couleur du texte (`currentColor`).

## Écrire les textes

- Chaque texte existe en français et en anglais : il s'écrit dans `src/i18n.ts`
  (objet `fr`, puis `en`, que TypeScript exige complet) et se lit avec
  `const t = useT()`. Côté Rust : `i18n::tr("…", "…")`. Aucun texte en dur
  dans un composant.
- En anglais : « 20% » sans espace, pas de tutoiement à traduire, même ton
  direct et court.
- Tutoiement, phrases courtes, casse normale (pas de MAJUSCULES pour les titres).
- Un titre de réglage dit ce qu'on règle ; la description dit l'effet concret
  (« Prévient quand un appareil passe sous le seuil. »).
- Une erreur dit ce qui n'a pas marché, puis le détail technique.
- Un état vide dit quoi faire pour le remplir.

## Accessibilité

- Chaque contrôle a un nom accessible (`label` des composants).
- Focus clavier visible partout (`:focus-visible`, contour 2 px).
- Contrastes AA dans les deux thèmes ; la couleur n'est jamais seule porteuse
  d'information (le pourcentage et « Batterie faible » sont écrits).
- Mode Contraste élevé de Windows (`forced-colors`) et réduction des animations
  pris en charge.

### `src/components/Integrations.tsx` (section « Intégrations »)

- Adresse de l'API locale : témoin `.api-pulse` (vert avec une onde qui
  s'élargit tant que le serveur répond, rouge s'il n'a pas démarré), adresse
  en police à chasse fixe (`.api-url`) et `CopyButton`.
- `CopyButton` : bouton « Copier » qui devient « Copié » (coche verte) pendant
  deux secondes. À réutiliser pour tout texte à copier.
- `.text-field` : champ texte façon TextBox de WinUI (souligné d'accent au
  focus). `PortField` l'utilise : enregistré au départ du champ ou sur Entrée.
- Exemples : un `Segmented` à quatre outils au-dessus d'un ticket
  (`.report-ticket` + `.report-preview`) dont le contenu est généré par
  `src/integrations.ts` avec les vrais appareils.

### `src/Compare.tsx` (écran « Comparer », `#comparer`)

Autonomie réelle des autres utilisateurs. Ouvert par une `.nav-row` sous la
santé de la batterie. Styles dans `src/Compare.css`.

- `.spectrum` : la plage d'un modèle sur une échelle en heures. Moustache
  min-max, bande p25-p75 en dégradé d'accent qui se déploie à l'ouverture,
  trait de la médiane, et repère « toi » (pastille cerclée + étiquette) sur
  les cartes de tes appareils. Bande hachurée quand il y a moins de 3 mesures.
- `.compare-card` : carte surélevée d'un de tes appareils (valeur en grand à
  droite, plage avec graduations, bouton d'accent « Partager ma mesure »).
- `.compare-row` : ligne du classement (rang, podium en accent, plage sans
  graduations). Une échelle par type d'appareil, pour que les casques ne
  tassent pas les souris.
- `.search-field` (champ de recherche WinUI, liseré d'accent au focus) et
  `.chips` (filtres en pastilles avec compteur) : réutilisables ailleurs.
- États : squelette pendant le chargement, base vide, base injoignable avec
  « Réessayer », bandeau « hors ligne » quand on affiche le cache.

