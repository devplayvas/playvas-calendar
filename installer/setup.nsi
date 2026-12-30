; Installs Playvas Calendar for the current user. Built by scripts/setup.sh:
; makensis -DVERSION=<x.y.z> -DEXE=<program> -DNOTICES=<file> -DOUT=<file> setup.nsi
Unicode true
SetCompressor /SOLID lzma
!include MUI2.nsh
!include LogicLib.nsh
!include WordFunc.nsh
!include x64.nsh
!include WinVer.nsh

!define NAME "Playvas Calendar"
!define FILE "PlayvasCalendar.exe"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PlayvasCalendar"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Playvas Calendar"
InstallDirRegKey HKCU "${ENTRY}" "InstallLocation"
BrandingText "${NAME} ${VERSION}"
ShowInstDetails nevershow
ShowUninstDetails nevershow

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1042 "ProductName" "${NAME}"
VIAddVersionKey /LANG=1042 "FileDescription" "${NAME} Setup"
VIAddVersionKey /LANG=1042 "CompanyName" "Playvas"
VIAddVersionKey /LANG=1042 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1042 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1042 "LegalCopyright" "Copyright (C) 2026 Playvas. GPL-3.0-or-later."

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${FILE}"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Korean"

; The calendar that runs stores what is being written and leaves. It may be a copy that was never installed.
!macro QUIT program
  ${Do}
    ExecWait '"${program}" --quit' $0
    ${If} $0 == 0
      ${Break}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} 종료 실패" /SD IDCANCEL IDRETRY +3
    SetErrorLevel 2
    Quit
  ${Loop}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "Windows 10 · 11 (64비트) 전용" /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  ; An older program could not read what a newer one has stored
  ReadRegStr $0 HKCU "${ENTRY}" "DisplayVersion"
  ${If} $0 != ""
    ${VersionCompare} "$0" "${VERSION}" $1
    ${If} $1 == 1
      MessageBox MB_OK|MB_ICONSTOP "새 버전($0) 설치됨" /SD IDOK
      SetErrorLevel 2
      Quit
    ${EndIf}
  ${EndIf}
FunctionEnd

Section
  InitPluginsDir
  File "/oname=$PLUGINSDIR\${FILE}" "${EXE}"
  !insertmacro QUIT "$PLUGINSDIR\${FILE}"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "/oname=${FILE}" "${EXE}"
  File "..\LICENSE"
  File "/oname=THIRD-PARTY-NOTICES.txt" "${NOTICES}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${FILE}"
  WriteRegStr HKCU "${ENTRY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ENTRY}" "Publisher" "Playvas"
  WriteRegStr HKCU "${ENTRY}" "URLInfoAbout" "https://devplayvas.github.io/#/playvas-calendar"
  WriteRegStr HKCU "${ENTRY}" "DisplayIcon" "$INSTDIR\${FILE}"
  WriteRegStr HKCU "${ENTRY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ENTRY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${ENTRY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${ENTRY}" "NoModify" 1
  WriteRegDWORD HKCU "${ENTRY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${ENTRY}" "EstimatedSize" $0
SectionEnd

; The entries of the user stay where they are.
Section "Uninstall"
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    !insertmacro QUIT "$INSTDIR\${FILE}"
  ${EndIf}
  ; Installed on another drive, a copy next to the entries is what starts with Windows
  StrCpy $1 "$INSTDIR\${FILE}"
  StrCpy $2 "$INSTDIR" 2
  StrCpy $3 "$LOCALAPPDATA" 2
  ${If} $2 != $3
    StrCpy $1 "$LOCALAPPDATA\Playvas\Calendar\${FILE}"
  ${EndIf}
  ReadRegStr $0 HKCU "${RUN}" "PlayvasCalendar"
  ${If} $0 == '"$1"'
    DeleteRegValue HKCU "${RUN}" "PlayvasCalendar"
    DeleteRegValue HKCU "${APPROVED}" "PlayvasCalendar"
    Delete "$1"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\Playvas.Calendar"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$INSTDIR\${FILE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${ENTRY}"
SectionEnd
