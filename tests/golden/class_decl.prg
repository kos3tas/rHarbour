// Classes: CREATE CLASS, sections, ACCESS/ASSIGN with an implementation, InitClass, ProcName in methods, __objSendMsg.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL o := Box():New( 2, 3 )
   ? o:Area, o:nW, o:Scale := 2, o:nW, o:nH
   ? __objSendMsg( o, "AREA" ), __objSendMsg( o, "_NW", 5 ), o:nW
   ? o:Info(), Box():nInstances
   ? ValType( o:Init() )
   o:Show()
   ? o:Me()
   ? __objGetClsName( o ), __ClsGetHandleFromName( "BOX" ) == o:ClassH
   RETURN

CREATE CLASS Box
   EXPORTED:
   VAR nW
   VAR nH
   CLASSVAR nInstances INIT 0
   METHOD New( w, h )
   METHOD Info()
   ACCESS Area
   ASSIGN Scale( n )
   METHOD Show()
   METHOD Me() INLINE ProcName( 0 ) + "|" + ProcName( 1 )
   METHOD InitClass()
END CLASS

METHOD InitClass() CLASS Box
   ? "InitClass", ::ClassName()
RETURN Self

METHOD New( w, h ) CLASS Box
   ::nW := w
   ::nH := h
   ::nInstances++
RETURN Self

METHOD Info() CLASS Box
RETURN ProcName( 0 ) + " " + LTrim( Str( ::nW ) ) + "x" + LTrim( Str( ::nH ) )

ACCESS Area CLASS Box
RETURN ::nW * ::nH

ASSIGN Scale( n ) CLASS Box
   ::nW *= n
   ::nH *= n
RETURN n

METHOD Show() CLASS Box
   ? "Show", ProcName( 0 ), ProcLine( 0 )
RETURN Self
