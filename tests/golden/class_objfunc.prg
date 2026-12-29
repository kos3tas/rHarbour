#include "hbclass.ch"
#include "hboo.ch"

CLASS Pt
   DATA x INIT 1
   DATA y INIT 2
   CLASSDATA nCnt INIT 0
   PROTECTED:
   DATA hid INIT "h"
   EXPORTED:
   METHOD Sum
   METHOD Zero INLINE ::x := 0, ::y := 0
ENDCLASS

METHOD Sum() CLASS Pt
   RETURN ::x + ::y

PROCEDURE Main()
   LOCAL o := Pt():New(), a, o2
   ? Len( o )
   Show( __objGetMsgList( o ) )
   Show( __objGetMsgList( o, .F. ) )
   Show( __objGetMsgList( o, .T., HB_MSGLISTCLASS ) )
   Show( __objGetMsgList( o, .T., HB_MSGLISTPURE ) )
   Show( __objGetMsgList( o, .T., HB_MSGLISTALL, HB_OO_CLSTP_PROTECTED ) )
   Show( __objGetMethodList( o ) )
   a := __objGetValueList( o )
   AEval( a, {| e | QOut( e[1], e[2] ) } )
   a := __objGetValueList( o, { "X" } )
   ? Len( a )
   __objSetValueList( o, { { "X", 10 }, { "Y", 20 } } )
   ? o:x, o:y, o:Sum()
   __objAddData( o, "z" )
   ? __objHasData( o, "Z" ), Len( o )
   o:z := 5
   ? o:z
   o2 := Pt():New()
   ? o2:z, Len( o2 )
   __objAddInline( o, "Twice", {| Self | ::x * 2 } )
   ? o:Twice()
   __objAddMethod( o, "Ext", @Ext() )
   ? o:Ext( 3 )
   __objModInline( o, "Twice", {| Self | ::x * 3 } )
   ? o:Twice()
   __objModMethod( o, "Ext", @Ext2() )
   ? o:Ext( 3 )
   __objAddAccessAssign( o, "acc", {| Self, v | iif( v == NIL, "get", "set" ) } )
   ? o:acc, o:_acc( 1 )
   __objDelMethod( o, "Ext" )
   ? __objHasMsg( o, "Ext" ), __objHasMethod( o, "Twice" )
   __objDelInline( o, "Twice" )
   ? __objHasMsg( o, "Twice" )
   __objSetMethod( o, "Sum", {| Self | -1 } )
   ? o:Sum()
   __objSetMethod( o, "NewOne", {| Self, n | n + 1 } )
   ? o:NewOne( 41 )
   Show( __objGetMethodList( o ) )
   ? __objDerivedFrom( o, "HBOBJECT" ), __objDerivedFrom( o, "XX" )
   ? __SetClassScope(), __SetClassScope( .F. ), __SetClassScope( .T. )
   RETURN

STATIC FUNCTION Ext( n )
   LOCAL Self := QSelf()
   RETURN ::x * n

STATIC FUNCTION Ext2( n )
   LOCAL Self := QSelf()
   RETURN ::x * n * 100

STATIC PROCEDURE Show( a )
   LOCAL c := ""
   AEval( a, {| e | c += e + " " } )
   ? Len( a ), c
   RETURN
