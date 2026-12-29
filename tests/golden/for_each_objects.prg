// FOR EACH over objects: OPERATOR "FOR EACH" of xHarbour, the methods
// __enumStart(), __enumSkip() and __enumStop() of Harbour, DESCEND.
#include "hbclass.ch"
#include "common.ch"
#include "hboo.ch"

CREATE CLASS Counter
   VAR nTo
   METHOD New( nTo ) INLINE ::nTo := nTo, Self
   METHOD Each( nStep, nIndex ) OPERATOR "FOR EACH"
END CLASS

METHOD Each( nStep, nIndex ) CLASS Counter

   SWITCH nStep
   CASE FOREACH_BEGIN
      ?? "<"
      EXIT
   CASE FOREACH_ENUMERATE
      IF nIndex > ::nTo
         BREAK
      ENDIF
      RETURN nIndex * 10
   CASE FOREACH_END
      ?? " >"
      EXIT
   END

   RETURN Self

CREATE CLASS Wrapper
   VAR aItems
   METHOD New( aItems ) INLINE ::aItems := aItems, Self
   METHOD Each( nStep ) OPERATOR "FOR EACH"
END CLASS

METHOD Each( nStep ) CLASS Wrapper
   HB_SYMBOL_UNUSED( nStep )
   RETURN ::aItems

CREATE CLASS Range
   VAR nFrom
   VAR nTo
   VAR nNow
   METHOD New( nFrom, nTo ) INLINE ::nFrom := nFrom, ::nTo := nTo, Self
   METHOD __enumStart( enum, lDescend )
   METHOD __enumSkip( enum, lDescend )
   METHOD __enumStop()
END CLASS

METHOD __enumStart( enum, lDescend ) CLASS Range

   ?? "("
   ::nNow := iif( lDescend, ::nTo, ::nFrom )
   ( @enum ):__enumBase( Self )
   ( @enum ):__enumValue( ::nNow )

   RETURN ::nFrom <= ::nTo

METHOD __enumSkip( enum, lDescend ) CLASS Range

   ::nNow += iif( lDescend, -1, 1 )
   ( @enum ):__enumValue( ::nNow )

   RETURN ::nNow >= ::nFrom .AND. ::nNow <= ::nTo

METHOD __enumStop() CLASS Range

   ?? " )"

   RETURN NIL

PROCEDURE Main()

   LOCAL x, y, aList := { "a", "b", "c" }

   ? "operator"
   FOR EACH x IN Counter():New( 3 )
      ?? x, HB_EnumIndex()
   NEXT
   ? ValType( x )
   ? "nested, EXIT"
   FOR EACH x IN Counter():New( 2 )
      FOR EACH y IN Counter():New( 5 )
         ?? x + y
         IF y == 20
            EXIT
         ENDIF
      NEXT
   NEXT
   ? "wrapper"
   FOR EACH x IN Wrapper():New( aList )
      ?? " " + x
      x := Upper( x )
   NEXT
   ? aList[ 1 ], aList[ 2 ], aList[ 3 ]

   ? "methods"
   FOR EACH x IN Range():New( 4, 6 )
      ?? x, x:__enumIndex()
   NEXT
   ? "descend"
   FOR EACH x IN Range():New( 4, 6 ) DESCEND
      ?? x
   NEXT
   ? "empty"
   FOR EACH x IN Range():New( 4, 1 )
      ?? x
   NEXT
   ? "array"
   FOR EACH x IN aList DESCEND
      ?? " " + x, x:__enumIndex()
   NEXT
   ? "string"
   FOR EACH x IN "xyz" DESCEND
      ?? x
   NEXT
   ? "none"
   FOR EACH x IN {} DESCEND
      ?? "?"
   NEXT

   RETURN
