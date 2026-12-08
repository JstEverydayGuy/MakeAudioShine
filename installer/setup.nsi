Unicode True
!include "WinVer.nsh"
!include "x64.nsh"
Name "Make Audio Shine"
OutFile "..\dist\MakeAudioShine-setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\LetMemeShine"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Function .onInit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Make Audio Shine requires Windows 10 or later (64-bit)." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Application"
  SetOutPath "$INSTDIR"
  File "..\target\release\make-audio-shine.exe"
  File "..\README.md"
  File "..\LICENSE"
  File "..\THIRD-PARTY-NOTICES.md"
  File /oname=Encode-Sans-OFL.txt "..\assets\fonts\OFL.txt"
  File /oname=Lucide-LICENSE.txt "..\assets\lucide\LICENSE"
  CreateDirectory "$INSTDIR\Collections"
  CreateDirectory "$SMPROGRAMS\Make Audio Shine"
  CreateShortcut "$SMPROGRAMS\Make Audio Shine\Make Audio Shine.lnk" "$INSTDIR\make-audio-shine.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "DisplayName" "Make Audio Shine"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "DisplayVersion" "0.5.4"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "NoRepair" 1
SectionEnd

Section "-Voice chat setup"
  IfSilent done
  ClearErrors
  ExecWait '"$INSTDIR\make-audio-shine.exe" --check-vb-cable' $0
  IfErrors done
  StrCmp $0 0 done
  !ifdef VBCABLE_DIR
    MessageBox MB_YESNO|MB_ICONQUESTION "Voice chat needs the third-party VB-Cable driver from www.vb-cable.com. VB-Cable is donationware and contributions are welcome.$\r$\n$\r$\nOpen the included VB-Audio installer now? It requires administrator approval and a Windows restart." /SD IDNO IDNO done
    InitPluginsDir
    SetOutPath "$PLUGINSDIR\VB-Cable"
    File /r "${VBCABLE_DIR}\*.*"
    ClearErrors
    ExecShellWait "runas" "$PLUGINSDIR\VB-Cable\VBCABLE_Setup_x64.exe"
    IfErrors driver_not_started
    SetOutPath "$INSTDIR"
    MessageBox MB_OK "If VB-Audio completed installation, restart Windows. Then open Make Audio Shine and choose CABLE Output in your voice app." /SD IDOK
    Goto done
    driver_not_started:
    SetOutPath "$INSTDIR"
    MessageBox MB_OK "VB-Cable setup was canceled or could not start. You can try again from www.vb-cable.com." /SD IDOK
  !else
    MessageBox MB_YESNO|MB_ICONQUESTION "Voice chat needs VB-Cable, a third-party donationware driver by VB-Audio. Open the official download page?" /SD IDNO IDNO done
    ExecShell "open" "https://vb-audio.com/Cable/"
  !endif
  done:
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Make Audio Shine\Make Audio Shine.lnk"
  RMDir "$SMPROGRAMS\Make Audio Shine"
  Delete "$INSTDIR\make-audio-shine.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\Encode-Sans-OFL.txt"
  Delete "$INSTDIR\Lucide-LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine"
  RMDir "$INSTDIR"
  ; Deliberately leave Collections, settings.json and any user-created files intact.
SectionEnd
