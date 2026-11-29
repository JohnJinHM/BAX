; Only manage the watcher registered for this installation. Portable copies share the value.
!define BAX_RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!macro BAX_ReadWatcher
  ReadRegStr $R0 HKCU "${BAX_RUN_KEY}" "BAX.GameWatch"
  StrCpy $R1 '"$INSTDIR\bax-game-watch.exe" '
  StrLen $R2 $R1
  StrCpy $R2 $R0 $R2
!macroend

!macro BAX_StopWatcher
  !insertmacro BAX_ReadWatcher
  ${If} $R1 == $R2
    nsis_tauri_utils::KillProcessCurrentUser "bax-game-watch.exe"
    Pop $R0
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro BAX_StopWatcher
!macroend
!macro NSIS_HOOK_POSTINSTALL
  !insertmacro BAX_ReadWatcher
  ${If} $R1 == $R2
    Exec '$R0'
  ${EndIf}
!macroend
!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro BAX_StopWatcher
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro BAX_ReadWatcher
  ${If} $UpdateMode <> 1
  ${AndIf} $R1 == $R2
    DeleteRegValue HKCU "${BAX_RUN_KEY}" "BAX.GameWatch"
  ${EndIf}
!macroend
