// A module of the golden test class_scope: the class Base.

#include "hbclass.ch"
CLASS Base
   DATA pub INIT "pub"
   DATA ro INIT "ro" READONLY
   PROTECTED:
   DATA prot INIT "prot"
   DATA protro INIT "protro" READONLY
   METHOD ProtMeth() INLINE "protmeth"
   HIDDEN:
   DATA hid INIT "hid"
   METHOD HidMeth() INLINE "hidmeth"
   EXPORTED:
   METHOD New() INLINE Self
   METHOD GetAll()
   METHOD CallHid() INLINE ::HidMeth() + ::hid
   METHOD Blk()
   METHOD Other( c ) INLINE c:prot + c:hid
ENDCLASS

METHOD Blk() CLASS Base
RETURN {|| ::hid + ::prot }

METHOD GetAll() CLASS Base
   ::ro := "ro2"
RETURN ::prot + ::hid + ::ro
