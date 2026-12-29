// rharbour-test: windows
/* The version of Windows and its registry. */
#define HKLM 0

PROCEDURE Main()

   LOCAL aVersion := OS_VersionInfo()
   LOCAL cKey := "SOFTWARE\Microsoft\Windows NT\CurrentVersion"

   ? ValType( aVersion ), Len( aVersion ), aVersion[ 1 ] >= 5, OS_IsWinNT(), OS_IsWin9x()
   ? ValType( GetRegistry( HKLM, cKey, "CurrentVersion" ) ), GetRegistry( HKLM, cKey, "no such entry" )
   ? QueryRegistry( HKLM, cKey, "CurrentVersion", GetRegistry( HKLM, cKey, "CurrentVersion" ), .F. )

   RETURN
