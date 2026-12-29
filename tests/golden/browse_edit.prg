// rharbour-test: args --gt dump
// Browse(): frame and status line, moving, editing a cell with Enter, Del (deleted mark), appending past the last record, Ins.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"

PROCEDURE Main()
   LOCAL n
   SET DATE TO ANSI
   SnapOpen()
   ? Browse()
   dbCreate( "br1data", { { "NAME", "C", 8, 0 }, { "NUM", "N", 5, 1 }, { "DT", "D", 8, 0 }, { "OK", "L", 1, 0 } } )
   USE br1data NEW EXCLUSIVE
   FOR n := 1 TO 4
      dbAppend()
      FIELD->NAME := "Item" + LTrim( Str( n ) )
      FIELD->NUM := n * 1.5
      FIELD->DT := SToD( "20240301" ) + n
      FIELD->OK := n % 2 == 1
   NEXT
   dbGoTop()
   SetColor( "W/N,N/W,GR+/N,B/W,R/N" )
   CLS
   @ 0, 0 SAY "behind"
   SetKey( Asc( "~" ), {|| Snap( "key ~ rec " + LTrim( Str( RecNo() ) ) + " eof " + iif( Eof(), "T", "F" ), 0, 12 ) } )
   KEYBOARD "~" + Chr( K_DOWN ) + Chr( K_RIGHT ) + "~" + ;
      Chr( K_ENTER ) + "~" + "7" + Chr( K_ENTER ) + "~" + ;   // edit NUM, Enter moves right
      Chr( K_DEL ) + "~" + Chr( K_UP ) + "~" + Chr( K_DEL ) + "~" + ;
      Chr( K_CTRL_PGDN ) + Chr( K_DOWN ) + "~" + Chr( K_HOME ) + Chr( K_ENTER ) + "New" + Chr( K_ENTER ) + "~" + ;
      Chr( K_PGUP ) + "~" + Chr( K_INS ) + Chr( K_ESC )
   ? Browse( 1, 1, 10, 50 )
   Snap( "after", 0, 12 )
   ? RecNo(), LastRec(), Deleted(), Row(), Col()
   GO 2
   ? Deleted(), FIELD->NUM
   GO 5
   ? FIELD->NAME, ReadInsert()
   Snap( "end", 0, 16 )
   SnapClose()
   RETURN
