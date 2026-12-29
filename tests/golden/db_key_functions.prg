// An index key that calls functions on the same record: Deleted(),
// RecNo(). Adding and changing a record must not evaluate them in a circle.

REQUEST DBFCDX, DBFNTX

PROCEDURE Main()

   TryRdd( "DBFNTX" )
   TryRdd( "DBFCDX" )

   RETURN

STATIC PROCEDURE TryRdd( cRdd )

   LOCAL i, cFile := Lower( cRdd )

   ? cRdd
   dbCreate( cFile, { { "CODE", "C", 5, 0 } }, cRdd )
   USE ( cFile ) VIA cRdd NEW EXCLUSIVE ALIAS KEYS
   IF cRdd == "DBFCDX"
      INDEX ON Deleted() TAG ERASED TO ( cFile )
      INDEX ON FIELD->CODE + Str( RecNo(), 4 ) TAG CODE TO ( cFile ) FOR ! Deleted()
   ELSE
      INDEX ON iif( Deleted(), "1", "0" ) + Str( RecNo(), 4 ) TO ( cFile )
   ENDIF
   USE
   USE ( cFile ) VIA cRdd NEW SHARED ALIAS KEYS
   SET INDEX TO ( cFile )

   FOR i := 1 TO 4
      dbAppend()
      KEYS->CODE := Chr( 70 - i )
   NEXT
   dbGoto( 2 )
   RLock()
   dbDelete()
   dbCommit()
   dbUnlock()

   FOR i := 1 TO iif( cRdd == "DBFCDX", 2, 1 )
      dbSetOrder( i )
      ? OrdKey(), OrdKeyCount()
      dbGoTop()
      DO WHILE ! Eof()
         ?? "", LTrim( Str( RecNo() ) ) + iif( Deleted(), "*", "" )
         dbSkip()
      ENDDO
   NEXT
   USE

   RETURN
