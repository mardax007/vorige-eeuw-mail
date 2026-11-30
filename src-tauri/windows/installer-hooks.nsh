; Decision 38: an AI agent may have the helper vem-mcp.exe running. Windows keeps a running
; program's file locked, so a silent update could not replace it. Stop it first; the agent's
; client starts it again. The install is per user without admin rights, so only this user's
; copies can be stopped. Nothing running: taskkill fails, and that is fine.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM vem-mcp.exe'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM vem-mcp.exe'
!macroend
