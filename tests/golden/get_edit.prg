MEMVAR mVar

PROCEDURE Main()
   LOCAL o, c := "hello world ", n := 0, d := SToD( "20240315" ), a := { 1, { "ab", 5.5 } }
   LOCAL nX := -12.5, nP := 3, cPw := "abc   "
   PRIVATE mVar := "memvar    "
   SET DATE TO BRITISH

   o := GetNew( 1, 2, {| x | iif( x == NIL, c, c := x ) }, "c", "@K" )
   o:SetFocus() ; Show( "K", o )
   o:Right() ; o:Insert( "Z" ) ; Show( "K ins", o )
   o:Home() ; o:Insert( "Q" ) ; Show( "K home ins", o )
   o:WordRight() ; Show( "wr", o ) ; o:WordRight() ; Show( "wr2", o )
   o:WordLeft() ; Show( "wl", o )
   o:DelWordRight() ; Show( "dwr", o )
   o:End() ; o:DelWordLeft() ; Show( "dwl", o )
   /* Without a Display() the column would follow the line end of the
      system (LF on Unix, CR LF on Windows). */
   o:Reset() ; SetPos( 2, 0 ) ; Show( "reset", o )
   o:KillFocus()

   o := GetNew( 2, 2, {| x | iif( x == NIL, n, n := x ) }, "n", "@X 9999.99" )
   o:SetFocus() ; Show( "X", o )
   o:Insert( "-" ) ; Show( "X -", o )
   o:Insert( "5" ) ; Show( "X 5", o )
   ? o:UnTransform()
   o:ExitState := 5
   o:KillFocus() ; Show( "X kill", o ) ; ? n

   o := GetNew( 3, 2, {| x | iif( x == NIL, nX, nX := x ) }, "nX", "@( 9999.99" )
   o:SetFocus() ; Show( "(", o )
   o:Home() ; o:BackSpace() ; Show( "( bs", o )
   o:OverStrike( "1" ) ; Show( "( 1", o )
   o:KillFocus() ; ? nX

   o := GetNew( 4, 2, {| x | iif( x == NIL, nP, nP := x ) }, "nP", "$$$$.99" )
   o:SetFocus() ; Show( "$", o )
   o:OverStrike( "7" ) ; Show( "$ 7", o )
   o:ToDecPos() ; Show( "$ todec", o )
   o:OverStrike( "2" ) ; Show( "$ 2", o )
   o:KillFocus() ; ? nP

   o := GetNew( 5, 2, {| x | iif( x == NIL, cPw, cPw := x ) }, "cPw", "@P" )
   o:SetFocus() ; Show( "P", o )
   o:OverStrike( "x" ) ; Show( "P x", o )
   o:KillFocus() ; ? cPw

   o := GetNew( 6, 2, {| x | iif( x == NIL, d, d := x ) }, "d", "@E" )
   o:SetFocus() ; Show( "DE", o )
   o:OverStrike( "2" ) ; Show( "DE 2", o )
   o:KillFocus() ; ? d

   o := GetNew( 7, 2, {| x | iif( x == NIL, a, a := x ) }, "a", "@!" )
   o:SubScript := { 2, 1 }
   ? o:VarGet()
   o:SetFocus() ; Show( "sub", o )
   o:OverStrike( "q" ) ; Show( "sub q", o )
   o:KillFocus() ; ? a[ 2 ][ 1 ]

   o := GetNew( 8, 2, , "mVar", "@A" )
   ? ValType( o:Block ), o:VarGet()
   o:SetFocus() ; o:OverStrike( "1" ) ; Show( "A 1", o ) ; o:OverStrike( "z" ) ; Show( "A z", o )
   o:KillFocus() ; ? mVar
   ? ValType( MemVarBlock( "nothere" ) ), ValType( GetNew( 1, 1, , "nothere" ):Block )

   SET DELIMITERS ON
   o := GetNew( 9, 5, {| x | iif( x == NIL, c, c := x ) }, "c", "@S4" )
   o:Caption := "&Name"
   o:Display() ; ? Row(), Col()
   o:SetFocus() ; Show( "delim", o )
   o:ColorDisp( "GR+/B,W+/R" ) ; ? o:ColorSpec
   o:KillFocus()
   SET DELIMITERS OFF
   SET INTENSITY OFF
   o := GetNew( 10, 2, {| x | iif( x == NIL, c, c := x ) }, "c" )
   ? o:ColorSpec
   SET INTENSITY ON
   o:VarPut( "changed!" ) ; ? c, o:Original, o:Type
   o:Picture := "@!" ; ? o:Picture
   o:UpdateBuffer() ; ? o:Buffer
   o:SetFocus() ; o:VarPut( "zz" ) ; o:UpdateBuffer() ; Show( "upd", o )
   o:Undo() ; Show( "undo", o ) ; ? c
   RETURN

STATIC PROCEDURE Show( c, o )
   ? c, "[" + iif( o:Buffer == NIL, "NIL", o:Buffer ) + "]", o:Pos, o:DecPos, o:Changed, o:Clear, o:TypeOut, o:Minus, o:Rejected, o:BadDate, Row(), Col()
   RETURN
