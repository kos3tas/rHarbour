#include "dbinfo.ch"
REQUEST DBFCDX

PROCEDURE Main()
   LOCAL i, a, c
   rddSetDefault( "DBFCDX" )
   FErase( "sx_t.dbf" ) ; FErase( "sx_t.cdx" ) ; FErase( "sx_c.cdx" )
   dbCreate( "sx_t", { { "NAME", "C", 10, 0 }, { "NUM", "N", 5, 0 } } )
   USE sx_t SHARED NEW
   FOR i := 1 TO 12
      dbAppend()
      FIELD->NAME := { "Adam", "Bara", "Cyril", "Dana", "Emil", "Filip" }[ ( i - 1 ) % 6 + 1 ] + Str( i, 1 )
      FIELD->NUM := 100 - i
   NEXT
   dbUnlock()
   INDEX ON NAME TAG NAME
   INDEX ON NUM TAG NUM
   INDEX ON NAME TAG CUST CUSTOM
   ? "tags", Sx_TagCount(), Sx_TagCount( 1 ), Sx_IndexCount(), Len( Sx_Tags() ), Sx_Tags()[ 1 ]
   ordSetFocus( 1 )
   ? "tagorder", Sx_TagOrder( "NUM" ), Sx_TagNo( "NUM" ), Sx_TagOrder( 2, 1 ), Sx_TagOrder( 2, 0 )
   ? "keycount", Sx_KeyCount(), Sx_KeyCount( 3 ), Sx_KeyCount( "NUM" ), Sx_KeyCount( 3, 1 )
   dbGoTop()
   dbSkip( 3 )
   ? "keyno", Sx_KeyNo(), Sx_KeyData(), Sx_KeyNo( "NUM" ), Sx_KeyData( "NUM" )
   ? "keyadd", Sx_KeyAdd( 3, 1, "Zed" ), Sx_KeyAdd( "CUST",, PadR( "Ann", 10 ) ), Sx_KeyCount( 3 )
   dbGoto( 5 )
   ? "keyadd cur", Sx_KeyAdd( 3 ), Sx_KeyCount( "CUST" ), Sx_KeyDrop( 3 ), Sx_KeyCount( "CUST" )
   ? "keydrop", Sx_KeyDrop( 3, 1, "Zed" ), Sx_KeyCount( 3 )
   ? "keygoto", Sx_KeyGoto( "NAME",, 4 ), RecNo(), Sx_KeyGoto( "NAME",, 0 ), RecNo()
   ? "keyskip", Sx_KeySkip(), RecNo(), Sx_KeySkip( 100 ), Eof()
   ordSetFocus( "NAME" )
   ? "wild", Sx_WildSeek( "C*" ), AllTrim( NAME ), Sx_WildSeek( "C*", .T. ), AllTrim( NAME ), Sx_WildSeek( "C*", .T. ), RecNo()
   ? "wild ?", Sx_WildSeek( "?ana*" ), AllTrim( NAME ), Sx_WildSeek( "" ), RecNo()
   ? "seeklast", Sx_SeekLast( "Bara" ), AllTrim( NAME ), Sx_SeekLast( "Bz", .T. ), AllTrim( NAME )
   ? "findrec", Sx_FindRec( 7 ), RecNo(), Sx_FindRec( 99 ), Eof()
   ? "tagunique", Sx_TagUnique(), "descend", Sx_Descend(), ordDescend()
   Sx_Descend()
   ? "indextype", Sx_IndexType(), Sx_IndexType( "sx_t" ), Sx_I_TagName(), "[" + Sx_I_IndexName() + "]"
   ? "scope", Sx_SetScope( 0, "B" ), Sx_SetScope( 1, "D" ), Sx_KeyCount(), dbOrderInfo( DBOI_SCOPETOP ), dbOrderInfo( DBOI_SCOPEBOTTOM )
   Sx_ClrScope()
   ? "clrscope", Sx_KeyCount(), Sx_Thermometer(), Sx_Thermometer( "CUST" ), Sx_Thermometer( "XX" )
   ? "shared", Sx_IsShared(), Sx_IsFLocked(), Sx_IsReadOnly(), Lower( Right( Sx_TableName(), 8 ) )
   ? "rlock", Sx_RLock( 2 ), Sx_RLock( { 3, 4 } )[ 2 ], Len( Sx_GetLocks() ), Sx_GetLocks()[ 1 ]
   ? "islocked", Sx_IsLocked( 5 ), Len( Sx_GetLocks() ), Sx_IsLocked( 3 ), Len( Sx_GetLocks() )
   Sx_Unlock( 2 )
   ? "unlock", Len( Sx_GetLocks() )
   Sx_Unlock()
   ? "unlock all", Len( Sx_GetLocks() )
   dbGoto( 6 )
   dbRLock()
   c := FIELD->NAME
   FIELD->NAME := "Changed"
   ? "rollback", Sx_Rollback(), FIELD->NAME == c
   dbCommit()
   dbUnlock()
   ? "after", FIELD->NAME == c
   a := { "", "abc", Replicate( "rHarbour ", 50 ), 12 }
   c := Sx_Compress( a )
   ? "compress", ValType( c ), Len( c[ 1 ] ), Len( c[ 2 ] ), Len( c[ 3 ] ) < 100, c[ 4 ]
   ? "decompress", Sx_Decompress( c )[ 3 ] == a[ 3 ], Sx_Decompress( c[ 2 ] ), Sx_Decompress( "ab" ), Sx_Decompress( 5 )
   ? "stored", Len( Sx_Compress( "x" ) ), Asc( Sx_Compress( "x" ) )
   hb_MemoWrit( "sx_f.txt", Replicate( "abcdefgh", 500 ) )
   ? "fcompress", Sx_FCompress( "sx_f.txt", "sx_f.cmp" ), FileSize( "sx_f.cmp" ) < 200, ;
      Sx_FDecompress( "sx_f.cmp", "sx_f.out" ), MemoRead( "sx_f.out" ) == MemoRead( "sx_f.txt" ), ;
      Sx_FCompress( "sx_none.txt", "sx_n.cmp" ), Sx_FCompress( "", "x" )
   ? "sxchar", sxChar( 6, 12 ), sxChar( , .T. ), sxChar( 4, SToD( "20240102" ) ), "[" + sxChar() + "]"
   ? "sxnum", sxNum( "12.5" ), sxNum( .T. ), sxNum( SToD( "19000102" ) ), sxNum()
   ? "sxdate", DToS( sxDate( 2 ) ), Empty( sxDate() ), "sxlog", sxLog( "Y" ), sxLog( "x" ), sxLog( 2 )
   ? "killtag", Sx_KillTag( "CUST" ), Sx_TagCount()
   CLOSE
   USE sx_t NEW
   INDEX ON NUM TAG N2 TO sx_c
   ? "bags", Sx_IndexCount(), Sx_TagCount(), Lower( Right( Sx_IndexName(), 8 ) )
   ? "killbag", Sx_KillTag( .T., "sx_c" ), File( "sx_c.cdx" ), Sx_IndexCount()
   ? "version", Sx_Version(), DToS( Sx_Version( 1 ) ), Sx_Version( 2 )
   CLOSE
   // Sx_SetTag() compares the order with the result of ordSetFocus() in
   // xHarbour, which is a name: an error there. rHarbour compares numbers.
   USE sx_t NEW
   ? "settag", Sx_SetTag( "NAME" ), IndexOrd(), Sx_SetTag( 2 ), IndexOrd(), Sx_SetTag( "XX" ), IndexOrd()
   ? "settag bag", Sx_SetTag( 1, 1 ), IndexOrd(), Sx_SetTag( "" ), IndexOrd()
   CLOSE
RETURN
