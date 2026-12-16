Unicode true
RequestExecutionLevel user

!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.4.0"
!endif
!ifndef SOURCE_EXE
  !define SOURCE_EXE "target\release\DayLedge.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "target\DayLedge_${VERSION}_x64-setup.exe"
!endif
!ifndef ICON_FILE
  !define ICON_FILE "..\icons\icon.ico"
!endif

Name "DayLedge"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\DayLedge"
InstallDirRegKey HKCU "Software\DayLedge" "InstallDir"
BrandingText "DayLedge ${VERSION}"
Icon "${ICON_FILE}"
UninstallIcon "${ICON_FILE}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "DayLedge"
VIAddVersionKey /LANG=1033 "FileDescription" "DayLedge installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "GPL-3.0-only"
ShowInstDetails show
ShowUninstDetails show

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\DayLedge.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Run DayLedge"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "DayLedge" SecMain
  SectionIn RO
  nsExec::ExecToLog 'taskkill /IM DayLedge.exe /F'
  Pop $0
  SetOutPath "$INSTDIR"
  File "${SOURCE_EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\DayLedge.lnk" "$INSTDIR\DayLedge.exe"
  WriteRegStr HKCU "Software\DayLedge" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "DisplayName" "DayLedge"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "Publisher" "DayLedge"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "DisplayIcon" "$INSTDIR\DayLedge.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge" "NoRepair" 1
SectionEnd

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /IM DayLedge.exe /F'
  Pop $0
  Delete "$SMPROGRAMS\DayLedge.lnk"
  Delete "$INSTDIR\DayLedge.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DayLedge"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "DayLedge"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DayLedge"
  DeleteRegKey HKCU "Software\DayLedge"
SectionEnd
