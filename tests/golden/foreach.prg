// rharbour-test: exit 1
// FOR EACH according to xHarbour (harbour.sly ForEach; hvm.c HB_P_FOREACH,
// HB_P_ENUMERATE, HB_P_ENDENUMERATE, HB_P_ENUMINDEX).

PROCEDURE Main()
   LOCAL a := { 1, 2, 3 }, v, c, h := { "b" => 2, "a" => 1 }, n := 0, x
   FOR EACH v IN a
      ?? HB_EnumIndex(), v, ""
      v *= 10
   NEXT
   ? a[1], a[2], a[3], v, HB_EnumIndex()
   FOR EACH c IN "abc"
      ?? c
   NEXT
   FOR EACH v IN h
      ? v
   NEXT
   FOR EACH v IN a
      IF v == 20
         LOOP
      ENDIF
      IF v == 30
         EXIT
      ENDIF
      n++
      FOR EACH c IN { "x", "y" }
         ?? HB_EnumIndex()
      NEXT
      ?? HB_EnumIndex()
   NEXT
   ? n, v, F( { 5, 6, 7 } ), HB_EnumIndex()
   FOR EACH v IN {}
      ? "never"
   NEXT
   x := { 1, 2 }
   FOR EACH v IN x
      x[ HB_EnumIndex() ] := 99
   NEXT
   ? x[1], x[2]
   FOR EACH v IN 5
   NEXT
   RETURN

FUNCTION F( a )
   LOCAL v
   FOR EACH v IN a
      IF v == 6
         RETURN v
      ENDIF
   NEXT
   RETURN 0
