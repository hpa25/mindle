; Mindle 1.3.0 per-user installer
; Compile from the project root with:
;   makensis installer\Mindle.nsi

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 64
Name "Mindle"
OutFile "..\release\Mindle-Setup-1.3.0.exe"
InstallDir "$LOCALAPPDATA\Programs\Mindle"
InstallDirRegKey HKCU "Software\Mindle" "InstallDir"
Icon "..\assets\mindle.ico"
UninstallIcon "..\assets\mindle.ico"
BrandingText "Mindle"

VIProductVersion "1.3.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "Mindle"
VIAddVersionKey /LANG=1033 "CompanyName" "Mindle"
VIAddVersionKey /LANG=1033 "FileDescription" "Mindle Setup"
VIAddVersionKey /LANG=1033 "FileVersion" "1.3.0"
VIAddVersionKey /LANG=1033 "ProductVersion" "1.3.0"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright (c) 2026 Mindle"
VIAddVersionKey /LANG=1033 "Comments" "Per-user installer. Boards stay in the user's AppData folder."

!include "MUI2.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\mindle.ico"
!define MUI_UNICON "..\assets\mindle.ico"
!define MUI_WELCOMEPAGE_TITLE "Install Mindle"
!define MUI_WELCOMEPAGE_TEXT "A calm, native to-do mindmap, idea board and notes app for Windows.$\r$\n$\r$\nMindle installs for your Windows account and does not need administrator rights. Tasks, ideas, notes, and local version history stay in your own AppData folder."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Mindle.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Mindle"
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\README.md"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Open the Mindle README"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function .onInit
  FindWindow $0 "Window Class" "Mindle"
  StrCmp $0 0 continue
  MessageBox MB_OK|MB_ICONEXCLAMATION "Mindle is running. Close it, then run Setup again."
  Abort
continue:
FunctionEnd

Section "Mindle" SecMain
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /oname=Mindle.exe "..\target\release\mindle.exe"
  File /oname=mindle-mcp.exe "..\target\release\mindle-mcp.exe"
  File "..\assets\mindle.ico"
  File "..\README.md"
  File "..\CHANGELOG.md"
  File "..\docs\MCP.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Mindle"
  CreateShortcut "$SMPROGRAMS\Mindle\Mindle.lnk" "$INSTDIR\Mindle.exe" "" "$INSTDIR\Mindle.exe" 0
  CreateShortcut "$SMPROGRAMS\Mindle\Uninstall Mindle.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Mindle.lnk" "$INSTDIR\Mindle.exe" "" "$INSTDIR\Mindle.exe" 0

  WriteRegStr HKCU "Software\Mindle" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "DisplayName" "Mindle"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "DisplayVersion" "1.3.0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "Publisher" "Mindle"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "DisplayIcon" "$INSTDIR\Mindle.exe,0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "NoRepair" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle" "EstimatedSize" 6400
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$DESKTOP\Mindle.lnk"
  Delete "$SMPROGRAMS\Mindle\Mindle.lnk"
  Delete "$SMPROGRAMS\Mindle\Uninstall Mindle.lnk"
  RMDir "$SMPROGRAMS\Mindle"

  Delete "$INSTDIR\Mindle.exe"
  Delete "$INSTDIR\mindle-mcp.exe"
  Delete "$INSTDIR\Mindle.ico"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\MCP.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mindle"
  DeleteRegKey HKCU "Software\Mindle"
  ; Deliberately leave %APPDATA%\Mindle (the user's boards) intact.
SectionEnd
