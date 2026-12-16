Unicode true
!include "MUI2.nsh"

!define APP_NAME "Youtube Music"
!define LEGACY_APP_NAME "YouTube Music Discord RPC"
!define APP_VERSION "1.0.11"
!define APP_PUBLISHER "cihatksm"
!define APP_URL "https://cihatksm.com"
!define APP_EXE "ytmusic-discord-rpc.exe"
!define APP_ROOT "${__FILEDIR__}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\YouTubeMusicDiscordRPC"
!define APP_KEY "Software\Youtube Music"
!define LEGACY_APP_KEY "Software\YouTube Music Discord RPC"

Name "${APP_NAME}"
Caption "${APP_NAME} Setup"
BrandingText "${APP_PUBLISHER} - ${APP_URL}"
OutFile "${APP_ROOT}\out\Youtube Music-v${APP_VERSION}-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
RequestExecutionLevel user
Icon "${APP_ROOT}\assets\icon-256.ico"
UninstallIcon "${APP_ROOT}\assets\icon-256.ico"
SetCompressor /SOLID lzma
ManifestDPIAware true
ManifestSupportedOS all

VIProductVersion "1.0.11.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright (c) ${APP_PUBLISHER}"

!define MUI_ICON "${APP_ROOT}\assets\icon-256.ico"
!define MUI_UNICON "${APP_ROOT}\assets\icon-256.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Application Files" SEC_MAIN
  SetShellVarContext current
  nsExec::ExecToLog 'taskkill /IM "${APP_EXE}" /F'
  Sleep 700
  Delete "$DESKTOP\${LEGACY_APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${LEGACY_APP_NAME}\${LEGACY_APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${LEGACY_APP_NAME}\Uninstall ${LEGACY_APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${LEGACY_APP_NAME}"
  DeleteRegKey HKCU "${LEGACY_APP_KEY}"
  RMDir /r "$LOCALAPPDATA\Programs\${LEGACY_APP_NAME}"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${APP_ROOT}\out\${APP_EXE}"
  File "${APP_ROOT}\LICENSE"
  File "${APP_ROOT}\README.md"

  SetOutPath "$INSTDIR\assets"
  File "${APP_ROOT}\assets\icon.ico"
  File "${APP_ROOT}\assets\icon-256.ico"
  File "${APP_ROOT}\assets\icon.png"

  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  WriteRegStr HKCU "Software\Classes\AppUserModelId\com.cihatksm.youtube-music-discord-rpc" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\AppUserModelId\com.cihatksm.youtube-music-discord-rpc" "IconUri" "$INSTDIR\assets\icon.png"
  WriteRegDWORD HKCU "Software\Classes\AppUserModelId\com.cihatksm.youtube-music-discord-rpc" "ShowInSettings" 0

  IfSilent 0 update_done
  Exec '"$INSTDIR\${APP_EXE}"'
  update_done:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  nsExec::ExecToLog 'taskkill /IM "${APP_EXE}" /F'
  Sleep 1200

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\assets\icon.ico"
  Delete "$INSTDIR\assets\icon-256.ico"
  Delete "$INSTDIR\assets\icon.png"
  RMDir "$INSTDIR\assets"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir /r "$INSTDIR"

  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  Delete "$DESKTOP\${LEGACY_APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${LEGACY_APP_NAME}\${LEGACY_APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${LEGACY_APP_NAME}\Uninstall ${LEGACY_APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${LEGACY_APP_NAME}"
  DeleteRegKey HKCU "${LEGACY_APP_KEY}"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${APP_KEY}"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\com.cihatksm.youtube-music-discord-rpc"
  RMDir /r "$APPDATA\com.cihatksm.youtube-music-discord-rpc"
SectionEnd
