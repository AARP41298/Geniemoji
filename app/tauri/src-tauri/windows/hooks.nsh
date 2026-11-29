; Installer hooks (bundle.windows.nsis.installerHooks in tauri.conf.json)
;
; Tauri's own running-app check asks the Windows Restart Manager for every
; program that has crabemoji.exe open, and aborts when one of them cannot be
; closed. Right after Crabemoji closes, scanners open the file for a while:
; McAfee ("McAfee Framework Host") and Windows' own compatibility scanner
; (InventorySvc, which Restart Manager treats as a critical process). The user
; then got "Insufficient permissions to close Crabemoji" or, as administrator,
; "Failed to kill Crabemoji", although Crabemoji itself had closed.
;
; These hooks run before that check. They ask the user (English or Spanish,
; from the Windows display language), close every crabemoji.exe of the current
; user, then rename crabemoji.exe to crabemoji.exe.old. Scanners keep reading
; the renamed file, nothing is left at the path Tauri checks, and the install
; writes a fresh crabemoji.exe (or the uninstall removes the folder). If the
; rename is refused, they fall back to waiting for the scanners to finish.
;
; Upgrades run the *installed* version's uninstaller, so the uninstall hook
; only helps when upgrading from a version that already ships this file.

!define CRABEMOJI_RENAME_TRIES 10        ; x 500 ms
!define CRABEMOJI_RELEASE_WAIT_TRIES 30  ; x 500 ms
Var CrabemojiRmSession

!macro CRABEMOJI_CLOSE_RUNNING_APP
  !define CrabCloseID ${__LINE__}
  StrCpy $R6 1 ; 1 = Crabemoji is closed, so moving or waiting for the file makes sense
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $R0
  ${If} $R0 = 0
    ; Primary language 0x0A = Spanish, any region
    System::Call 'kernel32::GetUserDefaultUILanguage() i .R1'
    IntOp $R1 $R1 & 0x3FF
    ${If} $R1 = 0x0A
      StrCpy $R2 "${PRODUCTNAME} está abierto.$\nPulsa Aceptar para cerrarlo y continuar."
      StrCpy $R3 "No se pudo cerrar ${PRODUCTNAME}. Ciérralo desde el icono de la bandeja e inténtalo de nuevo."
    ${Else}
      StrCpy $R2 "${PRODUCTNAME} is running.$\nClick OK to close it and continue."
      StrCpy $R3 "Could not close ${PRODUCTNAME}. Quit it from its tray icon and try again."
    ${EndIf}

    ; Silent and passive runs close it without asking, like Tauri's own check
    IfSilent crabemoji_close_${CrabCloseID} 0
    ${If} $PassiveMode <> 1
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "$R2" IDOK crabemoji_close_${CrabCloseID}
      Abort
    ${EndIf}
    crabemoji_close_${CrabCloseID}:
    nsis_tauri_utils::KillProcessCurrentUser "${MAINBINARYNAME}.exe"
    Pop $R0
    Sleep 500
    ${If} $R0 <> 0
      StrCpy $R6 0
      ; Leave it to Tauri's check, which reports the failure; say why first
      IfSilent +2 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "$R3"
    ${EndIf}
  ${EndIf}

  ; Move crabemoji.exe out of the way of scanners that still have it open
  ${If} $R6 = 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $R4 0
    crabemoji_rename_${CrabCloseID}:
      Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
      ClearErrors
      Rename "$INSTDIR\${MAINBINARYNAME}.exe" "$INSTDIR\${MAINBINARYNAME}.exe.old"
      ${If} ${Errors}
      ${AndIf} $R4 < ${CRABEMOJI_RENAME_TRIES}
        IntOp $R4 $R4 + 1
        Sleep 500
        Goto crabemoji_rename_${CrabCloseID}
      ${EndIf}
    ; Fine if a scanner still holds it: the post-install/uninstall hooks retry
    Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
  ${EndIf}

  ; Rename refused: wait while another program still has crabemoji.exe open
  ${If} $R6 = 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $R4 0
    crabemoji_wait_${CrabCloseID}:
      StrCpy $R5 0
      !insertmacro RestartManager_StartSession $CrabemojiRmSession
      ${If} $CrabemojiRmSession != ""
        ; RestartManager_RegisterFile writes its result to $0
        !insertmacro RestartManager_RegisterFile $CrabemojiRmSession "$INSTDIR\${MAINBINARYNAME}.exe"
        ${If} $0 = 0
          ; 234 (ERROR_MORE_DATA): some program has the file open
          System::Call 'RSTRTMGR::RmGetList(i $CrabemojiRmSession, *i .r1, *i 0, p 0, *i .r3) i .R5'
        ${EndIf}
        !insertmacro RestartManager_EndSession $CrabemojiRmSession
      ${EndIf}
      ${If} $R5 = 234
      ${AndIf} $R4 < ${CRABEMOJI_RELEASE_WAIT_TRIES}
        IntOp $R4 $R4 + 1
        Sleep 500
        Goto crabemoji_wait_${CrabCloseID}
      ${EndIf}
  ${EndIf}
  !undef CrabCloseID
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro CRABEMOJI_CLOSE_RUNNING_APP
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CRABEMOJI_CLOSE_RUNNING_APP
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Tauri removes the folder before this hook, which fails while the .old file is left
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
  RMDir "$INSTDIR"
!macroend
