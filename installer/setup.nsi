Unicode True
!include "WinVer.nsh"
!include "x64.nsh"
!include "nsDialogs.nsh"
Name "Make Audio Shine"
Icon "..\assets\make-audio-shine.ico"
UninstallIcon "..\assets\make-audio-shine.ico"
!ifdef NATIVE_PAYLOAD
OutFile "..\dist\native-setup-payload.exe"
!else
OutFile "..\dist\MakeAudioShine-setup-x64.exe"
!endif
InstallDir "$LOCALAPPDATA\Programs\LetMemeShine"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Page directory
Page instfiles
Var DeleteData
Var DeleteChoice
Var UninstallFailed
Var RemoveCable
Var CableChoice
!define VB_CABLE_SETUP "$PROGRAMFILES64\VB\CABLE\VBCABLE_Setup_x64.exe"

UninstPage custom un.DataPage un.SaveDataChoice
UninstPage instfiles
UninstPage custom un.FinishPage

Function .onInit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Make Audio Shine requires Windows 10 or later (64-bit)." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Application"
  ClearErrors
  SetOutPath "$INSTDIR"
  File "..\target\release\make-audio-shine.exe"
  File "..\README.md"
  File "..\LICENSE"
  File "..\THIRD-PARTY-NOTICES.md"
  File "..\DEPENDENCY-LICENSES.txt"
  File /oname=Encode-Sans-OFL.txt "..\assets\fonts\OFL.txt"
  File /oname=Lucide-LICENSE.txt "..\assets\lucide\LICENSE"
  CreateDirectory "$INSTDIR\Collections"
  CreateDirectory "$SMPROGRAMS\Make Audio Shine"
  CreateShortcut "$SMPROGRAMS\Make Audio Shine\Make Audio Shine.lnk" "$INSTDIR\make-audio-shine.exe"
  CreateShortcut "$DESKTOP\Make Audio Shine.lnk" "$INSTDIR\make-audio-shine.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "DisplayName" "Make Audio Shine"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "DisplayVersion" "0.5.5"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine" "NoRepair" 1
  IfErrors 0 +3
    SetErrorLevel 1
    Quit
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

Function un.DataPage
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 14u "Uninstall Make Audio Shine"
  Pop $0
  ${NSD_CreateLabel} 0 20u 100% 26u "Close Make Audio Shine before continuing. Choose what to do with the data in the installation folder."
  Pop $0
  ${NSD_CreateRadioButton} 0 50u 100% 16u "Keep my Collections and settings (recommended)"
  Pop $1
  ${NSD_CreateRadioButton} 0 72u 100% 16u "Delete my Collections and settings from this folder"
  Pop $DeleteChoice
  ${NSD_Check} $1
  ${NSD_CreateLabel} 0 94u 100% 20u "Libraries stored outside the installation folder are kept."
  Pop $0
  StrCpy $CableChoice ""
  ${If} ${FileExists} "${VB_CABLE_SETUP}"
    ${NSD_CreateCheckbox} 0 116u 100% 15u "Also uninstall VB-Cable"
    Pop $CableChoice
    ${NSD_CreateLabel} 10u 133u 98% 20u "Other apps may use it. VB-Audio Setup asks for administrator approval."
    Pop $0
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Uninstall"
  nsDialogs::Show
FunctionEnd

Function un.SaveDataChoice
  ${NSD_GetState} $DeleteChoice $DeleteData
  StrCpy $RemoveCable ${BST_UNCHECKED}
  ${If} $CableChoice != ""
    ${NSD_GetState} $CableChoice $RemoveCable
  ${EndIf}
  ${If} $DeleteData == ${BST_CHECKED}
    MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "Permanently delete the Collections and settings in this installation folder?" IDYES confirmed
    Abort
  ${EndIf}
  confirmed:
FunctionEnd

Function un.RemoveVbCable
  ClearErrors
  ExecShellWait "runas" "${VB_CABLE_SETUP}"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONINFORMATION "VB-Cable setup was canceled or could not open. You can uninstall VB-Cable separately in Windows Settings." /SD IDOK
  ${EndIf}
FunctionEnd

Function un.OpenFolder
  Pop $0
  IfFileExists "$INSTDIR\*.*" open
  MessageBox MB_OK|MB_ICONSTOP "Windows cannot access this folder because it no longer exists:$\r$\n$INSTDIR"
  Return
  open:
  ExecShell "open" "$INSTDIR"
FunctionEnd

Function un.OpenGitHub
  Pop $0
  ExecShell "open" "https://github.com/JstEverydayGuy/MakeAudioShine/issues"
FunctionEnd

Function un.FinishPage
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${If} $UninstallFailed == 1
    ${NSD_CreateLabel} 0 0 100% 34u "Some files could not be removed. Close Make Audio Shine and retry from Windows Settings."
    Pop $0
  ${Else}
    ${NSD_CreateLabel} 0 0 100% 35u "Hey! Thank you for trying my program. I hope you had a smooth experience with it! ^^"
    Pop $0
  ${EndIf}
  ${NSD_CreateButton} 0 40u 110u 18u "Open install folder"
  Pop $0
  ${NSD_OnClick} $0 un.OpenFolder
  ${NSD_CreateLabel} 0 73u 100% 30u "No pressure, but you can leave a comment on GitHub. I'd appreciate your thoughts on Make Audio Shine!"
  Pop $0
  ${NSD_CreateButton} 0 107u 110u 18u "Leave feedback on GitHub"
  Pop $0
  ${NSD_OnClick} $0 un.OpenGitHub
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Finish"
  nsDialogs::Show
FunctionEnd

Section "Uninstall"
  ; Detect a locked application before removing any user data.
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\make-audio-shine.exe", i 0x40000000, i 7, p 0, i 3, i 0x80, p 0) p .r0'
  ${If} $0 == -1
    IfFileExists "$INSTDIR\make-audio-shine.exe" failed
  ${Else}
    System::Call 'kernel32::CloseHandle(p r0)'
  ${EndIf}
  ${If} $DeleteData == ${BST_CHECKED}
    ClearErrors
    ExecWait '"$INSTDIR\make-audio-shine.exe" --remove-installed-data' $0
    IfErrors failed
    StrCmp $0 0 +2
    Goto failed
  ${EndIf}
  SetOutPath "$TEMP"
  ClearErrors
  Delete "$INSTDIR\make-audio-shine.exe"
  IfErrors failed
  Delete "$SMPROGRAMS\Make Audio Shine\Make Audio Shine.lnk"
  Delete "$DESKTOP\Make Audio Shine.lnk"
  RMDir "$SMPROGRAMS\Make Audio Shine"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\DEPENDENCY-LICENSES.txt"
  Delete "$INSTDIR\Encode-Sans-OFL.txt"
  Delete "$INSTDIR\Lucide-LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LetMemeShine"
  RMDir "$INSTDIR"
  ${If} $RemoveCable == ${BST_CHECKED}
    Call un.RemoveVbCable
  ${EndIf}
  Goto done
  failed:
    StrCpy $UninstallFailed 1
    SetErrorLevel 1
  done:
SectionEnd
