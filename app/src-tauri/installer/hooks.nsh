; Hooks of the Windows installer (Tauri NSIS, `bundle.windows.nsis.installerHooks`).
; They refuse systems older than Windows 10 x64, install the `formwork` CLI in the `bin`
; folder of the install folder and put that folder, alone, on the user PATH. The install
; folder, which holds the app's executable, stays off PATH: an app named Formwork.exe would
; shadow the CLI, since Windows names ignore case.

!include WinVer.nsh

; The CLI that scripts/package-windows.ps1 builds, in its own target folder: that script
; puts its path in the environment variable FORMWORK_CLI, which NSIS reads at compile time.
!define FORMWORK_USER_PATH_SCRIPT "${__FILEDIR__}\user-path.ps1"

; Shows a warning in the installer's language (English or French), unless silent.
!macro FORMWORK_WARN english french
  ${If} $LANGUAGE = 1036
    MessageBox MB_ICONEXCLAMATION|MB_OK "${french}" /SD IDOK
  ${Else}
    MessageBox MB_ICONEXCLAMATION|MB_OK "${english}" /SD IDOK
  ${EndIf}
!macroend

; Adds the CLI folder to the user PATH (`Add`) or removes it (`Remove`), then tells
; running programs, so that new terminals see the change without logging out.
!macro FORMWORK_USER_PATH action
  InitPluginsDir
  File "/oname=$PLUGINSDIR\user-path.ps1" "${FORMWORK_USER_PATH_SCRIPT}"
  nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\user-path.ps1" -Action ${action} -Folder "$INSTDIR\bin"'
  Pop $0
  ${If} $0 != 0
    DetailPrint "user PATH ${action} failed: $0"
    !insertmacro FORMWORK_WARN \
      "Formwork could not update your PATH. Add or remove $INSTDIR\bin by hand." \
      "Formwork n'a pas pu modifier votre PATH. Modifiez-le pour y ajouter ou en retirer $INSTDIR\bin."
    ; A silent install skips the message: its exit code tells the caller. Not on Remove,
    ; since an upgrade runs the old uninstaller and stops when it exits with an error.
    !if "${action}" == "Add"
      SetErrorLevel 3
    !endif
  ${EndIf}
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_PREINSTALL
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    !insertmacro FORMWORK_WARN \
      "Formwork needs Windows 10 or later, 64-bit." \
      "Formwork a besoin de Windows 10 ou plus, en 64 bits."
    Abort
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  SetOutPath "$INSTDIR\bin"
  File "$%FORMWORK_CLI%"
  SetOutPath "$INSTDIR"
  !insertmacro FORMWORK_USER_PATH Add
!macroend

; After Tauri's own steps, so that a cancelled uninstall (app still running) changes nothing.
!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro FORMWORK_USER_PATH Remove
  Delete "$INSTDIR\bin\formwork.exe"
  RMDir "$INSTDIR\bin"
  RMDir "$INSTDIR"
!macroend
