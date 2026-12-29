// SIx encryption: USE … PASSWORD (as hbsix.ch expands it), Sx_SetPass(),
// DbInfo( DBI_PASSWORD ), Sx_DbfEncrypt(), Sx_Encrypt().
#include "dbinfo.ch"
REQUEST DBFCDX

PROCEDURE Main()
   LOCAL i, h, c, cKey
   rddSetDefault( "DBFCDX" )
   FErase( "sx_cr.dbf" ) ; FErase( "sx_cr.cdx" ) ; FErase( "sx_pl.dbf" )

   // A new table with a pending password is encrypted.
   ? "pending", Sx_SetPass( "secret", 1, ), rddInfo( RDDI_PENDINGPASSWORD, NIL, "DBFCDX" )
   ? "pending set", Sx_SetPass( "secret", 1, )
   dbCreate( "sx_cr", { { "NAME", "C", 12, 0 }, { "NUM", "N", 5, 0 } } )
   ? "pending used", rddInfo( RDDI_PENDINGPASSWORD, NIL, "DBFCDX" )
   Sx_SetPass( "secret", 1, )
   USE sx_cr EXCLUSIVE NEW
   ? "encrypted", dbInfo( DBI_ISENCRYPTED ), Len( Sx_SetPass( 1, "" ) )
   FOR i := 1 TO 5
      dbAppend()
      FIELD->NAME := "Name" + Str( i, 1 )
      FIELD->NUM := i * 11
   NEXT
   dbGoto( 3 )
   dbDelete()
   INDEX ON NAME TAG NAME DESCENDING
   dbGoTop()
   ? "order", FIELD->NAME, FIELD->NUM, Deleted()
   dbGoto( 3 )
   ? "deleted", FIELD->NAME, Deleted()
   CLOSE

   // The file holds no plain text; the header is 0x06, records E and D.
   h := FOpen( "sx_cr.dbf" )
   c := Space( 2000 )
   FRead( h, @c, 2000 )
   FClose( h )
   ? "header", hb_NumToHex( Asc( c ), 2 ), "Name" $ c
   ? "flags", SubStr( c, Bin2W( SubStr( c, 9, 2 ) ) + 1, 1 ), ;
      SubStr( c, Bin2W( SubStr( c, 9, 2 ) ) + 2 * Bin2W( SubStr( c, 11, 2 ) ) + 1, 1 )

   // Without the password the data cannot be read.
   USE sx_cr EXCLUSIVE NEW
   dbGoto( 1 )
   ? "no password", dbInfo( DBI_ISENCRYPTED ), FIELD->NAME == "Name1"
   ? "set password", dbInfo( DBI_PASSWORD, "secret" ) == NIL, FIELD->NAME
   CLOSE

   // A wrong password gives other data.
   Sx_SetPass( "other", 1, )
   USE sx_cr EXCLUSIVE NEW
   ? "wrong", FIELD->NAME == "Name1"
   CLOSE

   // The default password of the driver.
   ? "default", rddInfo( RDDI_PASSWORD, "secret", "DBFCDX" )
   USE sx_cr SHARED NEW
   ? "default used", FIELD->NAME, FIELD->NUM, ordKeyCount()
   ? "decrypt shared", dbInfo( DBI_DECRYPT ), dbInfo( DBI_ISENCRYPTED )
   CLOSE
   ? "default off", rddInfo( RDDI_PASSWORD, "", "DBFCDX" ), rddInfo( RDDI_PASSWORD, NIL, "DBFCDX" ) == ""

   // Decrypt the whole table, then encrypt it again with another password.
   Sx_SetPass( "secret", 1, )
   USE sx_cr EXCLUSIVE NEW
   ? "decrypt", Sx_DbfDecrypt(), dbInfo( DBI_ISENCRYPTED )
   CLOSE
   USE sx_cr EXCLUSIVE NEW
   dbGoto( 2 )
   ? "plain", FIELD->NAME, FIELD->NUM, dbInfo( DBI_ISENCRYPTED )
   ? "encrypt", Sx_DbfEncrypt( "next" ), dbInfo( DBI_ISENCRYPTED ), FIELD->NAME
   CLOSE
   USE sx_cr EXCLUSIVE NEW
   Sx_SetPass( "next" )
   dbGoto( 4 )
   ? "new password", FIELD->NAME, FIELD->NUM
   cKey := dbInfo( DBI_PASSWORD )
   ? "key", hb_StrToHex( cKey ), hb_StrToHex( Sx_Encrypt( "next" + Replicate( Chr( 0 ), 4 ), "next" ) ) == hb_StrToHex( cKey )
   c := Sx_Encrypt( "Hello world" )
   ? "area key", c == Sx_Encrypt( "Hello world", cKey ), Sx_Decrypt( c )
   CLOSE

   // Strings.
   c := Sx_Encrypt( "Hello world", "phrase" )
   ? "string", hb_StrToHex( c ), Sx_Decrypt( c, "phrase" )
   ? "empty", Sx_Encrypt( "", "phrase" ) == "", Sx_Encrypt( "abc" ), Sx_Encrypt( 12, "x" ), Sx_Encrypt()

   // A table with memo fields cannot be encrypted.
   FErase( "sx_pl.dbf" ) ; FErase( "sx_pl.fpt" )
   Sx_SetPass( "secret", 1, )
   dbCreate( "sx_pl", { { "NAME", "C", 10, 0 }, { "NOTE", "M", 10, 0 } } )
   USE sx_pl EXCLUSIVE NEW
   ? "memo", dbInfo( DBI_ISENCRYPTED ), Sx_DbfEncrypt( "x" ), dbInfo( DBI_PASSWORD, "x" )
   CLOSE
   FErase( "sx_cr.dbf" ) ; FErase( "sx_cr.cdx" ) ; FErase( "sx_pl.dbf" ) ; FErase( "sx_pl.fpt" )
   ?
   RETURN
