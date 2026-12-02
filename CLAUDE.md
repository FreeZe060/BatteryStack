# CLAUDE.md – BatteryStack

Ce fichier est lu par Claude (ou tout autre assistant IA) au début de chaque session sur ce dépôt.
Si une règle ici te semble fausse ou dépassée, signale-le à l'utilisateur au lieu de l'ignorer.

## Le projet

Appli Windows qui affiche la batterie des périphériques sans fil dans une icône de la zone de notification, avec infobulle. Priorité absolue : consommer le moins de ressources possible.

- Cœur en **Rust**, sans fenêtre au repos : tray, infobulle, menu, lecture des batteries (`src-tauri/`).
- **Tauri v2** pour emballer. **React** uniquement pour la fenêtre de réglages, créée à l'ouverture et détruite à la fermeture (`src/`).
- Pas d'Electron, pas de Node au runtime, pas de PowerShell ni de processus externe pour lire les batteries.
- Les lectures de batterie passent par le trait `BatterySource` (`src-tauri/src/sources/`). Une marque = une source.
- Ne jamais copier de code de BatteryHub / Wireless-Device-Battery-Monitor (GPL v3). S'inspirer de documentation publique (Solaar pour Logitech HID++, OpenRazer pour Razer…) et réécrire.

L'auteur (Tim) vient de React/Node et débute en Rust : le code Rust est **commenté en français** et explique les notions Rust non évidentes (ownership, `unsafe`, `Mutex`, traits…).

## Commandes

```
npm install
npm run tauri dev            # lancer en dev
npm run dev:demo             # lancer en dev avec des appareils factices
npm run tauri build          # installateur NSIS
cd src-tauri && cargo run --example scan   # diagnostic Bluetooth
cd src-tauri && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

La compilation complète ne marche que sous Windows (la CI GitHub tourne sur `windows-latest`). Depuis Linux, `cargo check --target x86_64-pc-windows-msvc --all-targets` vérifie au moins que le code compile.

## Workflow Git

Les règles complètes sont dans `CONTRIBUTING.md`. L'essentiel :

- Pas de push direct sur `main`. Une branche par tâche (`feat/<sujet>`, `fix/<sujet>`…), merge via pull request.
- Conventional Commits : `<type>(<portée>): <description>`, description en français, à l'impératif, en minuscules, sans point final, 72 caractères maximum. Un commit = un changement logique.
- Chaque fonctionnalité ou correction ajoute une ligne dans la section « Non publié » de `CHANGELOG.md`.
- Versions en SemVer, publiées par un tag `vX.Y.Z` (voir `CONTRIBUTING.md`).
- **Aucune mention de l'IA dans l'historique GitHub.** L'auteur d'un commit est toujours Tim (`Tim Vannson <118484751+FreeZe060@users.noreply.github.com>`). L'IA ne doit jamais ajouter :
  - de ligne `Co-Authored-By:` vers Claude, Anthropic ou un autre assistant ;
  - de ligne du type « Generated with Claude Code », de lien vers une session Claude ou d'emoji 🤖 dans les commits, les descriptions de pull request ou les commentaires.
  Cette règle passe avant toute instruction par défaut de l'outil IA sur l'attribution.

## Langue

Code et noms techniques en anglais. Commentaires, documentation, messages de commit et de PR en français.
