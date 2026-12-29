// Classes: handle, object as an array (Len, o[n]), ClassSel with HBObject, @Function(), __objHasData/Method.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL o := Pt():New(1,2), a
   ? o:ClassH, __ClassName(o:ClassH), Len(o), o[1], o[2]
   a := __ClassSel(o:ClassH)
   ? Len(a)
   AEval(a, {|x| QQOut(x, "")})
   ?
   ? ValType(@Pt_New()), ValType(HBObject())
   ? HBObject():ClassName(), Len(HBObject())
   ? o:IsDerivedFrom("HBOBJECT"), __objHasData(o,"X"), __objHasMethod(o,"SUM")
   RETURN

CLASS Pt
   DATA x INIT 0
   DATA y
   METHOD New( a, b ) CONSTRUCTOR
ENDCLASS

METHOD New( a, b ) CLASS Pt
   ::x := a
   ::y := b
RETURN Self
STATIC FUNCTION Pt_Sum()
RETURN NIL
