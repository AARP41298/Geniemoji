; Installer hooks (bundle.windows.nsis.installerHooks in tauri.conf.json)
;
; Tauri's own running-app check uses the Windows Restart Manager. When that
; reports it may not close Crabemoji, the installer only says "Insufficient
; permissions to close Crabemoji" and aborts. These hooks run first: they ask
; the user (English or Spanish, from the Windows display language) and close
; every crabemoji.exe of the current user, so Tauri's check then finds nothing.
;
; Upgrades run the *installed* version's uninstaller, so the uninstall hook
; only helps when upgrading from a version that already ships this file.

!macro CRABEMOJI_CLOSE_RUNNING_APP
  !define CrabCloseID ${__LINE__}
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
      ; Leave it to Tauri's check, which reports the failure; say why first
      IfSilent +2 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "$R3"
    ${EndIf}
  ${EndIf}
  !undef CrabCloseID
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro CRABEMOJI_CLOSE_RUNNING_APP
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CRABEMOJI_CLOSE_RUNNING_APP
!macroend
