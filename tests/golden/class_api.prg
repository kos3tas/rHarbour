// Classes with __ClsNew()/__ClsAddMsg() without hbclass.ch, @Function(), QSelf().

PROCEDURE Main()
   LOCAL h, o, o2
   h := __clsNew( "PT", 2, 3 )
   __clsAddMsg( h, "X", 1, 9, 10 )
   __clsAddMsg( h, "Y", 2, 9, {1,2} )
   __clsAddMsg( h, "SUM", @Pt_Sum(), 0 )
   __clsAddMsg( h, "TWICE", {|Self| Self:Sum() * 2 }, 3 )
   __clsAddMsg( h, "WHERE", @Pt_Where(), 0 )
   o := __clsInst( h )
   o2 := __clsInst( h )
   ? h, ValType(o), o:ClassName(), o:ClassH, o:x, Len(o:y)
   o:x := 5
   AAdd( o:y, 3 )
   ? o:x, o2:x, Len(o:y), Len(o2:y)
   o:y := 7
   ? o:Sum(), o:Twice, o:Where()
   ? __objHasMsg(o, "SUM"), __objHasMsg(o, "NOPE"), __ClassName(h)
   AEval( __ClassSel(h), {|c| QQOut(c, "") } )
   ?
   ? ValType(@Pt_Sum())
RETURN

STATIC FUNCTION Pt_Sum()
   LOCAL Self := QSelf()
RETURN ::x + ::y

STATIC FUNCTION Pt_Where()
RETURN ProcName(0) + " " + ProcName(1) + Eval({|| ProcName(0)})
