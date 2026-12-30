// A superclass inherited twice: each message once, casts to every superclass,
// and a class function with another name (CLASS … FUNCTION).

#include "hbclass.ch"
proc main()
local o := d4():new()
? o:who(), o:v1, o:v2, o:s1, o:s2
o:v1 := 5; o:s2 := "z"
? o:v1, o:s2, d4():new():s2, o:d1:v1, o:d2:v1
o := MakeE()
? o:className, o:x
return
create class d1
export:
 var v1 init 1
 class var s1 init "s1"
 method who inline "d1"
endclass
create class d2 from d1
export:
 var v2 init 2
 class var s2 init "s2"
 method who inline "d2"
endclass
create class d3 from d1, d2
export:
 method who inline "d3"
endclass
create class d4 from d3, d2
endclass
create class e1 function MakeE
export:
 var x init "x"
endclass
