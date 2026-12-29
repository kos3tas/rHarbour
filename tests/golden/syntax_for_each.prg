// FOR EACH with several variables, which ends with the shortest collection.

PROCEDURE Main()
 LOCAL a, b, c := { 1, 2, 3 }, d := { "x", "y" }
 FOR EACH a, b IN c, d
   ? a, b, a:__enumIndex(), b:__enumIndex()
 NEXT
 ? a, b
 FOR EACH a, b IN c, d DESCEND
   ? a, b
 NEXT
 FOR EACH a, b IN c, "pq"
   ? a, b
   a := 10
 NEXT
 ? c[ 1 ], c[ 2 ]
RETURN
