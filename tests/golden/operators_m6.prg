// Lists of expressions and ++/-- on strings and dates (hvm.c: hb_vmInc, hb_vmDec).
PROCEDURE Main()
   LOCAL c := "A", d := {^ 2026/12/31 }, n := 1.5, a := { "x" }
   ? ( n := 2, n * 10 ), n
   ? c++, c, --c, c
   ? DToS( d++ ), DToS( d )
   ? n--, n
   a[ 1 ]++
   ? a[ 1 ]
   ? IIf( ( c := "Z", .T. ), c, "no" )
   RETURN
