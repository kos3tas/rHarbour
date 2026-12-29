// Field types of DBF tables and conversion errors

PROCEDURE Main()
   LOCAL aStruct, i, oErr

   ? DbCreate( "types", { { "C1", "C", 5, 0 }, ;
                          { "N1", "N", 6, 2 }, ;
                          { "F1", "F", 8, 3 }, ;
                          { "L1", "L", 1, 0 }, ;
                          { "D1", "D", 8, 0 }, ;
                          { "D3", "D", 3, 0 }, ;
                          { "I2", "I", 2, 0 }, ;
                          { "I4", "I", 4, 0 }, ;
                          { "I8", "I", 8, 0 }, ;
                          { "ID", "I", 4, 2 }, ;
                          { "Y1", "Y", 0, 0 }, ;
                          { "B1", "B", 8, 3 }, ;
                          { "T4", "T", 4, 0 }, ;
                          { "T8", "T", 8, 0 }, ;
                          { "TS", "@", 8, 0 }, ;
                          { "S2", "2", 0, 0 } }, , .T., "TY" )
   ? Alias(), RecCount(), Header(), RecSize()
   aStruct := DbStruct()
   FOR i := 1 TO Len( aStruct )
      ?? " " + aStruct[ i, 1 ] + ":" + aStruct[ i, 2 ] + LTrim( Str( aStruct[ i, 3 ] ) ) + "." + LTrim( Str( aStruct[ i, 4 ] ) )
   NEXT

   APPEND BLANK
   ? C1, N1, F1, L1, DToS( D1 ), DToS( D3 ), I2, I4, I8, ID, Y1, B1
   ? ValType( T4 ), ValType( T8 ), ValType( TS ), Empty( T8 ), S2
   REPLACE C1 WITH "abcdefgh", N1 WITH -12.345, F1 WITH 3.14159, L1 WITH .T.
   REPLACE D1 WITH SToD( "20261216" ), D3 WITH SToD( "20000229" )
   REPLACE I2 WITH -300, I4 WITH 100000, I8 WITH 12345678901, ID WITH 12.345
   REPLACE Y1 WITH 19.99, B1 WITH 1 / 3, S2 WITH 32767
   REPLACE T4 WITH {^ 2026/12/16 10:20:30 }, T8 WITH {^ 2026/12/16 10:20:30 }
   ? C1, N1, F1, L1, DToS( D1 ), DToS( D3 ), I2, I4, I8, ID, Y1, B1, S2
   ? TToS( T4 ), TToS( T8 ), Year( TS ) > 2000
   REPLACE D1 WITH {^ 2001/02/03 04:05:06 }, T8 WITH SToD( "19991231" )
   ? DToS( D1 ), TToS( T8 )
   GO 1
   ? Str( N1 ), Str( F1 ), Str( I2 ), Str( ID ), Str( B1 ), Len( Str( Y1 ) )

   // Wrong types and widths
   ErrorBlock( {| e | Report( e ) } )
   REPLACE N1 WITH 12345.6
   ? N1
   REPLACE C1 WITH 5
   REPLACE L1 WITH "T"
   REPLACE I2 WITH 40000
   REPLACE D1 WITH 1
   ? FieldPut( 2, "x" )
   ? C1, L1, I2, DToS( D1 )
   CLOSE

   // Reopened from the file
   USE types ALIAS t2
   ? Alias(), FieldType( 11 ), FieldLen( 11 ), FieldDec( 11 ), FieldType( 16 ), FieldLen( 16 )
   ? C1, N1, I8, Y1, TToS( T8 ), Year( TS ) >= 2026
   CLOSE
RETURN

STATIC FUNCTION Report( e )
   ? "Error", e:subSystem, e:genCode, e:subCode, e:operation, e:description, e:canDefault, e:canRetry
RETURN .F.
