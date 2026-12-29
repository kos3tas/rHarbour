// Abbreviations of keywords as in Clipper: at least four letters of the
// beginning of a keyword (PROC, PRIVAT, ENDI, RETU …). A variable with a name
// like an abbreviation stays a variable when an assignment follows it.

PROC Main()

   LOCA i, n := 0
   STAT s_n := 10
   MEMV m_x
   PRIVAT m_x := "private"
   PUBL m_y

   m_y := "public"
   IF n == 0
      ?? "if "
   ELSEI n == 1
      ?? "elseif "
   ELSE
      ?? "else "
   ENDI

   DO WHIL n < 3
      n++
   ENDD
   ?? n

   FOR i := 1 TO 2
      DO CASE
      CASE i == 1
         ? "case"
      OTHE
         ? "otherwise"
      ENDC
   NEXT

   BEGI SEQU
      Break( "broken" )
   RECO USIN n
      ? "recover", n
   END

   ? m_x, m_y, s_n, Twice( 4 ), Para( 1, 2 )

   RETU

STAT FUNC Twice( a )
   LOCAL Retur := a
   Retur += a
RETU Retur

FUNC Para()
   PARA p1, p2
RETU p1 + p2
