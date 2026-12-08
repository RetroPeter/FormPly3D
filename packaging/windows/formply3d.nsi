; FormPly3D – Windows-Installer (NSIS, Unicode)
; Installiert für alle Benutzer nach C:\Programme\FormPly3D (Administratorrechte nötig).
; Frühere Installationen pro Benutzer (AppData bzw. Einträge von 1.0.0) werden dabei entfernt.
; Startmenü-Eintrag, optional Desktop-Verknüpfung, Dateizuordnung für .formply,
; Eintrag unter "Apps & Features" zum Deinstallieren.
; Bauen: scripts/build-windows.sh (setzt VERSION und DIST).

Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"

!ifndef VERSION
  !define VERSION "1.0.6"
!endif
!ifndef DIST
  !define DIST "..\..\dist\windows"
!endif

!define APP      "FormPly3D"
; earlier name and place (per user, in AppData): cleared away on install
!define OLD      "FormPly 3D"
!define EXE      "FormPly3D.exe"
!define REGKEY   "Software\Microsoft\Windows\CurrentVersion\Uninstall\FormPly3D"
!define PROGID   "FormPly3D.Design"

Name "${APP}"
OutFile "${DIST}\FormPly3D-Setup-${VERSION}.exe"
InstallDir "$PROGRAMFILES64\${APP}"
InstallDirRegKey HKLM "Software\${APP}" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "© 2026 Peter Schäfer (Peter Klecks), GNU AGPL v3 oder später"

!define MUI_ICON "..\..\branding\logo\formply3d.ico"
!define MUI_UNICON "..\..\branding\logo\formply3d.ico"
!define MUI_ABORTWARNING
; started through Explorer, so it runs as the user and not with the installer's admin rights
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION RunAsUser
!define MUI_FINISHPAGE_RUN_TEXT "${APP} jetzt starten"

Function RunAsUser
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\${EXE}"'
FunctionEnd

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "German"

Function .onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

; Up to 1.0.0 the uninstall entry, the file association and the shortcuts were per user, and
; before that the whole program lived in AppData: remove all that, so only the installation
; for all users is left.
Function RemoveUserEntries
  DeleteRegKey HKCU "${REGKEY}"
  DeleteRegKey HKCU "Software\${APP}"
  ReadRegStr $0 HKCU "Software\Classes\.formply" ""
  StrCmp $0 "${PROGID}" 0 +2
    DeleteRegKey HKCU "Software\Classes\.formply"
  DeleteRegKey HKCU "Software\Classes\${PROGID}"
  SetShellVarContext current
  ; the earlier per-user installation in AppData under the old name (uninstaller and entry too)
  Delete "$LOCALAPPDATA\Programs\${OLD}\${EXE}"
  Delete "$LOCALAPPDATA\Programs\${OLD}\Uninstall.exe"
  Delete "$LOCALAPPDATA\Programs\${OLD}\*.txt"
  Delete "$LOCALAPPDATA\Programs\${OLD}\*.md"
  RMDir "$LOCALAPPDATA\Programs\${OLD}"
  DeleteRegKey HKCU "Software\${OLD}"
  Delete "$SMPROGRAMS\${OLD}\${OLD}.lnk"
  Delete "$SMPROGRAMS\${OLD}\${OLD} deinstallieren.lnk"
  RMDir "$SMPROGRAMS\${OLD}"
  Delete "$DESKTOP\${OLD}.lnk"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\${APP} deinstallieren.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  SetShellVarContext all
FunctionEnd

Section "${APP} (erforderlich)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  ; files of earlier versions that are no longer shipped
  Delete "$INSTDIR\*.txt"
  Delete "$INSTDIR\*.md"
  File "${DIST}\${EXE}"
  File "/oname=LICENSE.txt" "..\..\LICENSE"
  File "/oname=NOTICE.md" "..\..\NOTICE.md"
  File "/oname=THIRD_PARTY_LICENSES.md" "..\..\THIRD_PARTY_LICENSES.md"

  Call RemoveUserEntries
  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\${EXE}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP} deinstallieren.lnk" "$INSTDIR\Uninstall.exe"

  ; .formply öffnet FormPly3D (für alle Benutzer)
  WriteRegStr HKLM "Software\Classes\.formply" "" "${PROGID}"
  WriteRegStr HKLM "Software\Classes\${PROGID}" "" "FormPly3D Design"
  WriteRegStr HKLM "Software\Classes\${PROGID}\DefaultIcon" "" "$INSTDIR\${EXE},0"
  WriteRegStr HKLM "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ; Apps & Features
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "Software\${APP}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${REGKEY}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${REGKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${REGKEY}" "Publisher" "Peter Schäfer (Peter Klecks)"
  WriteRegStr HKLM "${REGKEY}" "DisplayIcon" "$INSTDIR\${EXE},0"
  WriteRegStr HKLM "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "${REGKEY}" "URLInfoAbout" "https://www.FormPly3D.de"
  WriteRegDWORD HKLM "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKLM "${REGKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKLM "${REGKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Verknüpfung auf dem Desktop" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}"
SectionEnd

LangString DESC_Main ${LANG_GERMAN} "Das Programm, Startmenü-Eintrag und Dateizuordnung für .formply-Designs."
LangString DESC_Desktop ${LANG_GERMAN} "Eine Verknüpfung auf dem Desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} $(DESC_Main)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} $(DESC_Desktop)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\*.txt"
  Delete "$INSTDIR\*.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\${APP} deinstallieren.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  ; nur die eigene Zuordnung entfernen; Designs und Einstellungen des Benutzers bleiben
  ReadRegStr $0 HKLM "Software\Classes\.formply" ""
  StrCmp $0 "${PROGID}" 0 +2
    DeleteRegKey HKLM "Software\Classes\.formply"
  DeleteRegKey HKLM "Software\Classes\${PROGID}"
  DeleteRegKey HKLM "${REGKEY}"
  DeleteRegKey HKLM "Software\${APP}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
