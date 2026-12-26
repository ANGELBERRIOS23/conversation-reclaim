Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!define APP "Conversation Reclaim Rust"
!define REMOVE_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\ConversationReclaimRust"
Name "${APP}"
OutFile "${OUT}\Conversation-Reclaim-Rust-Windows-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Conversation Reclaim Rust"
!define MUI_ICON "..\..\src-tauri\icons\icon.ico"
!define MUI_UNICON "${MUI_ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\reclaim.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Esta aplicación requiere Windows de 64 bits."
    Abort
  ${EndIf}
FunctionEnd

Section "Conversation Reclaim"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "/oname=reclaim.exe" "${OUT}\reclaim.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\reclaim.exe"
  WriteRegStr HKCU "${REMOVE_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${REMOVE_KEY}" "DisplayIcon" "$INSTDIR\reclaim.exe"
  WriteRegStr HKCU "${REMOVE_KEY}" "DisplayVersion" "3.11.0-native.2"
  WriteRegStr HKCU "${REMOVE_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${REMOVE_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegDWORD HKCU "${REMOVE_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REMOVE_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$INSTDIR\reclaim.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${REMOVE_KEY}"
SectionEnd
