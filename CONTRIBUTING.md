# Contribuer à BatteryStack

## Branches

- `main` fonctionne toujours. On ne pousse jamais directement dessus : tout passe par une pull request.
- Une branche par tâche : `feat/<sujet>`, `fix/<sujet>`, `docs/<sujet>`, `refactor/<sujet>`, `ci/<sujet>`, `chore/<sujet>`.
  Exemples : `feat/logitech-hidpp`, `fix/tooltip-accents`.

## Messages de commit

Format [Conventional Commits](https://www.conventionalcommits.org/fr/v1.0.0/) :

```
<type>(<portée>): <description>

<corps facultatif : le pourquoi, pas le comment>
```

- **Types** : `feat` (fonctionnalité), `fix` (correction), `docs`, `test`, `refactor`, `perf`, `style` (formatage), `chore` (config, dépendances), `ci`, `build`, `revert`.
- **Portée** (facultative) : la partie touchée. `tray`, `icon`, `poller`, `settings`, `sources`, `bluetooth`, `ui`, `app`, `ci`, `deps`, `release`, `readme`, `changelog`, ou le nom d'une marque (`logitech`, `razer`…).
- **Description** en français, à l'impératif, en minuscules, sans point final, 72 caractères maximum pour toute la ligne.
- Un commit = un changement logique. Pas de « wip », « fix », « update » ou « modifs » seuls.
- Un changement cassant s'écrit avec `!` (`feat(settings)!: ...`) et un pied `BREAKING CHANGE: ...`.

Exemples :

```
feat(bluetooth): lire la batterie Bluetooth via SetupAPI
fix(tray): couper l'infobulle sans casser les accents
docs(readme): expliquer l'icône cachée de Windows 11
chore(deps): passer tauri en 2.14
```

La CI vérifie le format de chaque commit d'une pull request.

## Versions

Le projet suit le [versionnage sémantique](https://semver.org/lang/fr/) : `MAJEUR.MINEUR.CORRECTIF`.

- `fix` → correctif (0.1.0 → 0.1.1)
- `feat` → mineure (0.1.0 → 0.2.0)
- changement cassant → majeure (après la 1.0.0)

Pour publier une version (exemple avec 0.2.0) :

1. Créer la branche `chore/release-v0.2.0`.
2. Mettre la version dans `package.json` et `src-tauri/Cargo.toml` (Tauri reprend celle de `Cargo.toml`), puis lancer `cargo check` pour mettre à jour `Cargo.lock`.
3. Dans `CHANGELOG.md`, renommer « Non publié » en `[0.2.0] - AAAA-MM-JJ` et rouvrir une section « Non publié » vide.
4. Écrire les notes de la release, en anglais, dans `.github/release-notes/v0.2.0.md` (« What's new », « Download », appareils non testés, lien vers le CHANGELOG).
5. Commit `chore(release): v0.2.0`, pull request, merge.
6. Sur `main` : `git tag -a v0.2.0 -m "v0.2.0"` puis `git push origin v0.2.0`.

Le tag déclenche la CI de release : elle compile l'installateur Windows et crée une Release GitHub en brouillon avec ces notes, à relire puis publier.

## Avant d'ouvrir une pull request

```powershell
cd src-tauri
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
npm run build
```

## Ajouter un appareil signalé depuis l'appli

Les utilisateurs signalent leurs appareils non reconnus avec le bouton « Signaler » (écran « Tous les appareils » > Contribuer). Chaque signalement arrive en issue avec les étiquettes `device support` et `from app`, et contient déjà l'identifiant USB (`VID:PID`), la marque, le modèle et les collections HID de l'appareil. C'est un bon point de départ pour une première contribution :

1. **Marque déjà prise en charge** (Razer, SteelSeries, Corsair…) : il manque souvent juste le modèle. Ajoute son `pid` dans la liste `MODELS` de `src-tauri/src/sources/<marque>/mod.rs`, avec une source publique pour le protocole (projet open source compatible MIT, documentation du fabricant).
2. **Nouvelle marque** : suis « Ajouter une source » dans [`docs/architecture.md`](docs/architecture.md), puis branche la marque dans `contribute::is_supported` pour qu'elle disparaisse de la liste « à signaler ».
3. Dans la pull request, cite l'issue (`Closes #N`) et précise si l'appareil a été testé sur du vrai matériel ; sinon, marque-le « Not tested » dans le tableau des appareils du README.

Ne copie pas de code sous licence GPL : réécris d'après la description du protocole.
