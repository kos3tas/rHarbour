// rharbour-test: exit 1
// String functions of M6 according to xHarbour (strtran.c, stuff.c, rat.c, is.c,
// empty.c).

PROCEDURE Main()

   ? StrTran("a.b.c", "."), StrTran("a.b.c", ".", "--"), StrTran("aaaa", "a", "b", 2, 2)
   ? "[" + StrTran("abc", "b", "y", 0) + "]", StrTran("abc", "x", "y"), StrTran("abab", "ab", "X", 2)
   ? Stuff("ABCDEF", 2, 3, "xyz"), Stuff("ABCDEF", 3, 0, "++"), Stuff("ABC", 10, 1, "x"), "[" + Stuff("ABC", 1, 3, "") + "]"
   ? RAt("a", "banana"), RAt("an", "banana", 4), RAt("x", "banana"), RAt("", "banana"), RAt("a", "banana", 0, 3)
   ? IsDigit("7x"), IsDigit("x7"), IsDigit(""), IsAlpha("a1"), IsAlpha("1a")
   ? IsUpper("Ab"), IsUpper("ab"), IsLower("ab"), IsLower(5), IsAlNum("_"), IsSpace(Chr(9))
   ? Empty(""), Empty("  " + Chr(9)), Empty("a"), Empty(0), Empty(0.0), Empty(1)
   ? Empty(NIL), Empty(.F.), Empty(.T.), Empty({}), Empty({1}), Empty({|| NIL })
   ? StrTran(1, "a")

   RETURN
