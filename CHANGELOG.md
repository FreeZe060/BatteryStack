# Changelog

Toutes les évolutions notables de BatteryStack sont notées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Non publié]

### Ajouté

- Icône dans la zone de notification avec le pourcentage de l'appareil le plus faible, colorée selon le niveau.
- Infobulle avec la batterie de chaque appareil.
- Menu clic droit : Actualiser, Réglages, Quitter.
- Source Bluetooth : lecture de `DEVPKEY_Bluetooth_Battery` via SetupAPI, sans PowerShell.
- Structure de sources extensible pour ajouter des marques (dongles 2,4 GHz).
- Fenêtre de réglages React : seuil d'alerte, notifications, fréquence de lecture, appareils masqués, lancement au démarrage.
- Notification Windows quand une batterie passe sous le seuil.
- Exemple `scan` pour diagnostiquer ce que Windows remonte.
- Mode démo (`npm run dev:demo`) : appareils factices qui varient toutes les 3 secondes, pour tester l'interface sans périphériques.

[Non publié]: https://github.com/FreeZe060/BatteryStack/commits/main
