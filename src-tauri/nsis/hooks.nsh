; Crochets de l'installateur NSIS de BatteryStack (bundle > windows > nsis >
; installerHooks dans tauri.conf.json).
;
; Avant de copier ou de supprimer les fichiers, il faut fermer BatteryStack s'il
; tourne. Tauri le fait avec le Gestionnaire de redémarrage de Windows, qui
; répond parfois « autorisations insuffisantes » même quand l'appli tourne sous
; le même compte : l'installation échouait alors sans les droits d'admin.
; On la ferme donc nous-mêmes avant, ce qui ne demande aucun droit particulier
; puisque l'installateur et l'appli tournent sous le même utilisateur.

; Ferme BatteryStack proprement, puis de force s'il tourne encore.
; `askQuit` : 1 quand l'exe installé comprend `--quit` (versions après 0.2.0).
!macro BATTERYSTACK_CLOSE_APP askQuit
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

!macro NSIS_HOOK_PREINSTALL
  ; L'exe installé ne comprend `--quit` qu'après la 0.2.0
  StrCpy $1 0
  ReadRegStr $2 SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${If} $2 != ""
    nsis_tauri_utils::SemverCompare $2 "0.2.0"
    Pop $3
    ${IfThen} $3 = 1 ${|} StrCpy $1 1 ${|}
  ${EndIf}
  !insertmacro BATTERYSTACK_CLOSE_APP $1
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Le désinstalleur est celui de la version installée : elle comprend `--quit`
  !insertmacro BATTERYSTACK_CLOSE_APP 1
!macroend
