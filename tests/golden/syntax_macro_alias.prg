// Macros in an alias and in a field name.

#include "dbstruct.ch"
PROCEDURE Main()
 MEMVAR cA, cF, x, n
 PRIVATE cA := "tst", cF := "nam", x := "e", n
 dbCreate( "tst", { { "NAME", "C", 5, 0 } } )
 USE tst
 dbAppend()
 &cA->name := "abc"
 ? &cA->name, tst->&cF.e, (cA)->&cF.&x
 cF := "name"
 tst->&cF := "def"
 ? tst->&cF, (cA)->&cF, &cA->&cF, FIELD->&cF, &(cA)->name, tst->&("na"+"me"), (Select())->&cF
 &cA->&cF := "ghi"
 ? name, &cA->( RecNo() ), M->&("cA")
 (cA)->&cF := "jkl"
 ? tst->name
 REPLACE &cF WITH "mno"
 ? tst->name
 n := "2"
 M->&("cF") := "zz"
 ? cF
RETURN
