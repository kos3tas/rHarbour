// The table managers DBU and rTab: what a wrong file is (tools/dbu/dbuerr.prg)
// and the log of errors.
STATIC s_cBase
#include "../../tools/dbu/dbucore.prg"
#include "../../tools/dbu/dbuerr.prg"

PROCEDURE Main()

   LOCAL cTable, cIndex, cMemo, cLog, n, oError, cLine

   s_cBase := hb_DirBase() + "dbu_errors_tmp"
   cLog := s_cBase + ".log"
   dbCreate( s_cBase, { { "CODE", "N", 5, 0 }, { "NAME", "C", 10, 0 }, { "NOTE", "M", 10, 0 } }, "DBFCDX" )
   dbUseArea( .T., "DBFCDX", s_cBase, "T" )
   FOR n := 1 TO 3
      dbAppend()
      FieldPut( 1, n )
      FieldPut( 3, "note" )
   NEXT
   OrdCreate( s_cBase + ".cdx", "CODE", "CODE" )
   dbCloseArea()
   dbCreate( s_cBase + "2", { { "CODE", "N", 5, 0 } }, "DBFNTX" )
   dbUseArea( .T., "DBFNTX", s_cBase + "2", "T" )
   dbAppend()
   OrdCreate( s_cBase + "2.ntx",, "CODE" )
   dbCloseArea()
   cTable := hb_MemoRead( s_cBase + ".dbf" )
   cIndex := hb_MemoRead( s_cBase + ".cdx" )
   cMemo := hb_MemoRead( s_cBase + ".fpt" )

   ? "good files"
   Look( ".dbf" )
   Look( ".cdx" )
   Look( ".fpt" )
   Look( "2.ntx" )
   Look( "2.dbf" )

   ? "wrong tables"
   Try1( "text", "name;city" + Chr( 10 ) + "Petr;Brno" + Chr( 10 ) )
   Try1( "empty", "" )
   Try1( "xlsx", "PK" + Chr( 3 ) + Chr( 4 ) + Replicate( Chr( 0 ), 26 ) + "[Content_Types].xml" )
   Try1( "zip", "PK" + Chr( 3 ) + Chr( 4 ) + Replicate( Chr( 0 ), 26 ) + "a.txt" )
   Try1( "pdf", "%PDF-1.4" + Chr( 10 ) )
   Try1( "index", cIndex )
   Try1( "header", Left( cTable, 20 ) )
   Try1( "field", Stuff( cTable, 44, 1, "?" ) )
   Try1( "short", Left( cTable, Len( cTable ) - 30 ) )
   Try1( "nomemo", cTable )
   Try1( "short2", Left( hb_MemoRead( s_cBase + "2.dbf" ), 67 ) )
   Try1( "random", Replicate( Chr( 255 ) + Chr( 1 ), 600 ) )
   ? "missing", DbuInspect( s_cBase + "_none.dbf" )[ "kind" ]
   ? "folder", DbuInspect( hb_DirBase() )[ "kind" ]

   ? "log"
   TRY
      dbUseArea( .T., "DBFCDX", s_cBase + "_none", "T" )
   CATCH oError
      FOR EACH cLine IN DbuErrorLines( oError, "Open", { "MAIN (1)" } )
         IF ! Left( cLine, 5 ) == "file:"
            ? cLine
         ENDIF
      NEXT
      ? DbuLogWrite( cLog, "first", { "one" } ), DbuLogWrite( cLog, "second", { "two" } )
   END
   cLine := hb_MemoRead( cLog )
   ? Len( DbuSplit( cLine, "=== " ) ) - 1, "one" $ cLine, "two" $ cLine
   ? DbuLogWrite( hb_DirBase() + "no_such_folder_x/a.log", "x", {} )

   FOR EACH cLine IN { ".dbf", ".cdx", ".fpt", ".log", "2.dbf", "2.ntx" }
      FErase( s_cBase + cLine )
   NEXT
   HB_SYMBOL_UNUSED( cMemo )

   RETURN

STATIC PROCEDURE Try1( cName, cBytes )

   LOCAL cFile := s_cBase + "_" + cName + ".dbf", nHandle := FCreate( cFile )

   FWrite( nHandle, cBytes )
   FClose( nHandle )
   Look( "_" + cName + ".dbf" )
   FErase( cFile )

   RETURN

STATIC PROCEDURE Look( cExt )

   LOCAL h := DbuInspect( s_cBase + cExt )

   ? PadR( cExt, 12 ), h[ "kind" ], iif( h[ "fault" ] == "", "-", h[ "fault" ] ), LTrim( Str( h[ "missing" ] ) )

   RETURN
