#include "inkey.ch"

PROCEDURE Main()
   LOCAL cName := "Petr      ", nNum := 123.45, dDat := SToD( "20241231" ), lOk := .T.
   LOCAL nInt := 42, cCode := "AB12", nNeg := -7.5, o, nBig := 1234567.89
   SET DATE TO GERMAN

   o := GetNew( 1, 1, {| x | iif( x == NIL, cName, cName := x ) }, "cName" )
   Show( "new C", o )
   o:SetFocus()
   Show( "focus C", o )
   o:Insert( "X" ) ; Show( "ins X", o )
   o:OverStrike( "y" ) ; Show( "ovr y", o )
   o:End() ; Show( "end", o )
   o:Home() ; Show( "home", o )
   o:Right() ; o:Right() ; Show( "right2", o )
   o:Delete() ; Show( "del", o )
   o:BackSpace() ; Show( "bs", o )
   o:DelEnd() ; Show( "delend", o )
   o:Undo() ; Show( "undo", o )
   o:WordRight() ; Show( "wordright", o )
   o:Assign() ; ? "cName=[" + cName + "]"
   o:KillFocus() ; Show( "kill", o )

   o := GetNew( 2, 1, {| x | iif( x == NIL, nNum, nNum := x ) }, "nNum", "999.99" )
   o:SetFocus() ; Show( "focus N", o )
   o:Insert( "5" ) ; Show( "N 5", o )
   o:Insert( "6" ) ; Show( "N 6", o )
   o:Insert( "." ) ; Show( "N .", o )
   o:Insert( "7" ) ; Show( "N 7", o )
   ? o:UnTransform()
   o:Assign() ; ? nNum
   o:KillFocus() ; Show( "kill N", o )

   o := GetNew( 3, 1, {| x | iif( x == NIL, nInt, nInt := x ) }, "nInt" )
   o:SetFocus() ; Show( "focus Nnopic", o )
   o:OverStrike( "-" ) ; o:OverStrike( "3" ) ; Show( "N -3", o )
   ? o:UnTransform()
   o:KillFocus() ; ? nInt

   o := GetNew( 4, 1, {| x | iif( x == NIL, dDat, dDat := x ) }, "dDat" )
   o:SetFocus() ; Show( "focus D", o )
   o:OverStrike( "0" ) ; o:OverStrike( "1" ) ; Show( "D 01", o )
   ? o:BadDate, o:UnTransform()
   o:OverStrike( "9" ) ; o:OverStrike( "9" ) ; Show( "D 99", o ) ; ? o:BadDate
   o:KillFocus() ; ? dDat

   o := GetNew( 5, 1, {| x | iif( x == NIL, lOk, lOk := x ) }, "lOk", "Y" )
   o:SetFocus() ; Show( "focus L", o )
   o:OverStrike( "n" ) ; Show( "L n", o )
   o:KillFocus() ; ? lOk

   o := GetNew( 6, 1, {| x | iif( x == NIL, cCode, cCode := x ) }, "cCode", "@R !!-99" )
   o:SetFocus() ; Show( "focus R", o )
   o:OverStrike( "x" ) ; o:OverStrike( "y" ) ; o:OverStrike( "3" ) ; Show( "R xy3", o )
   /* Rejected: no Display(), so SetPos() makes the column independent of
      the line end of the system. */
   o:OverStrike( "z" ) ; SetPos( 7, 0 ) ; Show( "R z", o ) ; ? o:Rejected
   o:KillFocus() ; ? cCode

   o := GetNew( 7, 1, {| x | iif( x == NIL, nNeg, nNeg := x ) }, "nNeg", "@E 9,999.99" )
   o:SetFocus() ; Show( "focus E", o )
   o:Insert( "1" ) ; o:Insert( "2" ) ; o:Insert( "3" ) ; o:Insert( "4" ); Show( "E 1234", o )
   o:KillFocus() ; ? nNeg

   o := GetNew( 8, 1, {| x | iif( x == NIL, cName, cName := x ) }, "cName", "@S5 @!" )
   o:SetFocus() ; Show( "focus S5", o )
   o:End() ; Show( "S5 end", o )
   o:KillFocus() ; Show( "S5 kill", o )

   o := GetNew( 9, 1, {| x | iif( x == NIL, nBig, nBig := x ) }, "nBig", "@Z 9,999,999.99" )
   o:SetFocus() ; Show( "focus Z", o )
   o:DelEnd() ; Show( "Z delend", o )
   o:KillFocus() ; Show( "Z kill", o ) ; ? nBig
   ? o:ColorSpec, o:Picture, o:Name, o:Type, o:HitTest( 9, 3 ), o:HitTest( 8, 3 )
   RETURN

STATIC PROCEDURE Show( c, o )
   ? c, "[" + iif( o:Buffer == NIL, "NIL", o:Buffer ) + "]", o:Pos, o:DecPos, o:Changed, o:Clear, o:TypeOut, o:Minus, o:HasFocus, Row(), Col()
   RETURN
