// The rest of Sx_*(), hb_dbExists() and its kin, triggers; checked with Harbour
// and xHarbour (differences in docs/rtl.md, L13).
#include "hbsxdef.ch"
REQUEST DBFCDX
STATIC s_log := ""
PROCEDURE Main()
   LOCAL i, a, d
   SET DATE GERMAN
   FOR EACH d IN { "DBFNTX", "DBFCDX" }
   rddSetDefault( d )
   ? "== " + d
   ? "dbexists", hb_dbExists( "t1" ), hb_dbExists( "t1.dbf" ), hb_dbExists( "t1", "i1" )
   Sx_dbCreate( "t1", { { "CODE", "N", 4, 0 }, { "NAME", "C", 12, 0 }, { "NOTE", "M", 10, 0 }, { "D", "D", 8, 0 } } )
   ? NetErr(), hb_dbExists( "t1" ), hb_dbExists( "t1.dbf" ), hb_dbExists( "t1", "i1" )
   USE t1 NEW
   FOR i := 1 TO 12
      dbAppend(); FIELD->CODE := i; FIELD->NAME := "J" + Str( i % 5, 1 ) + "abc"; FIELD->D := StoD( "20240101" ) + i
      IF i % 3 == 0 ; FIELD->NOTE := Replicate( "text", i * 20 ) ; ENDIF
   NEXT
   INDEX ON FIELD->NAME TO i1
   ? hb_dbExists( "t1", "i1" ), hb_dbExists( "t1", "none" )
   S( "AutoOpen", {|| Sx_AutoOpen() } ); S( "AutoOpen", {|| Sx_AutoOpen( .F. ) } ); S( "AutoOpen", {|| Sx_AutoOpen( .T. ) } )
   S( "AutoShare", {|| Sx_AutoShare() } ); S( "AutoShare", {|| Sx_AutoShare( 1 ) } );  S( "AutoShare", {|| Sx_AutoShare( 0 ) } )
   S( "Blob2File", {|| Sx_Blob2File( "b.txt", "NOTE" ) } )
   dbGoto( 3 ); S( "Blob2File", {|| Sx_Blob2File( "b.txt", "NOTE" ) } ); ? Len( hb_MemoRead( "b.txt" ) )
   hb_MemoWrit( "c.txt", "text of the file" )
   S( "File2Blob", {|| Sx_File2Blob( "c.txt", "NOTE" ) } ); ? FIELD->NOTE
   S( "File2Blob", {|| Sx_File2Blob( "missing.txt", "NOTE" ) } ); ? FIELD->NOTE
   S( "Blob2File", {|| Sx_Blob2File( "", "NOTE" ) } ); S( "Blob2File", {|| Sx_Blob2File( "b.txt", "MISSING" ) } )
   S( "DToP", {|| hb_StrToHex( Sx_DToP( StoD( "20241229" ) ) ) } ); S( "DToP", {|| hb_StrToHex( Sx_DToP( StoD( "" ) ) ) } )
   S( "PToD", {|| Sx_PToD( Sx_DToP( StoD( "20241229" ) ) ) } ); S( "PToD", {|| Sx_PToD( "ab" ) } ); S( "PToD", {|| Sx_PToD( Sx_DToP( StoD( "" ) ) ) } )
   FOR EACH a IN { "a.txt", "plain", ".dot" }
      S( "FName " + a, {|| Sx_FNameParser( a ) } ); S( "FName " + a, {|| Sx_FNameParser( a, .T. ) } ); S( "FName " + a, {|| Sx_FNameParser( a, .F., .T. ) } ); S( "FName " + a, {|| Sx_FNameParser( a, .T., .T. ) } )
   NEXT
   S( "IDType", {|| Sx_IDType() } ); S( "IsDBT", {|| Sx_IsDBT() } ); S( "IsDBT", {|| Sx_IsDBT( "DBFNTX" ) } )
   S( "IsMyROX", {|| Sx_IsMyROX() } ); S( "IsROXLock", {|| Sx_IsROXLock() } )
   S( "MakeSem", {|| Sx_MakeSem( "sem1" ) } ); S( "IsSem", {|| Sx_IsSem( "sem1" ) } ); S( "KillSem", {|| Sx_KillSem( "sem1" ) } ); S( "IsSem", {|| Sx_IsSem( "sem1" ) } ); S( "KillSem", {|| Sx_KillSem( "sem1" ) } )
   S( "LockRetry", {|| Sx_LockRetry() } ); S( "LockRetry", {|| Sx_LockRetry( 5 ) } ); S( "LockRetry", {|| Sx_LockRetry() } )
   S( "MemoBlk", {|| Sx_MemoBlk() } ); S( "MemoExt", {|| Sx_MemoExt() } ); S( "SetMemoBlock", {|| Sx_SetMemoBlock() } )
   S( "SetTurbo", {|| Sx_SetTurbo() } ); S( "SetTurbo", {|| Sx_SetTurbo( .T. ) } ); S( "TurboArea", {|| Sx_TurboArea() } ); S( "SetTurbo", {|| Sx_SetTurbo( .F. ) } )
   FOR EACH a IN { "a  +  b", " f( 'x  y' ) + 1", 'x = "a   b"  .and.   y', "", "   " }
      S( "SlimFast", {|| "[" + Sx_SlimFast( a ) + "]" } )
   NEXT
   S( "SortOption", {|| Sx_SortOption() } ); S( "SortOption", {|| Sx_SortOption( .F. ) } ); S( "SortOption", {|| Sx_SortOption( .T. ) } )
   S( "StrXCheck", {|| Sx_StrXCheck() } ); S( "TableType", {|| Sx_TableType() } )
   S( "VSigLen", {|| Sx_VSigLen( "NAME" ) } ); S( "VSigLen", {|| Sx_VSigLen( 2 ) } ); S( "VSigLen", {|| Sx_VSigLen( 1 ) } ); S( "VSigLen", {|| Sx_VSigLen( "NOTE" ) } );  S( "VSigLen", {|| Sx_VSigLen( 99 ) } )
   S( "VFGet", {|| Sx_VFGet( "NAME", 20 ) } ); S( "VFGet", {|| Sx_VFGet( "CODE", 8 ) } ); S( "VFGet", {|| Sx_VFGet( "D", 8 ) } ); S( "VFGet", {|| Sx_VFGet( "no_field", 8 ) } )
   S( "WildMatch", {|| Sx_WildMatch( "J*", "Jabc" ) } ); S( "WildMatch", {|| Sx_WildMatch( "J?", "Jabc" ) } ); S( "WildMatch", {|| Sx_WildMatch( "J??c", "Jabc" ) } );  S( "WildMatch", {|| Sx_WildMatch( "", "Jabc" ) } )
   S( "rdd_Count", {|| rdd_Count() > 3 } ); S( "rdd_Info", {|| rdd_Info( "DBFNTX" ) } ); S( "rdd_Info", {|| rdd_Info( 1 ) } )
   S( "ClearOrder", {|| Sx_ClearOrder() } ); S( "ClearOrder", {|| Sx_ClearOrder( 1 ) } )
   S( "Error", {|| Sx_Error() } )
   S( "MemoPack", {|| Sx_MemoPack() } ); S( "MemoPack", {|| Sx_MemoPack( 128 ) } )
   dbGoto( 6 ); ? Len( FIELD->NOTE ), Right( FIELD->NOTE, 4 )
   S( "MemoBlk", {|| Sx_MemoBlk() } )
   dbCloseAll()
   S( "Rename", {|| hb_dbRename( "t1",, "t2" ) } ); ? File( "t2.dbf" ), File( "t2.dbt" ) .OR. File( "t2.fpt" ), File( "t1.dbf" )
   S( "Rename", {|| hb_dbRename( "none",, "t3" ) } )
   S( "Rename", {|| hb_dbRename( "t2", "i1", "i9" ) } ); ? hb_dbExists( "t2", "i9" ), hb_dbExists( "t2", "i1" )
   S( "Drop", {|| hb_dbDrop( "t2", "i9" ) } ); ? hb_dbExists( "t2", "i9" ), hb_dbExists( "t2" )
   S( "Drop", {|| hb_dbDrop( "t2" ) } ); ? File( "t2.dbf" ), File( "t2.dbt" ), File( "t2.fpt" )
   S( "Drop", {|| hb_dbDrop( "t2" ) } )
   S( "Drop", {|| hb_dbDrop() } );  S( "Rename", {|| hb_dbRename( "a" ) } );  S( "Exists", {|| hb_dbExists() } )
   S( "Temp", {|| hb_dbCreateTemp( "tmpa", { { "A", "C", 5, 0 }, { "M", "M", 10, 0 } } ) } )
   ? Alias(), Used(), FCount(); dbAppend(); FIELD->A := "x"; FIELD->M := "memo"; ? FIELD->A, FIELD->M; dbCloseArea()
   NEXT
   // triggers
   Sx_SetTrigger( TRIGGER_PENDING, "Trg" )
   dbCreate( "tt", { { "A", "C", 5, 0 }, { "N", "N", 5, 0 } } )
   ? "log", s_log; s_log := ""
   Sx_SetTrigger( TRIGGER_PENDING, "Trg" )
   USE tt NEW
   dbAppend(); FIELD->A := "x"; FIELD->N := 5; ? FIELD->N; dbCommit()
   dbDelete(); dbRecall(); dbSkip(); dbGoTop()
   ? s_log; s_log := ""
   ? Sx_SetTrigger( TRIGGER_DISABLE ); FIELD->N := 6; ? s_log
   ? Sx_SetTrigger( TRIGGER_ENABLE ); FIELD->N := 7; ? s_log ; s_log := ""
   PACK
   ZAP
   ? s_log; s_log := ""
   ? Sx_SetTrigger( TRIGGER_REMOVE ); dbAppend(); ? s_log
   ? Sx_SetTrigger( TRIGGER_INSTALL, "TRG" ); dbAppend(); ? s_log ; s_log := ""
   dbCloseArea()
   ? s_log
   ? E( {|| Sx_SetTrigger( TRIGGER_INSTALL, "NO_FUNC" ) } ), E( {|| Sx_SetTrigger() } )
   RETURN
