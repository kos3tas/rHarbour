// SAVE TO / RESTORE FROM (.mem files byte for byte as xHarbour writes
// them), RELEASE, RELEASE ALL LIKE/EXCEPT, CLEAR MEMORY, __MVPublic(),
// __MVPrivate(). Output of xHarbour.
MEMVAR a, bb, cLong, d, l, pub1, x1, x2, y1

PROCEDURE Main()
   PRIVATE a := "text", bb := 12.5, cLong := 42, d := SToD( "20241231" ), l := .T.
   PUBLIC pub1 := "p"
   SET DATE ANSI
   SET CENTURY ON
   SAVE TO test
   SAVE ALL LIKE b* TO test2
   SAVE ALL EXCEPT c* TO test3
   ? Dump( "test.mem" )
   ? Dump( "test2.mem" )
   ? Dump( "test3.mem" )
   RELEASE a
   ? a
   CLEAR MEMORY
   ? Type( "bb" ), Type( "pub1" )
   ? Inner()
   ? Type( "bb" )
   RESTORE FROM test ADDITIVE
   ? a, bb, cLong, d, l, pub1
   ? Str( bb ), Len( Str( cLong ) ), Str( cLong )
   __MVPublic( { "X1", "X2" } )
   ? __MVScope( "X1" ), __MVGet( "X2" )
   __MVPrivate( "Y1" )
   ? __MVScope( "Y1" ), y1
   RELEASE ALL LIKE c*
   ? cLong, bb
   RELEASE ALL EXCEPT b*
   ? a, bb
   RELEASE ALL
   ? a, bb
RETURN

FUNCTION Inner()
   RESTORE FROM test
   ? __MVScope( "BB" ), bb
RETURN __MVExist( "BB" )

STATIC FUNCTION Dump( cFile )
   LOCAL c := hb_MemoRead( cFile ), i, cOut := ""
   FOR i := 1 TO Len( c )
      cOut += NumToHex( Asc( SubStr( c, i, 1 ) ), 2 )
   NEXT
RETURN cOut
