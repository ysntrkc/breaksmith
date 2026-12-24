!addplugindir "${TAURIDIR}\nsis\plugins"

; The version made with Electron: its own key in the registry, and the folder it was installed to.
!define ELECTRON_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\b4f21410-0aba-5afa-b6da-7b02fb75eb01"
!define ELECTRON_FOLDER_KEY "Software\b4f21410-0aba-5afa-b6da-7b02fb75eb01"

!macro REMOVE_ELECTRON_VERSION ROOT MODE
  ReadRegStr $R0 ${ROOT} "${ELECTRON_KEY}" "UninstallString"
  ReadRegStr $R1 ${ROOT} "${ELECTRON_FOLDER_KEY}" "InstallLocation"
  ${If} $R0 != ""
  ${AndIf} $R1 != ""
    DetailPrint "Removing the previous version"
    ; It keeps the settings. With _? it runs in place, so that this waits for it.
    ExecWait '"$R1\Uninstall Breaksmith.exe" /S /${MODE} _?=$R1' $R2
    DetailPrint "The previous version is removed ($R2)"
    Delete "$R1\Uninstall Breaksmith.exe"
    RMDir "$R1"
  ${EndIf}
!macroend

!macro TELL_ABOUT_PATH
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_PREINSTALL
  SetRegView 64
  !insertmacro REMOVE_ELECTRON_VERSION HKCU currentuser
  !insertmacro REMOVE_ELECTRON_VERSION HKLM allusers
  SetOutPath $INSTDIR
!macroend

; The breaksmith command
!macro NSIS_HOOK_POSTINSTALL
  CreateDirectory "$INSTDIR\bin"
  FileOpen $R0 "$INSTDIR\bin\breaksmith.cmd" w
  FileWrite $R0 '@echo off$\r$\n"%~dp0..\${MAINBINARYNAME}.exe" %*$\r$\n'
  FileClose $R0
  EnVar::SetHKCU
  EnVar::AddValue "Path" "$INSTDIR\bin"
  Pop $R0
  !insertmacro TELL_ABOUT_PATH
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\bin\breaksmith.cmd"
  RMDir "$INSTDIR\bin"
  ${If} $UpdateMode <> 1
    EnVar::SetHKCU
    EnVar::DeleteValue "Path" "$INSTDIR\bin"
    Pop $R0
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${BUNDLEID}"
    !insertmacro TELL_ABOUT_PATH
  ${EndIf}
!macroend
