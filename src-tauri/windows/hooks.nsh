!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\OneType.Text" "" "Text Document"
  WriteRegStr SHCTX "Software\Classes\OneType.Text\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr SHCTX "Software\Classes\OneType.Text\shell" "" "open"
  WriteRegStr SHCTX "Software\Classes\OneType.Text\shell\open" "" "Open with ${PRODUCTNAME}"
  WriteRegStr SHCTX "Software\Classes\OneType.Text\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  WriteRegStr SHCTX "Software\Classes\.txt\OpenWithProgids" "OneType.Text" ""
  WriteRegStr SHCTX "Software\Classes\.md\OpenWithProgids" "OneType.Markdown" ""
  WriteRegStr SHCTX "Software\Classes\.markdown\OpenWithProgids" "OneType.Markdown" ""
  System::Call "shell32::SHChangeNotify(i,i,i,i) (0x08000000, 0x1000, 0, 0)"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue SHCTX "Software\Classes\.txt\OpenWithProgids" "OneType.Text"
  DeleteRegValue SHCTX "Software\Classes\.md\OpenWithProgids" "OneType.Markdown"
  DeleteRegValue SHCTX "Software\Classes\.markdown\OpenWithProgids" "OneType.Markdown"
  DeleteRegKey SHCTX "Software\Classes\OneType.Text"
  System::Call "shell32::SHChangeNotify(i,i,i,i) (0x08000000, 0x1000, 0, 0)"
!macroend
