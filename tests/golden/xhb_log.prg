/* Dumps and traces, streams, background tasks and the log of the library xhb. */
#include "hblog.ch"
#include "hbclass.ch"
#include "fileio.ch"
CLASS TX
DATA a INIT 1
DATA b INIT {1,"x"}
METHOD m()
HIDDEN:
DATA h INIT "hid"
PROTECTED:
DATA p INIT .T.
ENDCLASS
METHOD m() CLASS TX
RETURN NIL
PROCEDURE Main()
LOCAL b,a:={1,2,3}, o, s, r, w, nT := 0, id
b := hb_ArrayBlock( a, 2 ) ; Eval( b, 9 ) ; ? a[2], Eval( b )
? hb_Decode( 2, 1, "a", 2, "b", "z" ), hb_Decode( 5, 1, "a", 2, "b", "z" ), hb_Decode( 5, 1,"a" ), hb_Decode( 5 )
? hb_Decode( 2, { 1, "a", 2, "b" } ), hb_Decode( 2, { {1,"a"},{2,"b"} } ), hb_Decode( 7, { {1,"a"},{2,"b"},"df" } )
? hb_Decode( "k", { "k" => "v", "l" => "w" } ), hb_DecodeOrEmpty( 7, 1, 2 )
? "[" + sprintf( "a%db%5dc%05dd%+de%8.2ff%s%%|%6s|%c\t.\\", 1, 2, 3, 4, 5.678, "str", "ab", "c" ) + "]"
? "[" + sprintf( "%u %05d %+5d %l", -3, -42, 7, 8 ) + "]"
? hb_DumpVar( { 1, "a", { 2, .T. }, { "k" => 5 } }, .T. )
? hb_DumpVar( { 1, "a", { 2, { 3 } } }, .T., 2 )
? hb_DumpVar( { "a" => 1, "b" => {1} } )
? hb_DumpVar( 5 )
? hb_DumpVar( TX():New(), .T. )
SET TRACE ON
FErase( "tr.log" )
Set( _SET_TRACEFILE, "tr.log" )
? TraceLog( "abc", 5, .T., NIL )
? MemoRead( "tr.log" )
FErase( "tr.log" )
w := FileWriter( "st.txt" ) ; w:Write( "hello world", 0, 11 ) ; w:WriteByte( "!" ) ; ? w:nPosition, w:lCanWrite ; w:Close()
r := FileReader( "st.txt" ) ; ? r:nLength ; s := Space( 5 ) ; ? r:Read( @s, 0, 5 ), s, r:ReadByte(), r:nPosition
w := FileWriter( "st2.txt" ) ; r:CopyTo( w ) ; w:Close() ; ? MemoRead( "st2.txt" ), r:nPosition ; r:Close()
FErase( "st.txt" ) ; FErase( "st2.txt" )
id := hb_BackgroundAdd( {|| nT++ } ) ; ? id, hb_BackgroundAdd( 5 )
hb_BackgroundRun() ; ? nT
SET BACKGROUND TASKS ON
hb_BackgroundRun() ; ? nT ; hb_BackgroundRun() ; ? nT ; hb_BackgroundRun() ; ? nT
hb_BackgroundRun( id ) ; ? nT ; ? hb_BackgroundActive( id, .F. ), hb_BackgroundActive( id ), hb_BackgroundTime( id, 50 ), hb_BackgroundTime( id )
? ValType( hb_BackgroundDel( id ) ), hb_BackgroundDel( id )
FErase( "l.log" )
INIT LOG FILE( HB_LOG_INFO, "l.log", 1, 3 ) NAME "prog"
SET LOG STYLE HB_LOG_ST_NAME + HB_LOG_ST_LEVEL
LOG "first", 5, .T.
LOG "warn" PRIORITY 3
LOG "dbg" PRIO DEBUG
LOG Replicate( "x", 1100 ) PRIORITY 2
LOG "after"
CLOSE LOG
ShowLog( "l.log.000" ) ; ShowLog( "l.log" )
? File( "l.log.000" )
FErase( "l.log" ) ; FErase( "l.log.000" )
RETURN

// The lines of a log without their times.
PROCEDURE ShowLog( cFile )
LOCAL cLine
FOR EACH cLine IN hb_ATokens( StrTran( hb_MemoRead( cFile ), Chr( 13 ) ), Chr( 10 ) )
IF ! Empty( cLine )
? iif( IsDigit( cLine ), "<time>" + SubStr( cLine, 20 ), Left( cLine, 40 ) )
ENDIF
NEXT
RETURN
