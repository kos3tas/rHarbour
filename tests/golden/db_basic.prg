// Work areas, aliases and field access (DBF without memo fields)

FIELD NAME, AGE IN people

PROCEDURE Main()
   LOCAL aStruct, i, cAlias := "PEOPLE", nArea

   ? DbCreate( "people", { { "NAME", "C", 10, 0 }, ;
                           { "AGE", "N", 3, 0 }, ;
                           { "SALARY", "N", 9, 2 }, ;
                           { "ACTIVE", "L", 1, 0 }, ;
                           { "BORN", "D", 8, 0 } } )
   ? Used(), Select(), Alias()

   USE people
   ? Used(), Select(), Alias(), Dbf(), RddName()
   ? RecCount(), LastRec(), RecNo(), Bof(), Eof(), Found()
   ? FCount(), Header(), RecSize()
   ? FieldName( 1 ), FieldName( 5 ), "[" + FieldName( 6 ) + "]", FieldPos( "salary" ), FieldPos( " Age " ), FieldPos( "NONE" )

   aStruct := DbStruct()
   FOR i := 1 TO Len( aStruct )
      ? aStruct[ i, 1 ], aStruct[ i, 2 ], aStruct[ i, 3 ], aStruct[ i, 4 ]
   NEXT

   // A new record is blank
   APPEND BLANK
   ? RecNo(), RecCount(), Bof(), Eof()
   ? "[" + NAME + "]", AGE, FieldGet( 3 ), FieldGet( 4 ), FieldGet( 5 ), Empty( FieldGet( 5 ) )

   // Assignment forms
   REPLACE NAME WITH "Alice", AGE WITH 31
   FIELD->SALARY := 1234.5
   people->ACTIVE := .T.
   FieldPut( 5, SToD( "19950102" ) )
   ? NAME, AGE, SALARY, ACTIVE, DToS( BORN )

   APPEND BLANK
   _FIELD->NAME := "Bob"
   ( cAlias )->AGE := 42
   ( 1 )->SALARY := 99.999
   ? FieldPut( 4, .F. ), FieldPut( 9, 1 ), FieldPut( 1 ), FieldGet( 0 ), FieldGet( 9 )
   AGE++
   people->AGE += 10
   ? RecNo(), NAME, AGE, SALARY, ACTIVE

   APPEND BLANK
   REPLACE NAME WITH "Carol is a long name", AGE WITH 7
   ? "[" + NAME + "]", Len( NAME )

   // Reading
   GO TOP
   DO WHILE ! Eof()
      ? RecNo(), people->NAME, ( "people" )->AGE, people->( RecNo() ), FIELD->SALARY
      SKIP
   ENDDO
   ? RecNo(), Eof(), Bof(), "[" + NAME + "]", AGE, SALARY, ACTIVE, DToS( BORN )

   // An undeclared name reads the field first; assignment makes a memvar
   GO 2
   ? SALARY
   SALARY := "memvar"
   ? SALARY, M->SALARY, FIELD->SALARY
   USE
   ? Used(), Alias(), SALARY

   // Several areas
   USE people NEW
   nArea := Select()
   ? nArea, Alias()
   GO BOTTOM
   SELECT 5
   ? Select(), Used(), Alias(), Alias( nArea ), Alias( 9 )
   ? people->NAME, people->( RecNo() ), ( nArea )->( RecNo() )
   ? Select( "people" ), Select( "nothere" ), Select( "B" ), Select( "M" )
   SELECT people
   ? Select()
   SELECT 0
   ? Select()
   DbSelectArea( "PEOPLE" )
   ? Select(), people->( Select() )
   CLOSE people
   ? Used(), Select()
   CLOSE ALL
   ? Select()
RETURN
