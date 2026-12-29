// rharbour-test: args --gt dump
// Screen functions of Nanforum: boxes, colors, regions, messages, menus,
// FT_PickDay(), FT_ArEdit(), FT_DispFile(); snapshots compared with Harbour
// (hbnf, GTSTD).
#include "inkey.ch"
#include "set.ch"
#include "ftmenuto.ch"
STATIC s_n := 0, s_c := ""
PROCEDURE Snp()
   Snap( s_c + hb_ntos( ++s_n ) )
   RETURN
PROCEDURE Fill()
   LOCAL i
   SetColor( "W/N" )
   CLS
   FOR i := 0 TO 24
      hb_DispOutAt( i, 0, Replicate( Chr( 97 + i ), 80 ) )
   NEXT
   SetPos( 0, 0 )
   RETURN
PROCEDURE T( c, aKeys )
   s_c := c
   s_n := 0
   Fill()
   IF aKeys != NIL
      hb_keyPut( aKeys )
   ENDIF
   RETURN
PROCEDURE Main()
   LOCAL aKeys, c, n, a, aO, aO2, aBar, aCol, v := 2, d := { { "aa", "bb", "cc" }, { 1, 2, 3 } }, e := 2, x
   Set( _SET_DATEFORMAT, "yyyy.mm.dd" )
   SetMode( 25, 80 )
   SnapOpen()
   SetKey( K_F9, {|| Snp() } )
   T( "xbox" )
   FT_XBox( "L",, "D", "W+/B", "GR+/B", 3, 5, "Line one", " two ", "the third line" )
   FT_XBox( ,,,,,,, "Line one", " two" )
   FT_XBox( "C", "", "S", "W/R", "N/W", 30, 70, "a", "b", "c", "d", "e", "f", "g", "hhhhhhhhhhhhhhhhhhhhhhhhhh" )
   Snp()
   T( "attr" )
   c := FT_SaveAtt( 2, 2, 5, 9 )
   FT_SetAttr( 2, 2, 4, 20, 30 )
   FT_RevAttr( 3, 3, 4, 10 )
   FT_RevChr( 6, 6 )
   FT_RestAtt( 8, 8, 11, 15, FT_SaveAtt( 2, 2, 5, 9 ) )
   FT_RestAtt( 2, 2, 2, 5, c )
   FT_Shadow( 12, 12, 14, 20 )
   FT_Shadow( 12, 32, 14, 40, 7 )
   FT_CLS( 16, 3, 17, 10, 47 )
   FT_VidStr( 18, 3, "abc", 100 )
   FT_WrtChr( 18, 10, "abc", 100 )
   FT_Blink( "blink", 19, 5 )
   Snp()
   T( "rgn" )
   c := FT_SavRgn( 2, 2, 3, 8 )
   FT_RgnStack( "push", 5, 5, 6, 10 )
   FT_RgnStack( "push", 5, 15, 6, 20 )
   FT_PushVid()
   CLS
   FT_RstRgn( c )
   FT_RstRgn( c, 20, 60 )
   Snp()
   FT_PopVid()
   hb_Scroll( 5, 5, 6, 20 )
   Snp()
   FT_RgnStack( "pop" )
   Snp()
   FT_RgnStack( "push", 5, 15, 6, 20 )
   hb_Scroll( 5, 5, 6, 20 )
   FT_RgnStack( "pop all" )
   Snp()
   T( "msg", { K_F9, Asc( "y" ) } )
   SnapText( FT_DispMsg( { { "Do you [really] want?", "[Y]es or [N]o" }, { "W+/B", "GR+/B", "R/W" } }, "Y" ) )
   Snp()
   hb_keyPut( { Asc( "q" ), K_F9, Asc( "n" ) } )
   SnapText( FT_DispMsg( { { "Do you [really] want?", "[Y]es or [N]o" }, { "W+/B", NIL, "R/W" } }, "YN", 3, 5, 1, .F. ) )
   FT_DispMsg( { { "Stays" }, { "W+/B", "W+/R" } },, 10 )
   Snp()
   T( "menuto", { K_F9, K_DOWN, K_F9, K_END, K_F9, K_LEFT, K_F9, K_RIGHT, K_UP, K_HOME, Asc( "t" ) } )
   Set( _SET_MESSAGE, 24 )
   @ 3, 5 PROMPT "One" COLOR "W/B,W+/R" MESSAGE "The first" MSGCOLOR "GR+/N"
   @ 4, 5 PROMPT "Two" COLOR "W/B,W+/R" TRIGGER 1 TRIGGERCOLOR "R/B,B/R"
   @ 5, 5 PROMPT "xThree" COLOR "W/B,W+/R" MESSAGE "third" MSGROW 22 MSGCOL 10 TRIGGER 2 DOWN 1 LEFT 9
   MENU TO v
   SnapText( v )
   Snp()
   hb_keyPut( { K_F9, Asc( "b" ), K_F9, K_ESC } )
   v := 0
   @ 7, 5 PROMPT "Aaa"
   @ 8, 5 PROMPT "Bbb" EXECUTE {|| SnapText( v ) }
   MENU TO v COLD
   SnapText( v )
   T( "menu2", { K_F9, K_DOWN, K_F9, K_ENTER, K_ESC } )
   FT_Menu2( { { "Add", "Adds it", {|| SnapText( "add" ) } }, { "Edit it",, {|| SnapText( "edit" ) } }, { "Quit" } } )
   Snp()
   T( "pick", { K_F9, K_DOWN, K_DOWN, K_F9, K_ENTER } )
   SnapText( FT_PickDay() )
   Snp()
   T( "aredit", { K_DOWN, K_F7, K_F8, K_RIGHT, K_ENTER } )
   SetColor( "W/N,N/W" )
   SnapText( FT_ArEdit( 3, 5, 10, 40, d, @e, { "Name", "Number" }, { {|| d[ 1, e ] }, {|| d[ 2, e ] } } ) )
   SnapText( e )
   SnapText( d )
   Snp()
   T( "file", { 65 } )
   hb_MemoWrit( "x_.txt", LongText() )
   SnapText( FT_DFSetup( "none.txt" ) )
   SnapText( FT_DFSetup( "x_.txt", 3, 5, 12, 40, 1, 7, 15, "Aq", .F., 5, 80, 4096 ) )
   FOR EACH a IN { { 65 }, { K_DOWN, K_DOWN, 65 }, { K_PGDN, 65 }, { K_RIGHT, K_RIGHT, 65 }, { K_END, 65 }, { K_LEFT, 65 }, { K_HOME, K_CTRL_PGDN, 65 }, { K_UP, 65 }, { K_PGUP, 65 }, { K_CTRL_PGUP, K_CTRL_RIGHT, Asc( "q" ) } }
      hb_keyPut( a )
      SnapText( FT_DispFile() )
      Snp()
   NEXT
   FT_DFClose()
   FT_DFSetup( "x_.txt", 3, 5, 12, 40, 14, 7, 15, { K_F2 }, .T., 5, 80, 4096 )
   FOR EACH a IN { { K_F2 }, { K_DOWN, K_F2 }, { K_UP, K_ESC } }
      hb_keyPut( a )
      SnapText( FT_DispFile() )
      Snp()
   NEXT
   FT_DFClose()
   FErase( "x_.txt" )
   T( "misc" )
   SetPos( 4, 6 )
   SnapText( { FT_InvClr( "W+/B" ), FT_InvClr( "N/W*, r/g" ), FT_InvClr( "GR+*/B" ), FT_InvClr(), FT_Color2N( "W+/B" ), FT_Color2N( "zz" ), FT_N2Color( 31 ), FT_N2Color( 256 ), FT_N2Color( 200 ), ;
      FT_GetVCur(), FT_GetVPg(), FT_GetMode(), FT_PutKey( "x" ), FT_PutKey( 66 ), FT_SInkey( 0 ), FT_LastKey( 5 ), LastKey(), ValType( FT_Shift() ) + ValType( FT_Ctrl() ) + ValType( FT_Alt() ) + ValType( FT_NumLock() ) + ValType( FT_CapLock() ) } )
   SnapText( { FT_MVersion( @a, @c, @n ), a, c, n, FT_MGetSens( @a, @c, @n ), a, c, n, FT_MGetPage(), FT_MCursor(), FT_MCursor( .T. ), FT_MCursor( .F. ), FT_MGetPos(), FT_MSetSens( 1, 2, 3 ) } )
   T( "bar" )
   n := hb_idleAdd( {|| iif( NextKey() == 0 .AND. ! Empty( aKeys ), ( hb_keyPut( aKeys[ 1 ] ), hb_ADel( aKeys, 1, .T. ) ), NIL ) } )
   aKeys := ( { K_F9, K_DOWN, K_F9, K_RIGHT, K_F9, K_UP, K_F9, K_HOME, Asc( "s" ), K_END, K_F9, K_ALT_F, K_F9, K_ENTER } )
   aO := { { {}, {}, {} }, { {}, {}, {} }, { {}, {}, {} } }
   FT_Fill( aO[ 1 ], "First option ", {|| SnapText( "first" ), .F. }, .T. )
   FT_Fill( aO[ 1 ], "Second option", {|| SnapText( "second" ), .T. }, .T. )
   FT_Fill( aO[ 2 ], "Alpha", {|| .T. }, .F. )
   FT_Fill( aO[ 2 ], "Beta", {|| .T. }, .T. )
   FT_Fill( aO[ 2 ], "Gamma", {|| .T. }, .T. )
   FT_Fill( aO[ 3 ], "Quit the program now", {|| .F. }, .T. )
   FT_Menu1( { " File ", " Edit ", " Something longer to the right and further so that it moves " }, aO, { "W+/B", "W/B", "N/W", "W+/R", "N+/B" }, 1 )
   Snp()
   SnapClose()
   RETURN
PROCEDURE SnapText( x )
   FWrite( SnapFile(), hb_ValToExp( x ) + Chr( 10 ) )
   RETURN
FUNCTION LongText()
   LOCAL i, c := ""
   FOR i := 1 TO 30
      c += "Line " + hb_ntos( i ) + Chr( 9 ) + "tab" + Replicate( Chr( 64 + i ), i * 2 ) + Chr( 13 ) + Chr( 10 )
   NEXT
   RETURN c
#include "tbsnap.ch"
