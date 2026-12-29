// Errors of work areas: no table, unknown aliases and fields, bad and
// duplicate aliases, missing files and tables open twice

FIELD NOFIELD

PROCEDURE Main()
   LOCAL bDefault := ErrorBlock( {| e | Report( e ) } )

   // Functions without a table: the error can be defaulted
   ? DbGoTop(), DbSkip(), DbAppend(), RecNo(), Eof(), Bof(), Deleted(), Found(), FCount()
   ? Len( DbStruct() ), "[" + Alias() + "]", LUpdate(), Header(), RecSize()

   // Missing file and bad arguments
   ? DbUseArea( .T., , "nothere" ), NetErr(), Used(), Select()
   ? Try( {|| DbUseArea( .T., "NODRIVER", "nothere" ) } )
   ? Try( {|| DbUseArea( .T. ) } )

   DbCreate( "ok", { { "F", "C", 2, 0 } } )
   ? Try( {|| DbCreate( "bad", { { "F", "X", 2, 0 } } ) } ), File( "bad.dbf" )
   ? Try( {|| DbCreate( "bad", { { "F", "C" } } ) } )
   ? Try( {|| DbCreate( "bad", "nostruct" ) } )

   // Aliases
   DbCreate( "ok2", { { "F", "C", 2, 0 } } )
   ? DbUseArea( .T., , "ok", "1abc" ), Used()
   USE ok ALIAS first NEW
   ? Alias()
   ? DbUseArea( .T., , "ok2", "first" ), Used()
   ? DbUseArea( .T., , "ok2", "c" ), Used()
   ? DbUseArea( .T., , "ok2", "my alias" ), Used()
   ? DbUseArea( .T., , "ok2", "_ok2  " ), Used(), Alias()
   CLOSE

   // A table open exclusively cannot be opened again
   SELECT first
   ? DbUseArea( .T., , "ok", "second", .T. ), NetErr(), Used()
   ? DbUseArea( .T., , "ok", "third", .F. ), NetErr(), Used()
   SELECT first
   ? Select(), Alias()

   // Unknown alias and field: the error can be retried
   ? Try( {|| nowhere->F } )
   ? Try( {|| first->NOFIELD } )
   ? Try( {|| NOFIELD } )
   ? Try( {|| FIELD->F2 } )
   ? Try( {|| undeclared } )
   ? Try( {|| DbSelectArea( "nowhere" ) } )
   ? Try( {|| ( {} )->F } )
   ? Select(), Alias()

   // The default error handler sets NetErr()
   ErrorBlock( bDefault )
   USE ok SHARED NEW
   ? NetErr(), Used()
   CLOSE ALL
RETURN

STATIC FUNCTION Try( bBlock )
   LOCAL xResult := "broken"
   BEGIN SEQUENCE
      xResult := Eval( bBlock )
   END SEQUENCE
RETURN xResult

STATIC FUNCTION Report( e )
   ? "Error", e:subSystem, e:genCode, e:subCode, e:operation, e:description, ;
     e:osCode, e:fileName, e:canDefault, e:canRetry, e:canSubstitute, ProcName( 2 )
   IF e:canDefault
      RETURN .F.
   ENDIF
   Break( e )
RETURN NIL
