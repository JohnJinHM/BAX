; Uninstall only owns this installation's watcher. Portable copies share the value.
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

Function BAX_RestoreWatcher
  !insertmacro BAX_ReadWatcher
  ${If} $R1 == $R2
    Exec '$R0'
    Return
  ${EndIf}

  ; Registration::command writes '"watcher" "data dir"'. Keep the data argument
  ; verbatim, including its Windows escaping for paths ending in a backslash.
  ${StrLoc} $R2 $R0 '" "' '>'
  ${If} $R2 == ""
    Return
  ${EndIf}
  IntOp $R3 $R2 - 1
  StrCpy $R3 $R0 $R3 1
  ${GetFileName} "$R3" $R4
  ${If} $R4 != "bax-game-watch.exe"
    Return
  ${EndIf}
  ${GetParent} "$R3" $R3
  ${GetFileName} "$R3" $R4
  ${If} $R4 != "debug"
  ${OrIf} ${FileExists} "$R3\bax.portable"
  ${OrIf} ${FileExists} "$R3\data\bax.db"
    Return
  ${EndIf}
  IntOp $R2 $R2 + 2
  StrCpy $R2 $R0 "" $R2
  StrCpy $R1 "$R1$R2"
  StrLen $R2 $R1
  ${If} $R2 < 260
    ClearErrors
    WriteRegStr HKCU "${BAX_RUN_KEY}" "BAX.GameWatch" "$R1"
    ${IfNot} ${Errors}
      Exec '$R1'
      ${If} ${Errors}
        WriteRegStr HKCU "${BAX_RUN_KEY}" "BAX.GameWatch" "$R0"
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  ; Let the old shell finish flushing its database and window state before replacing files.
  ClearErrors
  ${GetOptions} $CMDLINE "/BAXWAITPID=" $R0
  ${IfNot} ${Errors}
    System::Call 'kernel32::OpenProcess(i 0x00100000, i 0, i R0) p.R1'
    ${If} $R1 != 0
      System::Call 'kernel32::WaitForSingleObject(p R1, i 30000) i.R0'
      System::Call 'kernel32::CloseHandle(p R1)'
      ${If} $R0 != 0
        Abort
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ClearErrors
  !insertmacro BAX_StopWatcher
!macroend
!macro NSIS_HOOK_POSTINSTALL
  Call BAX_RestoreWatcher
  ; This current-user installer inherits BAX_DATA_DIR. Relaunch in the same environment.
  ClearErrors
  ${GetOptions} $CMDLINE "/BAXRELAUNCH" $R0
  ${IfNot} ${Errors}
  ${AndIf} $UpdateMode = 1
    ReadEnvStr $R1 "BAX_UPDATE_RELAUNCH_FLAGS"
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe" $R1'
  ${EndIf}
  ClearErrors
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
