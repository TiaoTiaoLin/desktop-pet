; Extra uninstall steps for Mochi, run by Tauri's NSIS uninstaller.
; Nothing here runs when the uninstaller is only updating Mochi.

!macro NSIS_HOOK_PREUNINSTALL
  ; If the AI folders in app data are links (a developer setup pointing at a
  ; project's models), remove only the links before app data is deleted, so
  ; that deletion can never follow them. On real folders this does nothing:
  ; RMDir without /r won't remove a folder that has files in it.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RMDir "$APPDATA\${BUNDLEID}\models"
    RMDir "$APPDATA\${BUNDLEID}\llama"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; "Start with Windows", written by the autostart plugin under the product name.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"

    ; The installer's own record (install folder and language). Tauri keeps it
    ; unless app data is deleted; Mochi drops it on every real uninstall.
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
  ${EndIf}
!macroend
