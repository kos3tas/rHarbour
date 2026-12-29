// #uncommand and #untranslate remove rules.

#command FOO <x> => ? "foo", <x>
#xcommand BAR <x> => ? "bar", <x>
#xcommand BAR <x> WITH <y> => ? "barwith", <x>, <y>
#translate TRA( <x> ) => ( <x> + 1 )
#xtranslate TX( <x> ) => ( <x> + 2 )
PROCEDURE Main()
 FOO 1
 BAR 1
 BAR 1 WITH 2
 ? TRA( 1 ), TX( 1 )
#xuncommand BAR <x> WITH <y>
 BAR 3
#uncommand FOO
#xuntranslate TX( <x> )
#untranslate TRA
 ? TRA( 1 ), TX( 1 )
RETURN
STATIC FUNCTION TRA( x )
RETURN "f" 
STATIC FUNCTION TX( x )
RETURN "g"
