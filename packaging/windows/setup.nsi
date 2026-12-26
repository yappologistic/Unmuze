; The setup for one user, without administrator rights.
;
; Folder, registry keys and shortcut names are those of the 0.5 setup, so this one replaces an
; older Unmuze instead of standing beside it. So are the switches, which the updater of 0.5 uses:
;   /P       only a progress bar, no questions
;   /R       with /P or /S: start Unmuze when done
;   /UPDATE  leave the shortcuts as they are
;   /S       no window at all
;
; Built by `cargo xtask package`, which defines VERSION, FILES, ICON and OUT.

Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
SetCompressor /SOLID lzma
; As much as there is to pack, in megabytes, so the end can repeat what was at the start.
SetCompressorDictSize 32
RequestExecutionLevel user

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include x64.nsh
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"

!define NAME "Unmuze"
!define ID "app.unmuze.local"
!define HOMEPAGE "https://github.com/yappologistic/Unmuze"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define FOLDER_KEY "Software\unmuze\${NAME}"

Name "${NAME}"
BrandingText "${NAME} ${VERSION}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\${NAME}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

Var Passive
Var Update

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION StartApp
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Create a desktop shortcut"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopShortcut
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; The taskbar puts a window and a pinned shortcut together when both carry the same id.
!macro SetAppId shortcut
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${shortcut}", ${STGM_READWRITE})'
      ${IUnknown::QueryInterface} $0 '("${IID_IPropertyStore}",.r2)'
      ${If} $2 P<> 0
        System::Call 'Oleaut32::SysAllocString(w "${ID}") i.r3'
        System::Call '*${SYSSTRUCT_PROPERTYKEY}(${PKEY_AppUserModel_ID})p.r4'
        System::Call '*${SYSSTRUCT_PROPVARIANT}(${VT_BSTR},,&i4 $3)p.r5'
        ${IPropertyStore::SetValue} $2 '($4,$5)'
        System::Call 'Oleaut32::SysFreeString($3)'
        System::Free $4
        System::Free $5
        ${IPropertyStore::Commit} $2 ""
        ${IUnknown::Release} $2 ""
        ${IPersistFile::Save} $1 '("${shortcut}",1)'
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

; Leaves the error flag set when a program that is there cannot be written to: it runs.
!macro TryOpen file
  ${If} ${FileExists} "${file}"
    FileOpen $R1 "${file}" a
    ; Asking for the flag clears it.
    ${If} ${Errors}
      SetErrors
    ${Else}
      FileClose $R1
    ${EndIf}
  ${EndIf}
!macroend

; A program that runs cannot be replaced. An app that updates itself is just closing, so it gets
; five seconds. After that this asks, or ends it when there is nobody to ask.
!macro WaitUntilClosed
  StrCpy $R0 0
  ${Do}
    ClearErrors
    !insertmacro TryOpen "$INSTDIR\unmuze.exe"
    !insertmacro TryOpen "$INSTDIR\unmuze-core.exe"
    ${IfNot} ${Errors}
      ${Break}
    ${EndIf}
    IntOp $R0 $R0 + 1
    ${If} $R0 > 40
      SetErrorLevel 2
      Abort "${NAME} is still running."
    ${ElseIf} $R0 > 20
      ${IfNot} ${Silent}
      ${AndIf} $Passive != 1
        ${If} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} is still running. Close it, then choose Retry." IDCANCEL`
          Abort "${NAME} is still running."
        ${EndIf}
        StrCpy $R0 20
      ${Else}
        nsExec::Exec 'taskkill /F /IM unmuze.exe /IM unmuze-core.exe'
        Pop $R1
      ${EndIf}
    ${EndIf}
    Sleep 250
  ${Loop}
  ClearErrors
!macroend

Function .onInit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "${NAME} needs 64-bit Windows 10 or newer." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  SetRegView 64
  SetShellVarContext current

  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/P" $R1
  ${IfNot} ${Errors}
    StrCpy $Passive 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${IfNot} ${Errors}
    StrCpy $Update 1
  ${EndIf}

  ; Where the last setup put it, unless /D= names a folder.
  ${If} $INSTDIR == "$LOCALAPPDATA\${NAME}"
    ReadRegStr $R0 HKCU "${FOLDER_KEY}" ""
    ${If} $R0 != ""
      StrCpy $INSTDIR $R0
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext current
FunctionEnd

