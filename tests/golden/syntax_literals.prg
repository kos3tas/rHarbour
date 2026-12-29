// Dates 0d..., d"...", timestamps t"..." and strings with escapes e"...".

#define FIRST_DAY 0d20260102
PROCEDURE Main()
   LOCAL e := 1, d := 2, t := 3
   ? FIRST_DAY, ValType( 0d0 ), 0d0 == CToD( "" ), 0d20260131 + 1
   ? e"a\tb\"c\\d\x41\101", Len( e"\xFF\0\e" ), E"x\r\n" == "x" + Chr( 13 ) + Chr( 10 ), Len( e"\q" )
   ? t"2026-01-02 10:11:12.5", d"2026-01-02"
   ? e + d + t
RETURN
