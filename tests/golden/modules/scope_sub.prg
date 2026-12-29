// A module of the golden test class_scope: the class Sub.

#include "hbclass.ch"
CLASS Sub FROM Base
   DATA protsub INIT "ps" PROTECTED
   DATA roprot INIT "rp" READONLY PROTECTED
   METHOD SubTest()
   METHOD SubSet()
   METHOD SetProtRo()
   METHOD CallInl() INLINE ::prot + "/" + ::hid
   METHOD SubOther( o ) INLINE o:prot
   METHOD SubHid() INLINE ::HidMeth()
   METHOD AEvalTest()
ENDCLASS

METHOD SubTest() CLASS Sub
RETURN ::prot + ::GetAll() + ::ProtMeth()

METHOD SubSet() CLASS Sub
   ::prot := "P2"
   ::ro := "R2"
RETURN ::prot + ::ro

METHOD SetProtRo() CLASS Sub
   ::protro := "x"
RETURN ::protro

METHOD AEvalTest() CLASS Sub
   LOCAL r := ""
   AEval( { 1 }, {|| r += ::prot } )
RETURN r