Function SkipIfPassive
  ${If} $Passive == 1
    Abort
  ${EndIf}
FunctionEnd

Function StartApp
  ; Windows marks what a "setup" program starts, and the mark slows the app down.
  System::Call 'kernel32::SetEnvironmentVariable(t "__COMPAT_LAYER", p 0)'
  SetOutPath $INSTDIR
  Exec '"$INSTDIR\unmuze.exe"'
FunctionEnd

Function DesktopShortcut
  SetOutPath $INSTDIR
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\unmuze.exe"
  !insertmacro SetAppId "$DESKTOP\${NAME}.lnk"
FunctionEnd

; The MSI installs for everyone. Two copies would fight over shortcuts and updates.
Function RemoveMsi
  StrCpy $R0 0
  ${Do}
    EnumRegKey $R1 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall" $R0
    ${If} $R1 == ""
      ${Break}
    ${EndIf}
    IntOp $R0 $R0 + 1
    ReadRegStr $R2 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\$R1" "DisplayName"
    ReadRegStr $R3 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\$R1" "Publisher"
    ReadRegDWORD $R4 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\$R1" "WindowsInstaller"
    ${If} "$R2|$R3|$R4" == "${NAME}|unmuze|1"
      DetailPrint "Removing the copy that is installed for everyone"
      ExecWait '"$SYSDIR\msiexec.exe" /x $R1 /passive /norestart' $R5
      ${If} $R5 <> 0
      ${AndIf} $R5 <> 3010
        MessageBox MB_ICONSTOP "The ${NAME} that is installed for everyone could not be removed. Remove it in the Windows settings, then run this setup again." /SD IDOK
        SetErrorLevel 2
        Abort
      ${EndIf}
      ${Break}
    ${EndIf}
  ${Loop}
  ClearErrors
FunctionEnd

Section
  Call RemoveMsi
  !insertmacro WaitUntilClosed
  SetOutPath $INSTDIR
  ClearErrors
  File "${FILES}\unmuze.exe"
  File "${FILES}\unmuze-core.exe"
  File "${FILES}\vcruntime140.dll"
  ; Without a window nobody sees a file fail, and an old app beside a new core would not work.
  ${If} ${Errors}
    SetErrorLevel 2
    Abort "The files of ${NAME} could not be written."
  ${EndIf}
  File "${FILES}\THIRD_PARTY_NOTICES.md"
  File "${FILES}\LICENSE"
  ; The updater in the app reads this to know which package to fetch.
  FileOpen $R0 "$INSTDIR\install-kind" w
  FileWrite $R0 "nsis$\n"
  FileClose $R0
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${FOLDER_KEY}" "" $INSTDIR
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$\"$INSTDIR\unmuze.exe$\""
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "unmuze"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTALL_KEY}" "MainBinaryName" "unmuze.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${HOMEPAGE}"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K /G=0" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0

  ${If} $Update != 1
    CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\unmuze.exe"
    !insertmacro SetAppId "$SMPROGRAMS\${NAME}.lnk"
    ${If} $Passive == 1
      Call DesktopShortcut
    ${EndIf}
  ${EndIf}

  ${If} $Passive == 1
    SetAutoClose true
  ${EndIf}
SectionEnd

Function .onInstSuccess
  ${If} $Passive == 1
  ${OrIf} ${Silent}
    ${GetParameters} $R0
    ClearErrors
    ${GetOptions} $R0 "/R" $R1
    ${IfNot} ${Errors}
      Call StartApp
    ${EndIf}
  ${EndIf}
FunctionEnd

Section Uninstall
  !insertmacro WaitUntilClosed
  Delete "$INSTDIR\unmuze.exe"
  Delete "$INSTDIR\unmuze-core.exe"
  Delete "$INSTDIR\vcruntime140.dll"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\install-kind"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${FOLDER_KEY}"
  DeleteRegKey /ifempty HKCU "Software\unmuze"

  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Delete the settings, the library list and the media tools of ${NAME} too? Your downloads stay where they are." /SD IDNO IDNO keep
  RMDir /r "$APPDATA\${ID}"
  RMDir /r "$LOCALAPPDATA\${ID}"
  keep:
SectionEnd
