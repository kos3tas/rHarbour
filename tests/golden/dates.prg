// rharbour-test: exit 1
// Dates according to xHarbour (dateshb.c, datec.c, hbdate.c, set.c; hvm.c for
// arithmetic and comparison).

PROCEDURE Main()

   LOCAL d := {^ 2026/12/15 }, e := {^ 0/0/0 }, x

   ? d, ValType(d), DToS(d), DToC(d), "[" + DToS(e) + "]", "[" + DToC(e) + "]", Empty(e), Empty(d)
   ? Year(d), Month(d), Day(d), DoW(d), CMonth(d), CDoW(d), "[" + CDoW(e) + "]", DoW(e)
   ? d + 20, d - 15, 1 + d, d - {^ 2026/01/01 }, d - 0.5, ValType(d - d)
   ? d > {^ 2026/12/14 }, d = {^ 2026/12/15 }, d == d + 0, d <> e, d < e, e = CToD("")
   ? SToD("20240229"), SToD("20230229"), SToD("2024022912"), SToD()
   ? CToD("02/29/24"), DToS(CToD("12/31/99")), CToD("1/2/3"), CToD("13/01/26")
   SET EPOCH TO 1950
   ? DToS(CToD("12/31/49")), DToS(CToD("12/31/50")), Set(_SET_EPOCH)
   SET CENTURY ON
   ? d, Set(_SET_DATEFORMAT)
   SET DATE GERMAN
   ? d, CToD("24.12.2026"), Set(_SET_DATEFORMAT)
   SET CENTURY OFF
   ? d, Set(_SET_DATEFORMAT)
   SET DATE ANSI
   ? d
   SET DATE FORMAT TO "yyyy-mm-dd"
   ? d, __SetCentury(), CToD("2026-03-05")
   SET DATE TO BRITISH
   ? d, Max(d, d + 1), Min(d, d + 1)
   FOR x := {^ 2026/12/30 } TO {^ 2027/01/02 }
      ?? "", Day(x)
   NEXT
   x := { d + 2, d, d + 1 }
   ASort(x)
   ? x[1], x[2], x[3], AScan(x, d + 1)
   ? ValType(Date()), Len(Time()), ValType(Seconds())
   ? Year("x")

   RETURN
