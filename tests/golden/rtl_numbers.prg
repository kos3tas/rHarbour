// rharbour-test: exit 1
// Numeric functions of M6 according to xHarbour (abs.c, round.c, minmax.c, mod.c,
// math.c, strzero.c, val.c).

PROCEDURE Main()

   ? Abs(-5), Abs(5), Abs(-2.75), Abs(0)
   ? Int(7.9), Int(-7.9), Int(12), Int(2.9999999999999996)
   ? Round(2.5, 0), Round(-2.5, 0), Round(1.005, 2), Round(1234.5678, 2), Round(1234, -2), Round(17, 0)
   ? Max(3, 7), Min(3, 7), Max(2.5, 2), Min(1.25, 3), Max(.T., .F.), Min(.T., .F.)
   ? Mod(7, 3), Mod(-7, 3), Mod(7, -3), Mod(7.5, 2)
   ? Sqrt(16), Sqrt(2), Sqrt(-1), Exp(0), Exp(1), Log(1), Log(Exp(2))
   ? StrZero(42, 5), StrZero(-42, 6), StrZero(3.14159, 8, 3), StrZero(7)
   ? Val("123"), Val("  12.50"), Val("-5"), Val("abc"), Val("12a.34"), Val("1.5e3")
   ? Val("123") + 1, Val("12.5") * 2, Len(Str(Val("12345678901")))
   ? Mod(5, 0)
   ? Max("a", 1)

   RETURN
