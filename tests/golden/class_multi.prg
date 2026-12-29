// Classes: several parents, SHARED/own CLASSVAR, SETGET, ON ERROR, DELEGATE, MESSAGE IN, errors of unknown messages.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL o := Child():New(), b, e
   ? o:a, o:b, o:c, o:Who(), o:Base1:Who(), o:Two()
   ? Base1():nShared, Child():nShared, Base1():nOwn, Child():nOwn
   o:nShared := 7
   o:nOwn := 8
   ? Base1():nShared, Child():nShared, Base1():nOwn, Child():nOwn
   ? o:Anything( 1, 2 ), o:Other
   ? o:Get, o:Get := 3, o:Get, o:x
   b := o:Blk()
   ? Eval( b, 10 )
   ? Wrapper():New():Two()
   ? Wrapper():New():Who()
   o:Proc()
   ? o:x
   e := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      Base1():New():_Zzz( 1 )
   RECOVER USING e
      ? e:SubCode, e:GenCode, e:Description, e:Operation, ValType( e:Args )
   END SEQUENCE
   BEGIN SEQUENCE
      Base1():New():Zzz()
   RECOVER USING e
      ? e:SubCode, e:GenCode, e:Description, e:Operation
   END SEQUENCE
   RETURN

CLASS Base1
   DATA a INIT "a1"
   CLASSDATA nShared INIT 1
   CLASSVAR nOwn INIT 2
   METHOD New() INLINE Self
   METHOD Who() INLINE "base1"
ENDCLASS

CLASS Base2
   DATA b INIT "b2"
   METHOD Who() INLINE "base2"
   METHOD Two() INLINE "two"
ENDCLASS

CLASS Child INHERIT Base1, Base2
   DATA c INIT "c"
   DATA x INIT 0
   METHOD Both() INLINE ::Base1:Who() + "+" + ::Base2:Who()
   METHOD Blk()
   METHOD Get SETGET
   METHOD Proc()
   ON ERROR Catch()
ENDCLASS

METHOD Blk() CLASS Child
RETURN {| n | n + ::x + Len( ::c ) }

METHOD Get( v ) CLASS Child
   IF v != NIL
      ::x := v
   ENDIF
RETURN ::x * 10

METHOD Proc() CLASS Child
   ::x := 99
RETURN

METHOD Catch() CLASS Child
RETURN __GetMessage() + Str( PCount() )

CLASS Wrapper
   DATA aItems INIT { 1, 2, 3 }
   METHOD New() CONSTRUCTOR
   MESSAGE Two IN oInner
   DELEGATE Who TO oInner
   DATA oInner
ENDCLASS

METHOD New() CLASS Wrapper
   ::oInner := Base2():New()
RETURN Self
