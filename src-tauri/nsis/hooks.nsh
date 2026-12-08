; Crochets de l'installateur NSIS de Voltine (bundle > windows > nsis >
; installerHooks dans tauri.conf.json).
;
; Avant de copier ou de supprimer les fichiers, il faut fermer Voltine s'il
; tourne. Tauri le fait avec le Gestionnaire de redémarrage de Windows, qui
; répond parfois « autorisations insuffisantes » même quand l'appli tourne sous
; le même compte : l'installation échouait alors sans les droits d'admin.
; On la ferme donc nous-mêmes avant, ce qui ne demande aucun droit particulier
; puisque l'installateur et l'appli tournent sous le même utilisateur.

; Ferme Voltine proprement, puis de force s'il tourne encore.
; `askQuit` : 1 quand l'exe installé comprend `--quit` (versions après 0.2.0).
!macro VOLTINE_CLOSE_APP askQuit
  ${If} ${askQuit} = 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ; Lancé une 2e fois avec `--quit`, l'exe transmet l'argument à l'instance
    ; déjà ouverte (plugin single-instance), qui se ferme en retirant
    ; proprement ses icônes de la zone de notification.
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
    Sleep 1000
  ${EndIf}
  ; Filet de sécurité (et cas des versions qui ne connaissent pas `--quit`).
  ; Code de retour ignoré : 128 veut juste dire que l'appli ne tournait pas.
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /T /IM "${MAINBINARYNAME}.exe"'
  Pop $0
  ${If} $0 = 0
    ; Laisse à Windows le temps de libérer l'exe avant de l'écraser
    Sleep 800
  ${EndIf}
!macroend

; Jusqu'à la 0.3.x, l'appli s'appelait BatteryStack : installée dans
; %LOCALAPPDATA%\BatteryStack (battery-stack.exe), avec sa propre entrée dans
; « Applications installées ». Voltine s'installe ailleurs, il faut donc
; retirer l'ancienne installation, sinon l'utilisateur garderait les deux.
; Le désinstalleur de l'ancienne version est lancé avec /UPDATE : il garde
; les réglages et l'historique (ils sont dans %APPDATA%\fr.freeze060.batterystack,
; partagé avec Voltine) et l'entrée de lancement au démarrage, que Voltine
; reprend à son premier lancement (autostart.rs).
!macro VOLTINE_REMOVE_BATTERYSTACK
  ReadRegStr $4 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BatteryStack" "InstallLocation"
  ${If} $4 != ""
    ; La valeur est écrite entre guillemets : on les retire.
    StrCpy $5 $4 1
    ${If} $5 == '"'
      StrCpy $4 $4 "" 1
      StrCpy $4 $4 -1
    ${EndIf}
    ${If} ${FileExists} "$4\uninstall.exe"
      ; Ferme l'ancienne appli (`--quit` existe depuis la 0.2.0), puis de force.
      ${If} ${FileExists} "$4\battery-stack.exe"
        ExecWait '"$4\battery-stack.exe" --quit'
        Sleep 1000
      ${EndIf}
      nsExec::Exec '"$SYSDIR\taskkill.exe" /F /T /IM "battery-stack.exe"'
      Pop $0
      ; `_?=` : le désinstalleur tourne sur place et ExecWait attend vraiment
      ; sa fin (sans lui, il se copie dans %TEMP% et rend la main aussitôt).
      ExecWait '"$4\uninstall.exe" /S /UPDATE _?=$4'
      Delete "$4\uninstall.exe"
      RMDir "$4"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; L'exe installé ne comprend `--quit` qu'après la 0.2.0
  StrCpy $1 0
  ReadRegStr $2 SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${If} $2 != ""
    nsis_tauri_utils::SemverCompare $2 "0.2.0"
    Pop $3
    ${IfThen} $3 = 1 ${|} StrCpy $1 1 ${|}
  ${EndIf}
  !insertmacro VOLTINE_CLOSE_APP $1
  !insertmacro VOLTINE_REMOVE_BATTERYSTACK
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Le désinstalleur est celui de la version installée : elle comprend `--quit`
  !insertmacro VOLTINE_CLOSE_APP 1
!macroend
