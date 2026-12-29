// Colours and helpers of Clipper 5.3; the output is that of Harbour 3.2.
PROCEDURE Main()
   LOCAL c, f, i, o
   FOR EACH c IN { "W/N", "W/N,N/W", "W+/BG,N/W*,,G/B,R/N", "N/W, B/G ,R", "", "W/N,N/W,N/N,N/N,N/W", "GR+/B,,,,W/B,X/Y,1/2" }
      ? "== [" + c + "]"
      FOR EACH f IN { "ApplyDefau", "ButtnDefCo", "CheckDefCo", "ComboDefCo", "ListBDefCo", "MenuDefCol", "RadGrDefCo", "RadItDefCo", "GetClrBack", "GetClrFore", "_GetNumCol" }
         ? f, E( {|| hb_ValToExp( Do( f, c ) ) } )
      NEXT
      FOR i := 0 TO 8
         ? i, GetPairPos( c, i ), GetPairLen( c, i ), "[" + SetClrPair( c, i, "Q/Z" ) + "]"
      NEXT
      ? E( {|| hb_ValToExp( ApplyDefau( c, "A/B", "C/D", "E/F" ) ) } )
   NEXT
   FOR i := -11 TO 1200 STEP 137
      ? i, LenNum( i )
   NEXT
   ? LenNum( 1.5 ), LenNum( 0 ), LenNum( 100 )
   ? IsDefColor(); SetColor( "W+/B" ); ? IsDefColor(); SetColor( "" ); ? IsDefColor()
   ? _IsGraphic(), E( {|| _SetVideoMode() } ), E( {|| _SetVideoMode( 0 ) } )
   ? SetTypeahead( 30 ), SetTypeahead(), Set( 28 )
   FOR i := 0 TO 20
      ? i, E( {|| hb_ValToExp( ReadStats( i ) ) } )
   NEXT
   o := GetNew( 1, 1, {| x | iif( x == NIL, "a", x ) }, "a" )
   ? E( {|| __eInstVar53( o, "ROW", 5, "N", 1001 ) } )
   ? E( {|| __eInstVar53( o, "ROW", "x", "N", 1001 ) } )
   ? E( {|| __eInstVar53( o, "ROW", 5, "N", 1001, {|| .F. } ) } )
   ? E( {|| __eInstVar53( o, "ROW", 5, "N", 1001, {|| .T. } ) } )
   ? E( {|| __eInstVar53( o, "ROW", NIL, "N", 1001 ) } )
   ? E( {|| __eInstVar52( o, "ROW", 5, "N", 1001, 0, 10 ) } )
   ? E( {|| __eInstVar52( o, "ROW", 50, "N", 1001, 0, 10 ) } )
   ? E( {|| __eInstVar52( o, "ROW", "x", "N", 1001, 0, 10 ) } )
   ? E( {|| ShowMsg() } )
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
