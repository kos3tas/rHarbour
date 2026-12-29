// The table manager rTab: the layout, relations and view files
// (tools/rtab/rtabview.prg, DbuConnect() of tools/dbu/dbucore.prg).
#include "../../tools/dbu/dbucore.prg"
#include "../../tools/rtab/rtabview.prg"

PROCEDURE Main()

   LOCAL aTables, cBase := hb_DirBase() + "rtab_view_tmp", n, cText, hView, cMode, aLost, x

   ? "layout"
   FOR EACH cMode IN { "auto", "rows", "cols" }
      FOR EACH n IN { 1, 2, 3, 4, 5, 6, 9 }
         ? cMode, LTrim( Str( n ) ) + ":", Panes( RtLayout( n, cMode, 1, 0, 23, 79 ) )
      NEXT
   NEXT
   ? "small", Panes( RtLayout( 3, "auto", 1, 0, 6, 39 ) ), "none", Len( RtLayout( 0, "auto", 1, 0, 23, 79 ) )
   ? "large", Panes( RtLayout( 4, "auto", 1, 0, 48, 159 ) )

   ? "aliases"
   ? DbuUsesAlias( "GOODS->NAME", "GOODS" ), DbuUsesAlias( "goods -> name", "GOODS" ), DbuUsesAlias( "MYGOODS->NAME", "GOODS" ), ;
      DbuUsesAlias( "MYGOODS->A + GOODS->B", "GOODS" ), DbuUsesAlias( "NAME", "GOODS" ), DbuUsesAlias( "A->B + 1", "A" )

   dbCreate( cBase + "1", { { "CODE", "N", 3, 0 }, { "NAME", "C", 10, 0 } }, "DBFCDX" )
   dbCreate( cBase + "2", { { "CODE", "N", 3, 0 }, { "QTY", "N", 5, 0 } }, "DBFCDX" )
   dbUseArea( .T., "DBFCDX", cBase + "1", "ONE" )
   FOR n := 1 TO 3
      dbAppend()
      FieldPut( 1, n )
      FieldPut( 2, "name " + Str( n, 1 ) )
   NEXT
   dbUseArea( .T., "DBFCDX", cBase + "2", "TWO" )
   FOR n := 1 TO 7
      dbAppend()
      FieldPut( 1, n % 2 + 1 )
      FieldPut( 2, n * 10 )
   NEXT
   OrdCreate( cBase + "2.cdx", "CODE", "CODE" )
   aTables := { NewTab( cBase + "1.dbf", "ONE" ), NewTab( cBase + "2.dbf", "TWO" ) }

   ? "relation"
   aTables[ 1 ][ "relations" ] := { { "into" => "TWO", "expr" => "CODE", "order" => "CODE", "only" => .T. } }
   ? Len( DbuConnect( aTables ) ), aTables[ 2 ][ "order" ]
   ONE->( dbGoTop() )
   DO WHILE ! ONE->( Eof() )
      ? ONE->CODE, "-"
      TWO->( dbGoTop() )
      DO WHILE ! TWO->( Eof() )
         ?? TWO->QTY
         TWO->( dbSkip() )
      ENDDO
      ONE->( dbSkip() )
   ENDDO
   ? DbuLeadsTo( aTables, "ONE", "TWO" ), DbuLeadsTo( aTables, "TWO", "ONE" ), DbuLeadsTo( aTables, "TWO", "TWO" )

   ? "wrong relations"
   ONE->( dbGoTop() )
   FOR EACH x IN { { "NAME", "CODE" }, { "NONE", "CODE" }, { "CODE", "OTHER" }, { "CODE", "" }, { "NAME", "" } }
      aTables[ 1 ][ "relations" ] := { { "into" => "TWO", "expr" => x[ 1 ], "order" => x[ 2 ], "only" => .F. } }
      aLost := DbuConnect( aTables )
      ? x[ 1 ], x[ 2 ], iif( Len( aLost ) == 0, "ok", aLost[ 1 ][ "why" ] ), Len( aTables[ 1 ][ "relations" ] )
   NEXT
   aTables[ 1 ][ "relations" ] := {}
   DbuConnect( aTables )
   TWO->( dbGoTop() )
   n := 0
   TWO->( dbEval( {|| n++ } ) )
   ? "all records again", n

   ? "view"
   aTables[ 1 ][ "relations" ] := { { "into" => "TWO", "expr" => "CODE", "order" => "CODE", "only" => .T. } }
   aTables[ 1 ][ "columns" ] := { { "expr" => "NAME", "head" => "", "width" => 0 }, { "expr" => "TWO->QTY * 2", "head" => "Twice", "width" => 8 } }
   aTables[ 2 ][ "filter" ] := 'QTY > 20 .AND. "a" != "b"'
   DbuConnect( aTables )
   cText := RtViewText( aTables, { "layout" => "cols", "zoom" => .F., "deleted" => .T., "current" => 2 }, cBase + ".rtv" )
   ? StrTran( cText, Chr( 13 ) )
   hView := RtViewParse( cText, cBase + ".rtv" )
   ? hView[ "layout" ], hView[ "zoom" ], hView[ "deleted" ], hView[ "current" ], Len( hView[ "tables" ] )
   ? hView[ "tables" ][ 1 ][ "file" ] == DbuFullPath( cBase + "1.dbf" ), hView[ "tables" ][ 1 ][ "columns" ][ 2 ][ "expr" ], ;
      hView[ "tables" ][ 1 ][ "relations" ][ 1 ][ "into" ], hView[ "tables" ][ 2 ][ "filter" ], hView[ "tables" ][ 2 ][ "columns" ] == NIL

   ? "wrong views"
   ? RtViewParse( "", "a.rtv" ) == NIL, RtViewParse( "[1]", "a.rtv" ) == NIL, RtViewParse( '{"rtab":2}', "a.rtv" ) == NIL, ;
      RtViewParse( '{"tables":[]}', "a.rtv" ) == NIL
   hView := RtViewParse( '{"rtab":1,"layout":5,"zoom":"x","tables":[7,{"file":3},{"file":"/x/a.dbf","alias":"A->B","driver":"DBFNTX",' + ;
      '"record":"x","columns":[1,{"expr":""}],"relations":[{"into":"Q","expr":"A","only":true}]}]}', "a.rtv" )
   x := hView[ "tables" ][ 1 ]
   ? hView[ "layout" ], hView[ "zoom" ], Len( hView[ "tables" ] ), x[ "file" ], x[ "alias" ] == "", x[ "driver" ], x[ "record" ], ;
      x[ "columns" ] == NIL, x[ "relations" ][ 1 ][ "only" ]

   CLOSE DATABASES
   FOR EACH x IN { "1.dbf", "2.dbf", "2.cdx" }
      FErase( cBase + x )
   NEXT

   RETURN

STATIC FUNCTION NewTab( cFile, cAlias )

   RETURN { "file" => cFile, "alias" => cAlias, "driver" => "DBFCDX", "page" => "CS852", "indexes" => {}, "order" => "", ;
      "filter" => "", "show" => .T., "col" => 2, "columns" => NIL, "relations" => {} }

STATIC FUNCTION Panes( aPanes )

   LOCAL cText := "", aPane

   FOR EACH aPane IN aPanes
      cText += LTrim( Str( aPane[ 1 ] ) ) + "," + LTrim( Str( aPane[ 2 ] ) ) + "-" + LTrim( Str( aPane[ 3 ] ) ) + "," + LTrim( Str( aPane[ 4 ] ) ) + " "
   NEXT

   RETURN RTrim( cText )
