// rharbour-test: exit 1
// String functions according to xHarbour (substr.c, trim.c, at.c, padr.c ...).

PROCEDURE Main()

   LOCAL s := "Hello, World"

   ? SubStr(s, 8), SubStr(s, 1, 5), SubStr(s, -5), SubStr(s, -5, 2)
   ? SubStr(s, 0, 2), SubStr(s, 99), SubStr(s, 3, -3), "[" + SubStr(s, 5, 0) + "]"
   ? Left(s, 5), Right(s, 5), Left(s, -1) + "|", Right(s, 99)
   ? "[" + Trim("  ab  ") + "]", "[" + LTrim("  ab  ") + "]", "[" + AllTrim("  ab  ") + "]"
   ? "[" + RTrim("ab" + Chr(9) + " ", .T.) + "]", Len(RTrim("ab" + Chr(9) + " "))
   ? "[" + Space(3) + "]", Replicate("ab", 3), "[" + Replicate("x", 0) + "]"
   ? Chr(65), Chr(256 + 66), Asc("ABC"), Asc("")
   ? At("o", s), At("o", s, 6), At("xyz", s), At("", s), At("l", s, 1, 3)
   ? "[" + PadR("ab", 5) + "]", "[" + PadL("ab", 5, "*") + "]", "[" + PadC("ab", 6, "-") + "]"
   ? "[" + PadR(42, 5) + "]", "[" + PadL(3.5, 6) + "]", "[" + PadR("abcdef", 3) + "]", "[" + PadR(.T., 3) + "]"
   ? Upper("abc") + Lower("DEF")
   ? SubStr(1, 2)

   RETURN