FUNCTION Trg( nEvent, nArea, nField, xVal )
   s_log += hb_ntos( nEvent ) + "/" + hb_ntos( nArea ) + "/" + iif( ValType( nField ) == "N", hb_ntos( nField ), "" ) + iif( ValType( xVal ) == "N", "=" + hb_ntos( xVal ), "" ) + " "
   RETURN .T.
PROCEDURE S( c, b )
   LOCAL x := E( b ), r := ValType( x ) + " "
   DO CASE
   CASE ValType( x ) $ "CM" ; r += "[" + x + "]"
   CASE ValType( x ) == "N" ; r += LTrim( Str( x ) )
   CASE ValType( x ) == "L" ; r += iif( x, "T", "F" )
   CASE ValType( x ) == "D" ; r += DToC( x )
   CASE ValType( x ) == "A" ; r += LTrim( Str( Len( x ) ) ); AEval( x, {| v | r += " " + hb_CStr( v ) } )
   ENDCASE
   ? c, r
   RETURN
FUNCTION E( b )
   LOCAL e, r := "", bOld := ErrorBlock( {| o | Break( o ) } )
   BEGIN SEQUENCE
      r := Eval( b )
   RECOVER USING e
      r := "ERR " + e:SubSystem + "/" + LTrim( Str( e:SubCode ) ) + " " + e:Description + " " + e:Operation + " " + LTrim( Str( e:GenCode ) ) + iif( e:CanRetry, "R", "" ) + iif( e:CanDefault, "D", "" ) + iif( e:CanSubstitute, "S", "" )
      IF ValType( e:Args ) == "A"
         AEval( e:Args, {| a | r += " " + ValType( a ) } )
      ENDIF
   END SEQUENCE
   ErrorBlock( bOld )
   RETURN r
