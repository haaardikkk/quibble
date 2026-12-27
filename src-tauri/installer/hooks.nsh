; Plain words on the installer's pages, and a clean uninstall.
!define MUI_BGCOLOR "D3D7DA"
!define MUI_TEXTCOLOR "1A1E22"
!define MUI_WELCOMEPAGE_TITLE "Something's off?$\r$\nSay so."
!define MUI_WELCOMEPAGE_TEXT "This puts Quibble on your PC. It takes a few seconds and needs no administrator.$\r$\n$\r$\nThe first time you open it, Quibble downloads its speech model (482 MB, once). After that your voice is understood on this PC, offline and free."
!define MUI_FINISHPAGE_TITLE "Quibble is ready"
!define MUI_FINISHPAGE_TEXT "Press Alt+Shift+N in any app, point at what's off and say it. Press it again to save.$\r$\n$\r$\nQuibble waits by the clock when its window is closed."
!define MUI_FINISHPAGE_RUN_TEXT "Open Quibble"

!macro NSIS_HOOK_PREFINISHPAGE
  ; Go straight on when the files are in place.
  !undef MUI_FINISHPAGE_NOAUTOCLOSE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  SetAutoClose true
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; The speech model is large and can be downloaded again. Notes stay where they are.
  ${If} $UpdateMode <> 1
    RMDir /r "$APPDATA\${PRODUCTNAME}\models"
  ${EndIf}
!macroend
