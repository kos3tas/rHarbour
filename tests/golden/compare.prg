// Comparison of strings (SET EXACT OFF), NIL, numbers and the operator $.

PROCEDURE Main()

   ? "abc" = "ab", "ab" = "abc", "abc" == "ab", "abc" = ""
   ? "abc" != "ab", "ab" < "abc", "b" > "abc"
   ? 1 = 1.0, 2 < 10, 10 <= 10, 3 >= 4
   ? NIL = NIL, NIL == NIL, 1 = NIL
   ? "bc" $ "abcd", "x" $ "abcd", "" $ "abcd"
   ? .T. .AND. .F., .T. .OR. .F., .NOT. .T., ! .F.

   RETURN
