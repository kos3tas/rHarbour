// rharbour-test: exit 1
// Arrays: literals, indexes, assignment to elements and array functions.

PROCEDURE Main()

   LOCAL a := { 10, 20, 30 }, b, m, i

   ? Len(a), a[1], a[-1], ValType(a)
   a[2] := "x"
   a[3] += 5
   ? a[2], a[3]
   a[1]++
   ? a[1]

   b := a
   b[1] := "shared"
   ? a[1]

   m := Array(2, 3)
   m[2, 3] := "m23"
   m[1][1] := 1
   ? Len(m), Len(m[1]), m[2][3], m[1, 1], m[1, 2]

   AAdd(a, { "nested" })
   ? Len(a), a[4][1], ATail(a)[1]

   b := AClone(a)
   b[4][1] := "copy"
   ? a[4][1], b[4][1], a == a, a == b

   ASize(a, 2)
   ? Len(a)
   AIns(a, 1, "first", .T.)
   ? Len(a), a[1], a[2]
   ADel(a, 1, .T.)
   ? Len(a), a[1]
   AFill(a, 0)
   ? a[1], a[2]

   ? "abc"[2], "abc"[-1]
   ? {}, Len({}), Len({ , })

   FOR i := 1 TO 3
      AAdd(m, i * i)
   NEXT
   ? m[5]

   ? a[3]

   RETURN
