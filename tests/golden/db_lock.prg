// Record, file and append locks between two shared areas of one table:
// the locks are file locks of the operating system, held per open file.
#include "dbinfo.ch"
PROCEDURE Main()
   LOCAL o, x
   dbCreate( "lk", { { "ID", "N", 5, 0 }, { "NOTES", "M", 10, 0 } }, "DBFCDX" )
   USE lk VIA "DBFCDX" SHARED ALIAS t1 NEW
   ? DbInfo( DBI_SHARED ), DbInfo( DBI_LOCKSCHEME ), DbInfo( DBI_LOCKOFFSET ), DbInfo( DBI_ISREADONLY )
   APPEND BLANK
   REPLACE id WITH 1, notes WITH "first"
   APPEND BLANK
   REPLACE id WITH 2, notes WITH "second"
   ? RecNo(), DbRLockList()[ 1 ], DbInfo( DBI_LOCKCOUNT )
   USE lk VIA "DBFCDX" SHARED ALIAS t2 NEW
   ? LastRec(), t1->( LastRec() )
   GO 2
   ? "b rlock 2", RLock(), "b rlock 1", DbRLock( 1 ), DbRLockList()[ 1 ]
   ? "b flock", FLock()
   SELECT t1
   DbUnlock()
   ? "a flock", FLock(), DbInfo( DBI_ISFLOCK )
   SELECT t2
   ? "b rlock 1 while a flock", DbRLock( 1 )
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      GO 1
      REPLACE id WITH 9
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:Operation
   END SEQUENCE
   BEGIN SEQUENCE
      APPEND BLANK
      ? "appended?", RecNo()
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:CanDefault
   END SEQUENCE
   ErrorBlock( o )
   ? "append default", NetErr()
   APPEND BLANK
   ? NetErr(), RecNo(), LastRec()
   SELECT t1
   DbUnlock()
   SELECT t2
   APPEND BLANK
   ? NetErr(), RecNo(), LastRec(), t1->( LastRec() )
   REPLACE id WITH 3, notes WITH "third from b"
   DbUnlock()
   SELECT t1
   GO 3
   ? id, notes
   GO 1
   ? RLock(), notes
   REPLACE notes WITH Replicate( "z", 200 )
   DbCommit()
   SELECT t2
   GO 1
   ? Len( notes )
   ? Set( _SET_DBFLOCKSCHEME ), RddInfo( RDDI_LOCKSCHEME, , "DBFNTX" ), RddInfo( RDDI_LOCKSCHEME, , "DBFCDX" )
   CLOSE ALL
   SET DBFLOCKSCHEME TO 5
   USE lk VIA "DBFCDX" SHARED
   ? DbInfo( DBI_LOCKSCHEME ), DbInfo( DBI_LOCKOFFSET ), RLock()
   CLOSE
   SET DBFLOCKSCHEME TO
   USE lk VIA "DBFNTX" SHARED
   ? DbInfo( DBI_LOCKSCHEME ), DbInfo( DBI_LOCKOFFSET ), RLock(), DbRLockList()[ 1 ]
   ? DbInfo( DBI_LOCKSCHEME, 99 ), DbInfo( DBI_LOCKSCHEME, 2 ), DbInfo( DBI_LOCKSCHEME )
   CLOSE
RETURN
