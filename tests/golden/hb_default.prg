// hb_Default() and hb_DefaultValue() of Harbour: a value of another type
// is replaced, numbers of any kind and memos count as one type.
PROCEDURE Main()
   LOCAL a, b := 5, c := "x", d := 1.5

   hb_Default( @a, 10 )
   hb_Default( @b, 10 )
   hb_Default( @c, 10 )
   hb_Default( @d, 10 )
   ? a, b, c, d
   hb_Default( @a )
   ? a
   ? hb_DefaultValue( NIL, "def" ), hb_DefaultValue( "abc", "def" ), ;
     hb_DefaultValue( 1, "def" ), hb_DefaultValue( 2, 3.5 )
   RETURN
