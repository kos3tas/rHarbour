/*
 * rtabcmd.prg - rTab: the commands written as a text, for the command line
 * on the screen and for scripts run without it.
 *
 * hCtx, how a command runs:
 *    "out"       block that writes a line
 *    "batch"     .T. in a script without a screen: nobody can answer
 *    "progress"  block with the number of records passed, or NIL
 *    "quit"      .T. after QUIT
 *    "depth"     how many scripts are open
 */

#include "dbstruct.ch"
#include "dbinfo.ch"
#include "error.ch"
#include "directry.ch"
#include "dbu.ch"

/* What the parts of a command take: all to the next word, one item, nothing. */
#define TAKE_REST   -1
#define TAKE_ONE     1
#define TAKE_NONE    0

#define SCOPE_WORDS  { "FOR", TAKE_REST }, { "WHILE", TAKE_REST }, { "NEXT", TAKE_ONE }, { "RECORD", TAKE_ONE }, ;
                     { "ALL", TAKE_NONE }, { "REST", TAKE_NONE }

/* ------------------------------------------------------------------ */
/* Texts of the commands                                               */
/* ------------------------------------------------------------------ */

/* Raises an error with a text for the user. */
PROCEDURE CmdFail( cText )

   LOCAL oError := ErrorNew()

   oError:SubSystem := "RTAB"
   oError:SubCode := 1
   oError:Severity := 2
   oError:Description := cText
   Throw( oError )

   RETURN

/* The text of an error on one line, for the output of the commands. */
FUNCTION CmdErrorText( oError )

   IF DbuText( oError:SubSystem ) == "RTAB"
      RETURN oError:Description
   ENDIF

   RETURN StrTran( ErrorText( oError ), ";", " " )

/* Marks which characters of a text are outside of quotes and brackets:
   a text of the same length with spaces in place of the others. */
STATIC FUNCTION Bare( cText )

   LOCAL cOut := "", n, c, cEnd := "", nDepth := 0, cLast := ""

   FOR n := 1 TO Len( cText )
      c := SubStr( cText, n, 1 )
      IF ! cEnd == ""
         IF c == cEnd
            cEnd := ""
            cLast := "x"
         ENDIF
         cOut += Chr( 1 )
         LOOP
      ENDIF
      IF c == '"' .OR. c == "'" .OR. ( c == "[" .AND. ! ( IsWord( cLast ) .OR. ( ! cLast == "" .AND. cLast $ ")]}" ) ) )
         cEnd := iif( c == "[", "]", c )
         cOut += Chr( 1 )
         LOOP
      ENDIF
      IF c $ ")]}"
         nDepth := Max( 0, nDepth - 1 )
         cOut += Chr( 1 )
      ELSEIF c $ "([{"
         nDepth++
         cOut += Chr( 1 )
      ELSE
         cOut += iif( nDepth > 0, Chr( 1 ), c )
      ENDIF
      IF ! c == " "
         cLast := c
      ENDIF
   NEXT

   RETURN cOut

STATIC FUNCTION IsWord( c )

   RETURN Len( c ) == 1 .AND. ( IsAlpha( c ) .OR. IsDigit( c ) .OR. c == "_" )

/* The words outside of quotes and brackets: { { word, from, to } }. The
   parts of paths and names with an alias are no words. */
STATIC FUNCTION Words( cText )

   LOCAL cBare := Bare( cText ), aOut := {}, n := 1, nFrom, cLast

   DO WHILE n <= Len( cBare )
      IF IsWord( SubStr( cBare, n, 1 ) )
         nFrom := n
         DO WHILE n <= Len( cBare ) .AND. IsWord( SubStr( cBare, n, 1 ) )
            n++
         ENDDO
         cLast := iif( nFrom == 1, " ", SubStr( cBare, nFrom - 1, 1 ) )
         IF ! cLast $ "\/.:->&*?" .AND. ! ( ! SubStr( cBare, n, 1 ) == "" .AND. SubStr( cBare, n, 1 ) $ "\:." ) .AND. ! SubStr( cBare, n, 2 ) == "->"
            AAdd( aOut, { Upper( SubStr( cText, nFrom, n - nFrom ) ), nFrom, n - 1 } )
         ENDIF
      ELSE
         n++
      ENDIF
   ENDDO

   RETURN aOut

/* Cuts a command into its parts. aSpec: { { word, what it takes } }.
   Returns a hash: word => text (.T. for a word that takes nothing), "" is
   the text before the first word. */
FUNCTION CmdParts( cText, aSpec )

   LOCAL hOut := { "" => "" }, aWord, n, nFrom := 1, cNow := "", nTake := TAKE_REST, nEnd, cPiece

   FOR EACH aWord IN Words( cText )
      n := AScan( aSpec, {| a | a[ 1 ] == aWord[ 1 ] } )
      IF n == 0 .OR. aWord[ 2 ] < nFrom
         LOOP
      ENDIF
      TakePart( hOut, cNow, SubStr( cText, nFrom, aWord[ 2 ] - nFrom ) )
      IF hb_HHasKey( hOut, aWord[ 1 ] )
         CmdFail( "The word " + aWord[ 1 ] + " is in the command twice." )
      ENDIF
      cNow := aWord[ 1 ]
      nTake := aSpec[ n ][ 2 ]
      nFrom := aWord[ 3 ] + 1
      IF nTake == TAKE_NONE
         hOut[ cNow ] := .T.
         cNow := ""
      ELSEIF nTake == TAKE_ONE
         DO WHILE SubStr( cText, nFrom, 1 ) == " "
            nFrom++
         ENDDO
         cPiece := Bare( SubStr( cText, nFrom ) )
         nEnd := At( " ", cPiece + " " )
         hOut[ cNow ] := SubStr( cText, nFrom, nEnd - 1 )
         nFrom += nEnd - 1
         cNow := ""
      ELSE
         hOut[ cNow ] := ""
      ENDIF
   NEXT
   TakePart( hOut, cNow, SubStr( cText, nFrom ) )
   FOR EACH aWord IN aSpec
      IF ! aWord[ 2 ] == TAKE_NONE .AND. hb_HHasKey( hOut, aWord[ 1 ] ) .AND. hOut[ aWord[ 1 ] ] == ""
         CmdFail( "After the word " + aWord[ 1 ] + " something is missing." )
      ENDIF
   NEXT

   RETURN hOut

STATIC PROCEDURE TakePart( hOut, cWord, cText )

   cText := AllTrim( cText )
   IF ! cText == ""
      hOut[ cWord ] := iif( hOut[ cWord ] == "", cText, hOut[ cWord ] + " " + cText )
   ENDIF

   RETURN

/* The items of a list with commas. */
FUNCTION CmdList( cText )

   LOCAL aOut := {}, cBare := Bare( cText ), nAt, nFrom := 1

   IF AllTrim( cText ) == ""
      RETURN aOut
   ENDIF
   DO WHILE ( nAt := At( ",", SubStr( cBare, nFrom ) ) ) > 0
      AAdd( aOut, AllTrim( SubStr( cText, nFrom, nAt - 1 ) ) )
      nFrom += nAt
   ENDDO
   AAdd( aOut, AllTrim( SubStr( cText, nFrom ) ) )

   RETURN aOut

/* Takes the comment away: a line that starts with *, or all after && or
   after // with a space before it. */
FUNCTION CmdBare( cLine )

   LOCAL cBare, nAt

   cLine := AllTrim( StrTran( cLine, Chr( 9 ), " " ) )
   IF Left( cLine, 1 ) == "*" .OR. Left( cLine, 2 ) == "//"
      RETURN ""
   ENDIF
   cBare := Bare( cLine )
   IF ( nAt := At( "&&", cBare ) ) > 0
      cLine := Left( cLine, nAt - 1 )
      cBare := Left( cBare, nAt - 1 )
   ENDIF
   IF ( nAt := At( " //", cBare ) ) > 0
      cLine := Left( cLine, nAt - 1 )
   ENDIF

   RETURN AllTrim( cLine )

/* .T. for a word or its beginning of four letters or more. */
STATIC FUNCTION Is( cWord, cWhole )

   RETURN cWord == cWhole .OR. ( Len( cWord ) >= 4 .AND. cWord == Left( cWhole, Len( cWord ) ) )

/* The name of a file: as it is, in quotes, or an expression in brackets. */
STATIC FUNCTION FileArg( cText, cExt )

   LOCAL cFirst

   cText := AllTrim( cText )
   cFirst := Left( cText, 1 )
   IF cFirst == "("
      cText := Eval( Block( cText, "C" ) )
   ELSEIF Len( cText ) > 1 .AND. ( cFirst == '"' .OR. cFirst == "'" ) .AND. Right( cText, 1 ) == cFirst
      cText := SubStr( cText, 2, Len( cText ) - 2 )
   ENDIF
   cText := AllTrim( cText )
   IF cText == ""
      CmdFail( "A file name is missing." )
   ENDIF
   IF cExt != NIL .AND. DbuExt( cText ) == ""
      cText += cExt
   ENDIF

   RETURN cText

/* A block of an expression. cTypes: the types its value may have. */
STATIC FUNCTION Block( cExpr, cTypes )

   LOCAL bExpr := &( "{||" + cExpr + "}" ), cType

   IF cTypes != NIL
      cType := ValType( Eval( bExpr ) )
      IF ! cType $ cTypes
         CmdFail( iif( cTypes == "L", "The condition does not have a logical value: ", "The expression has another type than it should: " ) + cExpr )
      ENDIF
   ENDIF

   RETURN bExpr

STATIC FUNCTION NumberArg( cText )

   RETURN Int( Eval( Block( cText, "N" ) ) )

STATIC FUNCTION Num( nValue )

   RETURN LTrim( Str( nValue ) )

/* ------------------------------------------------------------------ */
/* Running                                                             */
/* ------------------------------------------------------------------ */

/* Runs one command. An error goes to the caller. */
PROCEDURE CmdRun( cLine, hCtx )

   LOCAL cWord, cRest, n := 1, hTab := Table(), cNext

   cLine := CmdBare( cLine )
   IF cLine == ""
      RETURN
   ENDIF
   IF hTab != NIL
      dbSelectArea( hTab[ "alias" ] )
   ENDIF
   IF Left( cLine, 1 ) == "?"
      Print( LTrim( SubStr( cLine, 2 ) ), hCtx )
      RETURN
   ENDIF
   DO WHILE n <= Len( cLine ) .AND. IsWord( SubStr( cLine, n, 1 ) )
      n++
   ENDDO
   cWord := Upper( Left( cLine, n - 1 ) )
   cRest := AllTrim( SubStr( cLine, n ) )
   IF cWord == ""
      CmdFail( "This command is not understood: " + Left( cLine, 40 ) + "  (HELP shows the commands)" )
   ENDIF
   IF Left( cRest, 2 ) == ":=" .OR. ( Left( cRest, 1 ) == "=" .AND. ! Left( cRest, 2 ) == "==" )
      Assign( cWord, AllTrim( SubStr( cRest, iif( Left( cRest, 1 ) == ":", 3, 2 ) ) ) )
      RETURN
   ENDIF

   DO CASE
   CASE cWord == "USE"
      CmdUse( cRest )
   CASE Is( cWord, "SELECT" )
      CmdSelect( cRest )
   CASE Is( cWord, "CLOSE" )
      CmdClose( cRest )
   CASE cWord == "VIEW"
      CmdView( cRest, hCtx )
   CASE cWord == "CD"
      IF DirChange( FileArg( cRest ) ) != 0
         CmdFail( "Cannot go to the folder: " + FileArg( cRest ) )
      ENDIF
   CASE Is( cWord, "CREATE" )
      CmdCreate( cRest, hCtx )
   CASE cWord == "DO"
      CmdDo( cRest, hCtx )
   CASE Is( cWord, "ASSERT" )
      CmdAssert( cRest )
   CASE cWord == "HELP"
      AEval( CmdHelp(), {| c | Eval( hCtx[ "out" ], c ) } )
   CASE cWord == "QUIT" .OR. cWord == "EXIT"
      hCtx[ "quit" ] := .T.
   CASE cWord == "SET"
      n := At( " ", cRest + " " )
      cNext := Upper( Left( cRest, n - 1 ) )
      CmdSet( cNext, AllTrim( SubStr( cRest, n ) ) )
   OTHERWISE
      IF ! OnTable( cWord, cRest, hCtx, hTab )
         CmdFail( "The command " + cWord + " is not known. HELP shows the commands." )
      ENDIF
   ENDCASE

   RETURN

/* The commands that need a table; .F. for an unknown one. */
STATIC FUNCTION OnTable( cWord, cRest, hCtx, hTab )

   LOCAL bRun

   DO CASE
   CASE cWord == "GO" .OR. cWord == "GOTO"
      bRun := {|| CmdGo( cRest ) }
   CASE cWord == "SKIP"
      bRun := {|| dbSkip( iif( cRest == "", 1, NumberArg( cRest ) ) ) }
   CASE cWord == "SEEK"
      bRun := {|| CmdSeek( cRest, hCtx ) }
   CASE Is( cWord, "LOCATE" )
      bRun := {|| CmdLocate( cRest, hCtx, hTab ) }
   CASE Is( cWord, "CONTINUE" )
      bRun := {|| CmdContinue( hCtx, hTab ) }
   CASE Is( cWord, "REPLACE" )
      bRun := {|| CmdReplace( cRest, hCtx, hTab ) }
   CASE Is( cWord, "APPEND" )
      bRun := {|| CmdAppend( cRest, hCtx, hTab ) }
   CASE Is( cWord, "DELETE" ) .OR. Is( cWord, "RECALL" )
      bRun := {|| CmdDelete( cRest, hCtx, hTab, Is( cWord, "DELETE" ) ) }
   CASE cWord == "PACK" .OR. cWord == "ZAP"
      bRun := {|| CmdPack( cWord == "ZAP", hCtx, hTab ) }
   CASE Is( cWord, "REINDEX" )
      bRun := {|| CmdReindex( hTab, hCtx ) }
   CASE Is( cWord, "INDEX" )
      bRun := {|| CmdIndex( cRest, hTab, hCtx ) }
   CASE Is( cWord, "COUNT" )
      bRun := {|| CmdCount( cRest, hCtx ) }
   CASE cWord == "SUM" .OR. Is( cWord, "AVERAGE" )
      bRun := {|| CmdSum( cRest, hCtx, cWord == "SUM" ) }
   CASE cWord == "LIST" .OR. Is( cWord, "DISPLAY" )
      bRun := {|| CmdListing( cRest, hCtx, hTab, cWord == "LIST" ) }
   CASE cWord == "COPY"
      bRun := {|| CmdCopy( cRest, hCtx, hTab ) }
   CASE Is( cWord, "PRINT" )
      bRun := {|| CmdPrint( cRest, hCtx, hTab ) }
   CASE cWord == "SORT"
      bRun := {|| CmdSort( cRest, hCtx, hTab ) }
   CASE Is( cWord, "CONVERT" )
      bRun := {|| CmdConvert( cRest, hTab ) }
   CASE Is( cWord, "DUPLICATES" )
      bRun := {|| CmdDuplicates( cRest, hCtx, hTab ) }
   CASE Is( cWord, "FREQUENCY" )
      bRun := {|| CmdFrequency( cRest, hCtx ) }
   CASE Is( cWord, "STATISTICS" )
      bRun := {|| CmdStatistics( cRest, hCtx ) }
   CASE cWord == "UNDO" .OR. cWord == "REDO"
      bRun := {|| CmdUndo( cRest, hCtx, hTab, cWord == "REDO" ) }
   OTHERWISE
      RETURN .F.
   ENDCASE
   IF hTab == NIL
      CmdFail( "No table is open. USE name opens one." )
   ENDIF
   Eval( bRun )

   RETURN .T.

STATIC PROCEDURE Say( hCtx, cText )

   Eval( hCtx[ "out" ], cText )

   RETURN

STATIC PROCEDURE Print( cRest, hCtx )

   LOCAL cOut := "", cItem

   FOR EACH cItem IN CmdList( cRest )
      cOut += iif( HB_EnumIndex() == 1, "", " " ) + DbuText( Eval( Block( cItem ) ) )
   NEXT
   Say( hCtx, cOut )

   RETURN

/* name = value: a variable that lasts to the end of the program. */
STATIC PROCEDURE Assign( cName, cExpr )

   IF Table() != NIL .AND. FieldPos( cName ) > 0
      CmdFail( cName + " is a field of the table. It is changed by REPLACE " + cName + " WITH ..." )
   ELSEIF cExpr == ""
      CmdFail( "A value is missing after =." )
   ENDIF
   cExpr := Eval( Block( cExpr ) )
   __mvPublic( cName )
   __mvPut( cName, cExpr )

   RETURN

/* The scope from the parts of a command. lAll: without any of the words
   all records, else the current one only. */
STATIC FUNCTION Scope( hParts, lAll )

   LOCAL hScope := RtScope()

   IF hb_HHasKey( hParts, "FOR" )
      hScope[ "for" ] := Block( hParts[ "FOR" ], "L" )
   ENDIF
   IF hb_HHasKey( hParts, "WHILE" )
      hScope[ "while" ] := Block( hParts[ "WHILE" ], "L" )
      hScope[ "all" ] := .F.
   ENDIF
   DO CASE
   CASE hb_HHasKey( hParts, "RECORD" )
      hScope[ "record" ] := NumberArg( hParts[ "RECORD" ] )
      CheckRecord( hScope[ "record" ] )
   CASE hb_HHasKey( hParts, "NEXT" )
      hScope[ "next" ] := NumberArg( hParts[ "NEXT" ] )
      hScope[ "all" ] := .F.
   CASE hb_HHasKey( hParts, "REST" )
      hScope[ "all" ] := .F.
   CASE hb_HHasKey( hParts, "ALL" )
      hScope[ "all" ] := .T.
   CASE ! lAll .AND. hScope[ "for" ] == NIL .AND. hScope[ "while" ] == NIL
      hScope[ "all" ] := .F.
      hScope[ "next" ] := 1
   ENDCASE

   RETURN hScope

STATIC PROCEDURE CheckRecord( nRec )

   IF nRec < 1 .OR. nRec > LastRec()
      CmdFail( "Record " + Num( nRec ) + " is not in the table, it has " + Num( LastRec() ) + "." )
   ENDIF

   RETURN

/* The number of a field by its name. */
STATIC FUNCTION FieldArg( cName )

   LOCAL nField := FieldPos( AllTrim( cName ) )

   IF nField == 0
      CmdFail( "The field " + Upper( AllTrim( cName ) ) + " is not in the table." )
   ENDIF

   RETURN nField

STATIC PROCEDURE NoLead( hParts )

   IF ! hParts[ "" ] == ""
      CmdFail( "This is not understood: " + hParts[ "" ] )
   ENDIF

   RETURN

STATIC PROCEDURE MustHave( hParts, cWord, cHow )

   IF ! hb_HHasKey( hParts, cWord )
      CmdFail( "Missing: " + cWord + ". Write: " + cHow )
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Tables                                                              */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE CmdUse( cRest )

   LOCAL hParts, cFile, cAlias, cPage, aIndexes, cItem

   IF cRest == ""
      IF Table() != NIL
         CloseTable()
      ENDIF
      RETURN
   ENDIF
   hParts := CmdParts( cRest, { { "ALIAS", TAKE_ONE }, { "PAGE", TAKE_ONE }, { "INDEX", TAKE_REST } } )
   cFile := FileArg( hParts[ "" ], ".dbf" )
   IF hb_HHasKey( hParts, "ALIAS" )
      cAlias := Upper( hParts[ "ALIAS" ] )
      IF Select( cAlias ) > 0 .AND. ! IsOpen( cFile )
         CmdFail( "Alias " + cAlias + " is already used by another open table." )
      ENDIF
   ENDIF
   IF hb_HHasKey( hParts, "PAGE" )
      cPage := PageArg( hParts[ "PAGE" ], .F. )
   ENDIF
   IF hb_HHasKey( hParts, "INDEX" )
      aIndexes := {}
      FOR EACH cItem IN CmdList( hParts[ "INDEX" ] )
         AAdd( aIndexes, FileArg( cItem, iif( DbuDetectDriver( cFile ) == "DBFNTX", ".ntx", ".cdx" ) ) )
      NEXT
   ENDIF
   OpenTable( cFile, cPage, cAlias, NIL, aIndexes )
   IF ! IsOpen( cFile )
      CmdFail( "The table is not open: " + cFile )
   ENDIF

   RETURN

/* The name of a code page as rHarbour knows it; UTF8 where it may be. */
STATIC FUNCTION PageArg( cPage, lUtf8 )

   LOCAL cName := Upper( StrTran( cPage, "-" ) )

   DO CASE
   CASE cName == "UTF8" .AND. lUtf8
      RETURN "UTF8"
   CASE cName == "CP852" .OR. cName == "852"
      RETURN "CS852"
   CASE cName == "CP1250" .OR. cName == "1250" .OR. cName == "WINDOWS1250"
      RETURN "CSWIN"
   CASE cName == "CP895" .OR. cName == "895" .OR. cName == "KAMENICKY"
      RETURN "CSKAM"
   ENDCASE
   IF Empty( hb_cdpUniID( cName ) )
      CmdFail( "The code page " + cPage + " is not known." )
   ENDIF

   RETURN cName

STATIC PROCEDURE CmdSelect( cRest )

   LOCAL n := AScan( Tables(), {| h | h[ "alias" ] == Upper( cRest ) } )

   IF n == 0
      CmdFail( "The table " + Upper( cRest ) + " is not open." )
   ENDIF
   TableNumber( n )
   Table()[ "show" ] := .T.

   RETURN

STATIC PROCEDURE CmdClose( cRest )

   IF Upper( cRest ) == "ALL"
      DO WHILE Table() != NIL
         CloseTable()
      ENDDO
      RETURN
   ENDIF
   IF ! cRest == ""
      CmdSelect( cRest )
   ENDIF
   IF Table() != NIL
      CloseTable()
   ENDIF

   RETURN

STATIC PROCEDURE CmdView( cRest, hCtx )

   LOCAL cFile := FileArg( cRest, ".rtv" )

   IF hCtx[ "batch" ]
      CmdClose( "ALL" )
   ENDIF
   LoadView( cFile )

   RETURN

STATIC PROCEDURE CmdSet( cWhat, cRest )

   LOCAL hTab := Table(), hParts, cValue

   IF cWhat == "DELETED" .OR. cWhat == "EXACT"
      cValue := Upper( cRest )
      IF ! cValue == "ON" .AND. ! cValue == "OFF"
         CmdFail( "Write: SET " + cWhat + " ON or OFF" )
      ENDIF
      Set( iif( cWhat == "EXACT", _SET_EXACT, _SET_DELETED ), cValue == "ON" )
      AEval( Tables(), {| h | h[ "brw" ] := NIL } )
      RETURN
   ENDIF
   IF ! cWhat == "FILTER" .AND. ! cWhat == "ORDER"
      CmdFail( "Only SET FILTER TO, SET ORDER TO, SET DELETED and SET EXACT are available." )
   ENDIF
   IF hTab == NIL
      CmdFail( "No table is open." )
   ENDIF
   IF ! Upper( cRest ) == "TO" .AND. ! Upper( Left( cRest, 3 ) ) == "TO "
      CmdFail( "Write: SET " + cWhat + " TO ..." )
   ENDIF
   cRest := AllTrim( SubStr( cRest, 3 ) )
   IF cWhat == "FILTER"
      IF ! cRest == ""
         Block( cRest, "L" )
      ENDIF
      SetTableFilter( hTab, cRest )
   ELSE
      hParts := CmdParts( cRest, { { "TAG", TAKE_NONE } } )
      cValue := Upper( hParts[ "" ] )
      IF DbuIsDigits( cValue ) .AND. ! cValue == ""
         cValue := iif( Val( cValue ) == 0, "", OrdName( Val( cValue ) ) )
         IF cValue == "" .AND. Val( hParts[ "" ] ) > 0
            CmdFail( "The table does not have so many indexes." )
         ENDIF
      ELSEIF ! cValue == "" .AND. OrdNumber( cValue ) == 0
         CmdFail( "Index " + cValue + " is not an index of the table. LIST INDEXES shows the list." )
      ENDIF
      IF ! MayChangeOrder( hTab )
         CmdFail( "The order stays, a relation uses it." )
      ENDIF
      IF cValue == ""
         dbSetOrder( 0 )
      ELSE
         OrdSetFocus( cValue )
      ENDIF
      hTab[ "order" ] := cValue
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Records                                                             */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE CmdGo( cRest )

   LOCAL nRec

   DO CASE
   CASE Upper( cRest ) == "TOP"
      dbGoTop()
   CASE Upper( cRest ) == "BOTTOM"
      dbGoBottom()
   CASE cRest == ""
      CmdFail( "Write: GO TOP, GO BOTTOM or GO number" )
   OTHERWISE
      nRec := NumberArg( cRest )
      CheckRecord( nRec )
      dbGoto( nRec )
   ENDCASE

   RETURN

STATIC PROCEDURE NotFound( nRec, hCtx )

   Say( hCtx, "Not found." )
   IF ! hCtx[ "batch" ]
      dbGoto( nRec )
   ENDIF

   RETURN

STATIC PROCEDURE CmdSeek( cRest, hCtx )

   LOCAL nRec := RecNo(), xKey

   IF IndexOrd() == 0
      CmdFail( "The table is not ordered by an index. SET ORDER TO name turns it on." )
   ENDIF
   xKey := Eval( Block( cRest ) )
   IF dbSeek( xKey )
      Say( hCtx, "Record " + Num( RecNo() ) )
   ELSE
      NotFound( nRec, hCtx )
   ENDIF

   RETURN

STATIC PROCEDURE CmdLocate( cRest, hCtx, hTab )

   LOCAL hParts := CmdParts( cRest, { { "FOR", TAKE_REST } } )

   NoLead( hParts )
   MustHave( hParts, "FOR", "LOCATE FOR condition" )
   hTab[ "search" ] := Block( hParts[ "FOR" ], "L" )
   Search( hTab, hCtx, .F. )

   RETURN

STATIC PROCEDURE CmdContinue( hCtx, hTab )

   IF hTab[ "search" ] == NIL
      CmdFail( "First use LOCATE FOR condition." )
   ENDIF
   Search( hTab, hCtx, .T. )

   RETURN

STATIC PROCEDURE Search( hTab, hCtx, lNext )

   LOCAL nRec := RecNo()

   IF lNext
      dbSkip()
   ELSE
      dbGoTop()
   ENDIF
   DO WHILE ! Eof() .AND. ! Eval( hTab[ "search" ] )
      dbSkip()
   ENDDO
   IF Eof()
      NotFound( nRec, hCtx )
   ELSE
      Say( hCtx, "Record " + Num( RecNo() ) )
   ENDIF

   RETURN

/* Changes the records of a list as one step that can be taken back. bDo
   gets the step. Other programs may read the table meanwhile. */
PROCEDURE ChangeRecords( hTab, aRecords, cText, bDo, bProgress )

   LOCAL nRec := RecNo(), hStep, n, lLocked

   IF Len( aRecords ) == 0
      RETURN
   ENDIF
   IF dbInfo( DBI_ISREADONLY )
      CmdFail( "The table is read-only." )
   ENDIF
   dbGoto( aRecords[ 1 ] )
   lLocked := hTab[ "excl" ] .OR. iif( Len( aRecords ) == 1, RLock(), FLock() )
   IF ! lLocked
      dbGoto( nRec )
      CmdFail( "Another program holds the records now, nothing was changed." )
   ENDIF
   hStep := UndoStep( hTab, cText )
   hTab[ "changed" ] := .T.
   TRY
      FOR n := 1 TO Len( aRecords )
         dbGoto( aRecords[ n ] )
         Eval( bDo, hStep )
         IF n % 500 == 0 .AND. bProgress != NIL
            Eval( bProgress, n )
         ENDIF
      NEXT
   FINALLY
      DbuUndoKeep( hTab[ "undo" ], hStep )
      dbCommit()
      IF ! hTab[ "excl" ]
         dbUnlock()
      ENDIF
      dbGoto( nRec )
   END

   RETURN

/* Asks before a change too big to be taken back. */
STATIC PROCEDURE MayUndo( hTab, nCount )

   LOCAL cText := TooMany( hTab, nCount )

   IF ! cText == "" .AND. ! Ask( "Change so many values: " + Num( nCount ) + "?" + cText, .T. )
      CmdFail( "Nothing was changed." )
   ENDIF

   RETURN

/* REPLACE field WITH value, field WITH value [scope] */
STATIC PROCEDURE CmdReplace( cRest, hCtx, hTab )

   LOCAL hParts := CmdParts( cRest, { SCOPE_WORDS } ), aItems := {}, cItem, hItem, aRecords, nField, cNames := "", hLoss := { "count" => 0 }

   FOR EACH cItem IN CmdList( hParts[ "" ] )
      hItem := CmdParts( cItem, { { "WITH", TAKE_REST } } )
      MustHave( hItem, "WITH", "REPLACE field WITH value [, field WITH value] [FOR condition]" )
      nField := FieldArg( hItem[ "" ] )
      AAdd( aItems, { nField, Block( hItem[ "WITH" ] ), dbStruct()[ nField ] } )
      cNames += iif( cNames == "", "", ", " ) + FieldName( nField )
   NEXT
   IF Len( aItems ) == 0
      CmdFail( "Write: REPLACE field WITH value [, field WITH value] [FOR condition]" )
   ENDIF
   aRecords := RtRecords( Scope( hParts, .F. ), hCtx[ "progress" ] )
   /* First without any change: what does not fit must not be lost. */
   Losses( aRecords, aItems, hLoss )
   IF hLoss[ "count" ] > 0
      CmdFail( "Nothing was changed: values that do not fit in the fields: " + Num( hLoss[ "count" ] ) + ;
         ". The first one is in the record " + Num( hLoss[ "record" ] ) + ", field " + hLoss[ "field" ] + "." )
   ENDIF
   MayUndo( hTab, Len( aRecords ) * Len( aItems ) )
   ChangeRecords( hTab, aRecords, "REPLACE " + cNames, {| hStep | Fill( hStep, aItems, hLoss ) }, {| n | Progress( n ) } )
   Say( hCtx, "Records changed: " + Num( Len( aRecords ) ) )
   IF hLoss[ "count" ] > 0
      Say( hCtx, "WARNING: values that did not fit whole: " + Num( hLoss[ "count" ] ) )
   ENDIF

   RETURN

STATIC PROCEDURE Losses( aRecords, aItems, hLoss )

   LOCAL nRec := RecNo(), n, aItem, lLoss

   FOR EACH n IN aRecords
      dbGoto( n )
      FOR EACH aItem IN aItems
         DbuConvert( Eval( aItem[ 2 ] ), aItem[ 3 ], @lLoss )
         IF lLoss .AND. hLoss[ "count" ]++ == 0
            hLoss[ "record" ] := n
            hLoss[ "field" ] := aItem[ 3, DBS_NAME ]
         ENDIF
      NEXT
   NEXT
   dbGoto( nRec )

   RETURN

STATIC PROCEDURE Fill( hStep, aItems, hLoss )

   LOCAL aItem, lLoss

   FOR EACH aItem IN aItems
      DbuUndoPut( hStep, aItem[ 1 ], DbuConvert( Eval( aItem[ 2 ] ), aItem[ 3 ], @lLoss ) )
      hLoss[ "count" ] += iif( lLoss, 1, 0 )
   NEXT

   RETURN

STATIC PROCEDURE CmdDelete( cRest, hCtx, hTab, lDelete )

   LOCAL hParts := CmdParts( cRest, { SCOPE_WORDS } ), hScope, aRecords, bFor

   NoLead( hParts )
   hScope := Scope( hParts, .F. )
   bFor := hScope[ "for" ]
   hScope[ "for" ] := {|| Deleted() != lDelete .AND. ( bFor == NIL .OR. Eval( bFor ) ) }
   aRecords := RtRecords( hScope, hCtx[ "progress" ] )
   MayUndo( hTab, Len( aRecords ) )
   ChangeRecords( hTab, aRecords, iif( lDelete, "DELETE", "RECALL" ), {| hStep | DbuUndoDelete( hStep, lDelete ) }, {| n | Progress( n ) } )
   Say( hCtx, iif( lDelete, "Marked as deleted: ", "Recalled: " ) + Num( Len( aRecords ) ) )

   RETURN

STATIC PROCEDURE NeedExclusive( hTab )

   IF ! Exclusive( hTab )
      CmdFail( "The table cannot be opened exclusively, nothing was changed." )
   ENDIF

   RETURN

STATIC PROCEDURE CmdPack( lZap, hCtx, hTab )

   LOCAL nBefore := LastRec()

   IF ! hCtx[ "batch" ] .AND. ! Ask( iif( lZap, "Remove for good ALL records of the table ", "Remove for good the deleted records of the table " ) + hTab[ "alias" ] + "?", .T. )
      RETURN
   ENDIF
   NeedExclusive( hTab )
   TRY
      IF lZap
         ZAP
      ELSE
         PACK
      ENDIF
   FINALLY
      DbuUndoClear( hTab[ "undo" ] )
      Share( hTab )
   END
   Say( hCtx, "Records removed: " + Num( nBefore - LastRec() ) + ", remaining: " + Num( LastRec() ) )

   RETURN

STATIC PROCEDURE CmdUndo( cRest, hCtx, hTab, lAgain )

   LOCAL n := iif( cRest == "", 1, NumberArg( cRest ) ), hStep

   IF hTab[ "undo" ] == NIL
      CmdFail( "Changes cannot be undone in a batch." )
   ENDIF
   DO WHILE n-- > 0
      IF ( hStep := DbuUndoNext( hTab[ "undo" ], lAgain ) ) == NIL
         Say( hCtx, iif( lAgain, "There is nothing to redo.", "There is nothing to undo." ) )
         EXIT
      ENDIF
      IF ! UndoChange( hTab, lAgain )
         EXIT
      ENDIF
      Say( hCtx, iif( lAgain, "Redone: ", "Undone: " ) + hStep[ "text" ] )
   ENDDO

   RETURN

/* ------------------------------------------------------------------ */
/* Indexes                                                             */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE CmdReindex( hTab, hCtx )

   NeedExclusive( hTab )
   TRY
      OrdListRebuild()
   FINALLY
      Share( hTab )
   END
   Say( hCtx, "Indexes: " + Num( OrdCount() ) )

   RETURN

/* INDEX ON key TAG name [FOR condition] [UNIQUE] [DESCENDING] */
STATIC PROCEDURE CmdIndex( cRest, hTab, hCtx )

   LOCAL hParts := CmdParts( cRest, { { "ON", TAKE_REST }, { "TAG", TAKE_ONE }, { "FOR", TAKE_REST }, { "UNIQUE", TAKE_NONE }, { "DESCENDING", TAKE_NONE } } )
   LOCAL cHow := "INDEX ON expression TAG name [FOR condition] [UNIQUE] [DESCENDING]", cTag, cBag, cFor := ""

   /* The words that take nothing leave what follows them in "". */
   NoLead( hParts )
   MustHave( hParts, "ON", cHow )
   MustHave( hParts, "TAG", cHow )
   cTag := Upper( hParts[ "TAG" ] )
   IF Len( cTag ) > 10
      CmdFail( "The name of an index can have at most 10 characters." )
   ENDIF
   Block( hParts[ "ON" ], "CNDLTM" )
   IF hb_HHasKey( hParts, "FOR" )
      cFor := hParts[ "FOR" ]
      Block( cFor, "L" )
   ENDIF
   IF ! hTab[ "driver" ] == "DBFCDX"
      cBag := DbuPath( hTab[ "file" ] ) + Lower( cTag ) + ".ntx"
   ENDIF
   NeedExclusive( hTab )
   TRY
      DbuMakeIndex( { cBag, cTag, hParts[ "ON" ], cFor, hb_HHasKey( hParts, "UNIQUE" ), hb_HHasKey( hParts, "DESCENDING" ), .F. } )
      IF cBag != NIL .AND. AScan( hTab[ "indexes" ], {| c | Lower( c ) == Lower( cBag ) } ) == 0
         AAdd( hTab[ "indexes" ], cBag )
      ENDIF
      hTab[ "order" ] := cTag
   FINALLY
      Share( hTab )
   END
   dbGoTop()
   Say( hCtx, "Index " + cTag + ", keys: " + Num( OrdKeyCount() ) )

   RETURN

/* ------------------------------------------------------------------ */
/* Lists and numbers                                                   */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE CmdCount( cRest, hCtx )

   LOCAL hParts := CmdParts( cRest, { SCOPE_WORDS } )

   NoLead( hParts )
   Say( hCtx, "Records: " + Num( RtWalk( Scope( hParts, .T. ), {|| NIL }, hCtx[ "progress" ] ) ) )

   RETURN

STATIC PROCEDURE CmdSum( cRest, hCtx, lSum )

   LOCAL hParts := CmdParts( cRest, { SCOPE_WORDS } ), aNames := CmdList( hParts[ "" ] ), aBlocks := {}, aSums, nCount

   IF Len( aNames ) == 0
      CmdFail( "What to add up is missing: " + iif( lSum, "SUM", "AVERAGE" ) + " expression [, expression] [FOR condition]" )
   ENDIF
   AEval( aNames, {| c | AAdd( aBlocks, Block( c, "N" ) ) } )
   aSums := AFill( Array( Len( aNames ) ), 0 )
   nCount := RtWalk( Scope( hParts, .T. ), {|| AEval( aBlocks, {| b, n | aSums[ n ] += Eval( b ) } ) }, hCtx[ "progress" ] )
   AEval( aNames, {| c, n | Say( hCtx, c + ": " + iif( lSum, Num( aSums[ n ] ), iif( nCount == 0, "0", RtNumber( aSums[ n ] / Max( nCount, 1 ) ) ) ) ) } )
   Say( hCtx, "Records: " + Num( nCount ) )

   RETURN

/* LIST [expressions] [scope], LIST STRUCTURE, LIST INDEXES, LIST TABLES */
STATIC PROCEDURE CmdListing( cRest, hCtx, hTab, lAll )

   LOCAL hParts, aNames, aCols := {}, cName, cHead, aField, aIndex, h, nCount, xValue, nWidth, n, hScope

   SWITCH Upper( cRest )
   CASE "STRUCTURE"
      Say( hCtx, hTab[ "file" ] + "  " + hTab[ "driver" ] + "  " + hTab[ "page" ] + "  records: " + Num( LastRec() ) )
      FOR EACH aField IN dbStruct()
         Say( hCtx, Str( HB_EnumIndex(), 4 ) + "  " + PadR( aField[ DBS_NAME ], 11 ) + aField[ DBS_TYPE ] + Str( aField[ DBS_LEN ], 6 ) + ;
            iif( aField[ DBS_DEC ] > 0, "," + Num( aField[ DBS_DEC ] ), "" ) )
      NEXT
      RETURN
   CASE "INDEXES"
      FOR EACH aIndex IN DbuIndexes()
         Say( hCtx, PadR( aIndex[ IX_TAG ], 11 ) + aIndex[ IX_KEY ] + iif( Empty( aIndex[ IX_FOR ] ), "", "  FOR " + aIndex[ IX_FOR ] ) )
      NEXT
      IF OrdCount() == 0
         Say( hCtx, "The table has no index." )
      ENDIF
      RETURN
   CASE "TABLES"
      FOR EACH h IN Tables()
         Say( hCtx, iif( h[ "alias" ] == hTab[ "alias" ], "* ", "  " ) + PadR( h[ "alias" ], 11 ) + h[ "file" ] )
      NEXT
      RETURN
   END

   hParts := CmdParts( cRest, { SCOPE_WORDS } )
   aNames := CmdList( hParts[ "" ] )
   IF Len( aNames ) == 0
      AEval( dbStruct(), {| a | iif( a[ DBS_TYPE ] == "0", NIL, AAdd( aNames, a[ DBS_NAME ] ) ) } )
   ENDIF
   hScope := Scope( hParts, lAll )
   cHead := PadL( "Record", 8 ) + " "
   FOR EACH cName IN aNames
      n := FieldPos( cName )
      IF n > 0
         aField := dbStruct()[ n ]
         nWidth := iif( DbuKind( aField[ DBS_TYPE ] ) == "M", 30, iif( aField[ DBS_TYPE ] == "D", Len( DToC( Date() ) ), aField[ DBS_LEN ] ) )
         xValue := FieldGet( n )
         IF ValType( xValue ) $ "NT"
            nWidth := Max( nWidth, Len( DbuText( xValue ) ) )
         ENDIF
      ELSE
         xValue := Eval( Block( cName ) )
         nWidth := iif( hb_isString( xValue ), Max( 20, Len( xValue ) ), Len( DbuText( xValue ) ) )
      ENDIF
      nWidth := Max( nWidth, Len( cName ) )
      AAdd( aCols, { Block( cName ), nWidth } )
      cHead += " " + iif( hb_isNumeric( xValue ), PadL( Upper( cName ), nWidth ), PadR( Upper( cName ), nWidth ) )
   NEXT
   Say( hCtx, RTrim( cHead ) )
   nCount := RtWalk( hScope, {|| Say( hCtx, RowText( aCols ) ) }, hCtx[ "progress" ] )
   Say( hCtx, "Records: " + Num( nCount ) )

   RETURN

STATIC FUNCTION RowText( aCols )

   LOCAL cLine := Str( RecNo(), 8 ) + iif( Deleted(), "*", " " ), aCol, xValue, cText

   FOR EACH aCol IN aCols
      xValue := Eval( aCol[ 1 ] )
      cText := StrTran( StrTran( DbuText( xValue ), Chr( 13 ) ), Chr( 10 ), " " )
      cLine += " " + iif( hb_isNumeric( xValue ), PadL( cText, aCol[ 2 ] ), PadR( cText, aCol[ 2 ] ) )
   NEXT

   RETURN RTrim( cLine )

/* FREQUENCY value [scope] [TOP n] */
STATIC PROCEDURE CmdFrequency( cRest, hCtx )

   LOCAL hParts := CmdParts( cRest, { SCOPE_WORDS, { "TOP", TAKE_ONE } } ), hValues, aRows, nTop, n

   IF hParts[ "" ] == ""
      CmdFail( "Write: FREQUENCY field [FOR condition] [TOP count]" )
   ENDIF
   hValues := RtValues( Block( hParts[ "" ] ), Scope( hParts, .T. ), hCtx[ "progress" ] )
   aRows := RtByCount( hValues[ "rows" ] )
   nTop := iif( hb_HHasKey( hParts, "TOP" ), NumberArg( hParts[ "TOP" ] ), Len( aRows ) )
   FOR n := 1 TO Min( nTop, Len( aRows ) )
      Say( hCtx, Str( aRows[ n ][ 2 ], 10 ) + Str( aRows[ n ][ 2 ] / hValues[ "records" ] * 100, 7, 1 ) + " %  " + RtShown( aRows[ n ][ 1 ] ) )
   NEXT
   Say( hCtx, "Different values: " + Num( Len( aRows ) ) + ", records: " + Num( hValues[ "records" ] ) )

   RETURN

STATIC PROCEDURE CmdStatistics( cRest, hCtx )

   LOCAL hParts := CmdParts( cRest, { SCOPE_WORDS } )

   IF hParts[ "" ] == ""
      CmdFail( "Write: STATISTICS field [FOR condition]" )
   ENDIF
   AEval( RtStatistics( RtValues( Block( hParts[ "" ] ), Scope( hParts, .T. ), hCtx[ "progress" ] ) ), ;
      {| a | Say( hCtx, PadR( a[ 1 ], 21 ) + a[ 2 ] ) } )

   RETURN

/* DUPLICATES ON field [, field] [NOCASE] [scope] [DELETE] */
STATIC PROCEDURE CmdDuplicates( cRest, hCtx, hTab )

   LOCAL hParts := CmdParts( cRest, { { "ON", TAKE_REST }, SCOPE_WORDS, { "NOCASE", TAKE_NONE }, { "DELETE", TAKE_NONE } } )
   LOCAL aFields := {}, hFound, aGroup, nRec := RecNo(), cLine, aExtra, lFold := hb_HHasKey( hParts, "NOCASE" )

   NoLead( hParts )
   MustHave( hParts, "ON", "DUPLICATES ON field [, field] [NOCASE] [FOR condition] [DELETE]" )
   AEval( CmdList( hParts[ "ON" ] ), {| c | AAdd( aFields, FieldArg( c ) ) } )
   hFound := RtDuplicates( {|| RtKey( aFields, lFold ) }, Scope( hParts, .T. ), hCtx[ "progress" ] )
   FOR EACH aGroup IN hFound[ "groups" ]
      dbGoto( aGroup[ 1 ] )
      cLine := ""
      AEval( aFields, {| n | cLine += iif( cLine == "", "", " | " ) + RtShown( FieldGet( n ), 40 ) } )
      cLine += "  records"
      AEval( aGroup, {| n, i | cLine += iif( i == 1, " ", ", " ) + Num( n ) } )
      Say( hCtx, cLine )
   NEXT
   dbGoto( nRec )
   Say( hCtx, "Groups: " + Num( Len( hFound[ "groups" ] ) ) + ", extra records: " + Num( hFound[ "extra" ] ) )
   IF hb_HHasKey( hParts, "DELETE" )
      aExtra := RtExtra( hFound[ "groups" ] )
      MayUndo( hTab, Len( aExtra ) )
      ChangeRecords( hTab, aExtra, "deleting duplicates", {| hStep | DbuUndoDelete( hStep, .T. ) }, {| n | Progress( n ) } )
      Say( hCtx, "Marked as deleted: " + Num( Len( aExtra ) ) )
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Files                                                               */
/* ------------------------------------------------------------------ */

/* Asks before a file is written over; a script writes over it. */
STATIC FUNCTION NewFile( cText, cExt, hCtx )

   LOCAL cFile := FileArg( cText, cExt )

   IF IsOpen( cFile )
      CmdFail( "This table is open here: " + cFile )
   ENDIF
   IF File( cFile )
      IF ! hCtx[ "batch" ] .AND. ! Ask( "The file already exists. Overwrite it?;" + Right( cFile, 60 ), .T. )
         CmdFail( "The file stays as it was: " + cFile )
      ENDIF
   ENDIF
   IF Lower( DbuExt( cFile ) ) == ".dbf"
      /* The index of the table that was there before would not fit. */
      IF File( DbuSetExt( cFile, ".cdx" ) )
         FErase( DbuSetExt( cFile, ".cdx" ) )
      ENDIF
   ENDIF

   RETURN cFile

STATIC FUNCTION SepArg( hParts, cDefault )

   LOCAL cSep

   IF ! hb_HHasKey( hParts, "SEPARATOR" )
      RETURN cDefault
   ENDIF
   cSep := hParts[ "SEPARATOR" ]
   IF Upper( cSep ) == "TAB"
      RETURN Chr( 9 )
   ENDIF
   IF Len( cSep ) == 3 .AND. Left( cSep, 1 ) $ '"' + "'"
      cSep := SubStr( cSep, 2, 1 )
   ENDIF
   IF Len( cSep ) != 1
      CmdFail( 'The separator is one character, for example SEPARATOR ";" or SEPARATOR TAB.' )
   ENDIF

   RETURN cSep

/* The columns of a list: field or expression [AS heading]. */
STATIC FUNCTION ColumnArgs( cText, hTab )

   LOCAL aOut := {}, cItem, hItem

   IF cText == ""
      RETURN RtColumns( hTab[ "columns" ] )
   ENDIF
   FOR EACH cItem IN CmdList( cText )
      hItem := CmdParts( cItem, { { "AS", TAKE_REST } } )
      IF hItem[ "" ] == ""
         CmdFail( "Something is missing in the list of columns: " + cText )
      ENDIF
      AAdd( aOut, RtColumn( hItem[ "" ], iif( hb_HHasKey( hItem, "AS" ), Unquoted( hItem[ "AS" ] ), "" ) ) )
   NEXT

   RETURN aOut

/* A text in quotes or without them. */
STATIC FUNCTION Unquoted( cText )

   LOCAL cFirst := Left( cText, 1 )

   IF Len( cText ) > 1 .AND. ( cFirst == '"' .OR. cFirst == "'" ) .AND. Right( cText, 1 ) == cFirst
      RETURN SubStr( cText, 2, Len( cText ) - 2 )
   ENDIF

   RETURN cText

/* COPY to .xlsx, .html, .json or .sql. */
STATIC PROCEDURE ExportTo( cFile, hParts, hCtx, hTab )

   LOCAL cDialect := iif( hb_HHasKey( hParts, "DIALECT" ), Upper( hParts[ "DIALECT" ] ), "STANDARD" ), nCount
   LOCAL cTitle := iif( hb_HHasKey( hParts, "TITLE" ), TitleArg( hParts[ "TITLE" ] ), hTab[ "alias" ] )

   cDialect := iif( cDialect == "POSTGRESQL" .OR. cDialect == "SQLITE", "STANDARD", iif( cDialect == "MARIADB", "MYSQL", cDialect ) )
   IF ! cDialect == "STANDARD" .AND. ! cDialect == "MYSQL" .AND. ! cDialect == "MSSQL"
      CmdFail( "After DIALECT write STANDARD, MYSQL or MSSQL." )
   ENDIF
   nCount := RtExport( cFile, { "format" => RtFormat( cFile ), "columns" => ColumnArgs( iif( hb_HHasKey( hParts, "FIELDS" ), hParts[ "FIELDS" ], "" ), hTab ), ;
      "scope" => Scope( hParts, .T. ), "title" => cTitle, "dialect" => cDialect, "table" => Lower( hTab[ "alias" ] ), "progress" => hCtx[ "progress" ] } )
   Say( hCtx, "Records written: " + Num( nCount ) + " to " + cFile )

   RETURN

STATIC FUNCTION TitleArg( cText )

   RETURN AllTrim( DbuText( Eval( Block( cText ) ) ) )

#define PRINT_WORDS  { "FOR", "WHILE", "NEXT", "RECORD", "ALL", "REST", "TITLE", "GROUP", "TOTAL", "LANDSCAPE", "PORTRAIT" }

/* PRINT ... TO PRINTER [name] with the words as CmdPrint() takes them:
   PRINTER name, without a name the default printer. */
STATIC FUNCTION ToPrinter( cText )

   LOCAL aWords := Words( cText ), n := AScan( aWords, {| a | a[ 1 ] == "PRINTER" } ), nEnd

   IF n == 0
      RETURN cText
   ENDIF
   nEnd := aWords[ n ][ 3 ]
   IF AllTrim( SubStr( cText, nEnd + 1 ) ) == "" .OR. ( n < Len( aWords ) .AND. AScan( PRINT_WORDS, {| c | c == aWords[ n + 1 ][ 1 ] } ) > 0 .AND. ;
      AllTrim( SubStr( cText, nEnd + 1, aWords[ n + 1 ][ 2 ] - nEnd - 1 ) ) == "" )
      cText := Stuff( cText, nEnd + 1, 0, " DEFAULT" )
   ENDIF
   IF n > 1 .AND. aWords[ n - 1 ][ 1 ] == "TO"
      cText := Stuff( cText, aWords[ n - 1 ][ 2 ], 2, "" )
   ENDIF

   RETURN cText

/* PRINT [columns] [scope] TO file.pdf | TO PRINTER [name] [TITLE text]
   [GROUP value] [TOTAL columns] [LANDSCAPE | PORTRAIT] */
STATIC PROCEDURE CmdPrint( cRest, hCtx, hTab )

   LOCAL hParts := CmdParts( ToPrinter( cRest ), { { "TO", TAKE_ONE }, { "PRINTER", TAKE_ONE }, SCOPE_WORDS, { "TITLE", TAKE_ONE }, { "GROUP", TAKE_REST }, ;
      { "TOTAL", TAKE_REST }, { "LANDSCAPE", TAKE_NONE }, { "PORTRAIT", TAKE_NONE } } )
   LOCAL aCols := ColumnArgs( hParts[ "" ], hTab ), aTotals := {}, cItem, n, cFile, nPrinter := 0, hRet, cName

   IF hb_HHasKey( hParts, "TO" ) == hb_HHasKey( hParts, "PRINTER" )
      CmdFail( "Write: PRINT [columns] [scope] TO file.pdf, or TO PRINTER [name]" )
   ENDIF
   FOR EACH cItem IN CmdList( iif( hb_HHasKey( hParts, "TOTAL" ), hParts[ "TOTAL" ], "" ) )
      cName := Upper( Unquoted( cItem ) )
      n := AScan( aCols, {| h | Upper( h[ "head" ] ) == cName .OR. Upper( h[ "name" ] ) == cName } )
      IF n == 0 .OR. ! aCols[ n ][ "type" ] == "N"
         CmdFail( "Only a numeric column of the report can be added up: " + cItem )
      ENDIF
      AAdd( aTotals, n )
   NEXT
   IF hb_HHasKey( hParts, "PRINTER" )
      nPrinter := RtPrinter( iif( Upper( hParts[ "PRINTER" ] ) == "DEFAULT", "", FileArg( hParts[ "PRINTER" ] ) ) )
   ELSE
      cFile := FileArg( hParts[ "TO" ], ".pdf" )
      IF ! Lower( DbuExt( cFile ) ) == ".pdf"
         CmdFail( "PRINT writes only to a .pdf file. COPY TO can do other formats." )
      ENDIF
      cFile := NewFile( cFile, ".pdf", hCtx )
   ENDIF
   hRet := RtPrint( { "columns" => aCols, "scope" => Scope( hParts, .T. ), "title" => iif( hb_HHasKey( hParts, "TITLE" ), TitleArg( hParts[ "TITLE" ] ), hTab[ "alias" ] ), ;
      "note" => "", "group" => iif( hb_HHasKey( hParts, "GROUP" ), Block( hParts[ "GROUP" ] ), NIL ), "grouphead" => iif( hb_HHasKey( hParts, "GROUP" ), hParts[ "GROUP" ], "" ), ;
      "totals" => aTotals, "landscape" => iif( hb_HHasKey( hParts, "LANDSCAPE" ), .T., iif( hb_HHasKey( hParts, "PORTRAIT" ), .F., NIL ) ), ;
      "file" => cFile, "printer" => nPrinter, "progress" => hCtx[ "progress" ] } )
   Say( hCtx, "Records: " + Num( hRet[ "records" ] ) + ", pages: " + Num( hRet[ "pages" ] ) + iif( cFile == NIL, iif( hRet[ "records" ] == 0, ", nothing to print", ", sent to the printer" ), ", written to " + cFile ) )
   IF hRet[ "cut" ] > 0
      Say( hCtx, "WARNING: texts that did not fit whole in the columns: " + Num( hRet[ "cut" ] ) )
   ENDIF

   RETURN

/* COPY TO file [FIELDS list] [scope] [PAGE page] [SEPARATOR c] [SDF|DELIMITED]
   COPY STRUCTURE TO file */
STATIC PROCEDURE CmdCopy( cRest, hCtx, hTab )

   LOCAL hParts := CmdParts( cRest, { { "TO", TAKE_ONE }, { "FIELDS", TAKE_REST }, SCOPE_WORDS, { "PAGE", TAKE_ONE }, ;
      { "SEPARATOR", TAKE_ONE }, { "SDF", TAKE_NONE }, { "DELIMITED", TAKE_NONE }, { "STRUCTURE", TAKE_NONE }, { "TITLE", TAKE_ONE }, { "DIALECT", TAKE_ONE } } )
   LOCAL lSdf := hb_HHasKey( hParts, "SDF" ), lDelim := hb_HHasKey( hParts, "DELIMITED" ), aFields := {}, aRecords, cFile, cPage
   LOCAL lCsv, n := 1, bFor, nRec := RecNo(), nCount, cOld := hTab[ "filter" ], aNumbers := {}

   NoLead( hParts )
   MustHave( hParts, "TO", "COPY TO file [FIELDS field, field] [FOR condition]" )
   cFile := NewFile( hParts[ "TO" ], iif( lSdf .OR. lDelim, ".txt", ".dbf" ), hCtx )
   IF ! RtFormat( cFile ) == "" .AND. ! lSdf .AND. ! lDelim .AND. ! hb_HHasKey( hParts, "STRUCTURE" )
      ExportTo( cFile, hParts, hCtx, hTab )
      RETURN
   ENDIF
   IF hb_HHasKey( hParts, "TITLE" ) .OR. hb_HHasKey( hParts, "DIALECT" )
      CmdFail( "TITLE and DIALECT belong only to .xlsx, .html, .json and .sql files." )
   ENDIF
   IF hb_HHasKey( hParts, "FIELDS" )
      AEval( CmdList( hParts[ "FIELDS" ] ), {| c | AAdd( aNumbers, FieldArg( c ) ), AAdd( aFields, FieldName( ATail( aNumbers ) ) ) } )
   ENDIF
   lCsv := Lower( DbuExt( cFile ) ) == ".csv" .AND. ! lSdf .AND. ! lDelim
   cPage := iif( hb_HHasKey( hParts, "PAGE" ), PageArg( hParts[ "PAGE" ], lCsv ), iif( lCsv, "UTF8", hTab[ "page" ] ) )
   IF hb_HHasKey( hParts, "STRUCTURE" )
      IF ! Len( aFields ) == 0
         CmdFail( "COPY STRUCTURE takes all fields." )
      ENDIF
      DbuCreate( cFile, dbStruct(), hTab[ "driver" ], cPage )
      Say( hCtx, "Created: " + cFile )
      RETURN
   ENDIF

   /* The records are found first, the copy then goes by their list: so all
      the formats know all the scopes. */
   aRecords := RtRecords( Scope( hParts, .T. ), hCtx[ "progress" ] )
   nCount := Len( aRecords )
   bFor := {|| n <= nCount .AND. RecNo() == aRecords[ n ] .AND. n++ > 0 }
   IF lCsv
      nCount := DbuCsvExport( cFile, { "page" => hTab[ "page" ], "topage" => cPage, "bom" => .T., "sep" => SepArg( hParts, ";" ), ;
         "header" => .T., "comma" => .T., "dmy" => .F., "deleted" => .T., "progress" => hCtx[ "progress" ], ;
         "for" => bFor, "fields" => iif( Len( aNumbers ) == 0, NIL, aNumbers ) } )
   ELSEIF lSdf
      __dbSDF( .T., cFile, aFields, bFor,,,, .F., cPage )
   ELSEIF lDelim
      __dbDelim( .T., cFile,, aFields, bFor,,,, .F., cPage )
   ELSE
      __dbCopy( cFile, aFields, bFor,,,, .F., hTab[ "driver" ],, cPage )
   ENDIF
   dbGoto( nRec )
   Say( hCtx, "Records written: " + Num( nCount ) + " to " + cFile )

   RETURN

/* SORT TO file ON field[/D][/C], ... [scope] */
STATIC PROCEDURE CmdSort( cRest, hCtx, hTab )

   LOCAL hParts := CmdParts( cRest, { { "TO", TAKE_ONE }, { "ON", TAKE_REST }, { "FOR", TAKE_REST } } ), cFile, aList, nRec := RecNo()
   LOCAL cHow := "SORT TO file ON field[/D] [, field] [FOR condition]"

   NoLead( hParts )
   MustHave( hParts, "TO", cHow )
   MustHave( hParts, "ON", cHow )
   aList := CmdList( Upper( hParts[ "ON" ] ) )
   AEval( aList, {| c | FieldArg( DbuSplit( c, "/" )[ 1 ] ) } )
   cFile := NewFile( hParts[ "TO" ], ".dbf", hCtx )
   __dbSort( cFile, aList, iif( hb_HHasKey( hParts, "FOR" ), Block( hParts[ "FOR" ], "L" ), NIL ),,,, .F., hTab[ "driver" ],, hTab[ "page" ] )
   dbGoto( nRec )
   Say( hCtx, "Written to " + cFile )

   RETURN

/* APPEND BLANK, APPEND FROM file [PAGE page] [SEPARATOR c] [SDF|DELIMITED] */
STATIC PROCEDURE CmdAppend( cRest, hCtx, hTab )

   LOCAL hParts, cFile, cPage, nBefore, hRet, hStep, lSdf, lDelim, cNames := ""

   IF Upper( cRest ) == "BLANK"
      AppendRecord( hTab )
      Say( hCtx, "Record " + Num( RecNo() ) )
      RETURN
   ENDIF
   hParts := CmdParts( cRest, { { "FROM", TAKE_ONE }, { "PAGE", TAKE_ONE }, { "SEPARATOR", TAKE_ONE }, { "SDF", TAKE_NONE }, { "DELIMITED", TAKE_NONE } } )
   NoLead( hParts )
   MustHave( hParts, "FROM", "APPEND BLANK or APPEND FROM file" )
   lSdf := hb_HHasKey( hParts, "SDF" )
   lDelim := hb_HHasKey( hParts, "DELIMITED" )
   cFile := FileArg( hParts[ "FROM" ], iif( lSdf .OR. lDelim, ".txt", ".dbf" ) )
   IF ! File( cFile )
      CmdFail( "The file does not exist: " + cFile )
   ENDIF
   IF DbuFileKey( cFile ) == DbuFileKey( hTab[ "file" ] )
      CmdFail( "A table cannot be appended to itself." )
   ENDIF
   IF hb_HHasKey( hParts, "PAGE" )
      cPage := PageArg( hParts[ "PAGE" ], .T. )
   ENDIF
   nBefore := LastRec()
   NeedExclusive( hTab )
   TRY
      DO CASE
      CASE lSdf
         __dbSDF( .F., cFile, {},,,,, .F., iif( cPage == NIL, hTab[ "page" ], cPage ) )
      CASE lDelim
         __dbDelim( .F., cFile,, {},,,,, .F., iif( cPage == NIL, hTab[ "page" ], cPage ) )
      CASE Lower( DbuExt( cFile ) ) == ".dbf"
         IF cPage == NIL
            cPage := DbuDetectPage( cFile )
            cPage := iif( cPage == "", DbuGuessPage( cFile ), cPage )
         ENDIF
         __dbApp( cFile, {},,,,, .F., DbuDetectDriver( cFile ),, iif( cPage == "", hTab[ "page" ], cPage ) )
      OTHERWISE
         hRet := FromCsv( cFile, cPage, hParts, hTab, NIL, hCtx )
      ENDCASE
   FINALLY
      hStep := UndoStep( hTab, "APPEND FROM " + DbuFileName( cFile ) )
      DbuUndoAppended( hStep, nBefore + 1, LastRec() )
      DbuUndoKeep( hTab[ "undo" ], hStep )
      hTab[ "changed" ] := .T.
      Share( hTab )
   END
   Say( hCtx, "Records added: " + Num( LastRec() - nBefore ) )
   CsvNotes( hRet, hTab, hCtx )

   RETURN

STATIC FUNCTION FromCsv( cFile, cPage, hParts, hTab, aMap, hCtx )

   RETURN DbuCsvImport( cFile, { "page" => hTab[ "page" ], "from" => iif( cPage == NIL, iif( DbuIsUtf8( cFile ), "UTF8", "CSWIN" ), cPage ), ;
      "sep" => SepArg( hParts, DbuCsvSep( cFile ) ), "header" => .T., "map" => aMap, "progress" => {| n | Progress( n ) } } )

/* What did not go right in a CSV file. */
STATIC PROCEDURE CsvNotes( hRet, hTab, hCtx )

   LOCAL cNames := ""

   IF hRet == NIL
      RETURN
   ENDIF
   IF ! Empty( hRet[ "unknown" ] )
      AEval( hRet[ "unknown" ], {| c | cNames += iif( cNames == "", "", ", " ) + hb_Translate( c, hTab[ "page" ], DBU_PAGE ) } )
      Say( hCtx, "WARNING: columns that the table does not have: " + cNames )
   ENDIF
   IF hRet[ "loss" ] > 0
      Say( hCtx, "WARNING: values that did not fit in the fields: " + Num( hRet[ "loss" ] ) + ", the first one is in the record " + ;
         Num( hRet[ "first" ][ 1 ] ) + ", field " + hRet[ "first" ][ 2 ] )
   ENDIF

   RETURN

/* CREATE table FROM file.csv: the structure is guessed. */
STATIC PROCEDURE CmdCreate( cRest, hCtx )

   LOCAL hParts := CmdParts( cRest, { { "FROM", TAKE_ONE }, { "PAGE", TAKE_ONE }, { "SEPARATOR", TAKE_ONE } } ), cFile, cFrom, cPage, aStruct, aMap := {}, hRet, hTab, n

   MustHave( hParts, "FROM", "CREATE table FROM file.csv" )
   cFrom := FileArg( hParts[ "FROM" ], ".csv" )
   IF ! File( cFrom )
      CmdFail( "The file does not exist: " + cFrom )
   ENDIF
   cPage := iif( hb_HHasKey( hParts, "PAGE" ), PageArg( hParts[ "PAGE" ], .T. ), iif( DbuIsUtf8( cFrom ), "UTF8", "CSWIN" ) )
   aStruct := DbuCsvStruct( cFrom, cPage, "CSWIN", SepArg( hParts, DbuCsvSep( cFrom ) ), .T. )
   cFile := NewFile( hParts[ "" ], ".dbf", hCtx )
   DbuCreate( cFile, aStruct, "DBFCDX", "CSWIN" )
   OpenTable( cFile, "CSWIN", NIL, "DBFCDX" )
   hTab := Table()
   FOR n := 1 TO Len( aStruct )
      AAdd( aMap, n )
   NEXT
   NeedExclusive( hTab )
   TRY
      hRet := FromCsv( cFrom, cPage, hParts, hTab, aMap, hCtx )
   FINALLY
      Share( hTab )
   END
   Say( hCtx, "Created: " + cFile + ", fields: " + Num( Len( aStruct ) ) + ", records: " + Num( LastRec() ) )
   CsvNotes( hRet, hTab, hCtx )
   dbGoTop()

   RETURN

/* CONVERT TO page: the texts of the table go to another code page. */
STATIC PROCEDURE CmdConvert( cRest, hTab )

   LOCAL hParts := CmdParts( cRest, { { "TO", TAKE_ONE } } ), cTo

   NoLead( hParts )
   MustHave( hParts, "TO", "CONVERT TO CP1250" )
   cTo := PageArg( hParts[ "TO" ], .F. )
   IF cTo == hTab[ "page" ]
      CmdFail( "The table already is in this code page." )
   ENDIF
   RebuildTable( hTab, NIL, cTo )
   IF ! hTab[ "page" ] == cTo
      CmdFail( "The table was left unchanged." )
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Scripts                                                             */
/* ------------------------------------------------------------------ */

/* ASSERT condition [, text]: a check; when it fails, the script ends. */
STATIC PROCEDURE CmdAssert( cRest )

   LOCAL aItems := CmdList( cRest )

   IF Len( aItems ) == 0
      CmdFail( "Write: ASSERT condition [, text]" )
   ENDIF
   IF ! Eval( Block( aItems[ 1 ], "L" ) )
      CmdFail( "The check failed: " + iif( Len( aItems ) > 1, DbuText( Eval( Block( aItems[ 2 ] ) ) ), aItems[ 1 ] ) )
   ENDIF

   RETURN

/* DO script [WITH parameter, ...], DO script FILES mask */
STATIC PROCEDURE CmdDo( cRest, hCtx )

   LOCAL hParts := CmdParts( cRest, { { "WITH", TAKE_REST }, { "FILES", TAKE_ONE } } ), cFile := FileArg( hParts[ "" ], ".rts" ), aParams := {}, cMask, aFiles

   IF hb_HHasKey( hParts, "WITH" )
      AEval( CmdList( hParts[ "WITH" ] ), {| c | AAdd( aParams, FileArg( c ) ) } )
   ENDIF
   IF ! hb_HHasKey( hParts, "FILES" )
      CmdScript( cFile, aParams, hCtx )
      RETURN
   ENDIF
   cMask := FileArg( hParts[ "FILES" ] )
   aFiles := {}
   AEval( Directory( cMask ), {| a | AAdd( aFiles, DbuPath( cMask ) + a[ F_NAME ] ) } )
   ASort( aFiles )
   IF Len( aFiles ) == 0
      CmdFail( "No file matches the mask: " + cMask )
   ENDIF
   FOR EACH cMask IN aFiles
      IF ! hCtx[ "quit" ]
         CmdScript( cFile, Joined( { cMask }, aParams ), hCtx )
      ENDIF
   NEXT

   RETURN

STATIC FUNCTION Joined( aOne, aTwo )

   AEval( aTwo, {| x | AAdd( aOne, x ) } )

   RETURN aOne

/* The commands of a script: { { text, number of the line } }. A semicolon
   at the end of a line continues it on the next one. */
FUNCTION CmdLines( cText )

   LOCAL aOut := {}, cLine, cWhole := "", nFirst := 0, n := 0

   FOR EACH cLine IN DbuSplit( StrTran( cText, Chr( 13 ) ), Chr( 10 ) )
      n++
      cLine := CmdBare( cLine )
      nFirst := iif( cWhole == "", n, nFirst )
      IF Right( cLine, 1 ) == ";"
         cWhole += RTrim( Left( cLine, Len( cLine ) - 1 ) ) + " "
      ELSE
         IF ! AllTrim( cWhole + cLine ) == ""
            AAdd( aOut, { cWhole + cLine, nFirst } )
         ENDIF
         cWhole := ""
      ENDIF
   NEXT
   IF ! AllTrim( cWhole ) == ""
      AAdd( aOut, { AllTrim( cWhole ), nFirst } )
   ENDIF

   RETURN aOut

/* Puts the parameters into a line: %1 to %9, %% is a percent sign. */
FUNCTION CmdParams( cLine, aParams )

   LOCAL cOut := "", n := 1, c, cNext

   DO WHILE n <= Len( cLine )
      c := SubStr( cLine, n, 1 )
      cNext := SubStr( cLine, n + 1, 1 )
      IF c == "%" .AND. cNext == "%"
         cOut += "%"
         n++
      ELSEIF c == "%" .AND. ! cNext == "" .AND. cNext $ "123456789"
         IF Val( cNext ) > Len( aParams )
            CmdFail( "The script expects the parameter %" + cNext + ", it got only " + Num( Len( aParams ) ) + "." )
         ENDIF
         cOut += aParams[ Val( cNext ) ]
         n++
      ELSE
         cOut += c
      ENDIF
      n++
   ENDDO

   RETURN cOut

/* Runs a script; the first error ends it. The error then knows the line. */
PROCEDURE CmdScript( cFile, aParams, hCtx )

   LOCAL cText, aLine, oError

   IF ! File( cFile )
      CmdFail( "The script does not exist: " + cFile )
   ENDIF
   IF hCtx[ "depth" ] >= 10
      CmdFail( "The scripts call each other in a circle: " + cFile )
   ENDIF
   cText := hb_MemoRead( cFile )
   cText := iif( DbuIsUtf8( cFile ), hb_UTF8ToStr( iif( Left( cText, 3 ) == Chr( 239 ) + Chr( 187 ) + Chr( 191 ), SubStr( cText, 4 ), cText ) ), ;
      hb_Translate( cText, "CSWIN", DBU_PAGE ) )
   hCtx[ "depth" ]++
   TRY
      FOR EACH aLine IN CmdLines( cText )
         TRY
            CmdRun( CmdParams( aLine[ 1 ], aParams ), hCtx )
         CATCH oError
            IF ! hb_HHasKey( hCtx, "place" ) .OR. hCtx[ "place" ] == NIL
               hCtx[ "place" ] := DbuFileName( cFile ) + ", line " + Num( aLine[ 2 ] ) + ": " + aLine[ 1 ]
            ENDIF
            Throw( oError )
         END
         IF hCtx[ "quit" ]
            EXIT
         ENDIF
      NEXT
   FINALLY
      hCtx[ "depth" ]--
   END

   RETURN

/* ------------------------------------------------------------------ */
/* Help                                                                */
/* ------------------------------------------------------------------ */

FUNCTION CmdHelp()

   RETURN { ;
      "USE table [ALIAS a] [PAGE CP852]   opens a table, USE alone closes it", ;
      "SELECT alias   CLOSE [ALL]   VIEW view.rtv   CD folder", ;
      "LIST [expressions] [scope]   DISPLAY   LIST STRUCTURE, INDEXES, TABLES", ;
      "GO TOP, BOTTOM, number   SKIP [n]   SEEK key   LOCATE FOR   CONTINUE", ;
      "SET FILTER TO [condition]   SET ORDER TO [index]   SET DELETED ON|OFF", ;
      "REPLACE field WITH value [, field WITH value] [scope]", ;
      "APPEND BLANK   APPEND FROM file (.dbf, .csv, SDF, DELIMITED)", ;
      "DELETE [scope]   RECALL [scope]   PACK   ZAP   UNDO [n]   REDO [n]", ;
      "COUNT [scope]   SUM expressions [scope]   AVERAGE expressions [scope]", ;
      "STATISTICS field [scope]   FREQUENCY field [scope] [TOP n]", ;
      "DUPLICATES ON field [, field] [NOCASE] [scope] [DELETE]", ;
      "COPY TO file [FIELDS field, field] [scope] [PAGE p]   (.dbf, .csv)", ;
      "   .xlsx, .html, .json, .sql also: TITLE text, DIALECT MYSQL|MSSQL", ;
      "PRINT [columns] [scope] TO x.pdf or TO PRINTER [name] [TITLE text]", ;
      "   [GROUP expression] [TOTAL columns] [LANDSCAPE]", ;
      "COPY STRUCTURE TO file   SORT TO file ON field[/D]   CONVERT TO p", ;
      "CREATE table FROM file.csv", ;
      "INDEX ON expression TAG name [FOR condition] [UNIQUE] [DESCENDING]   REINDEX", ;
      "? expressions   variable = expression   DO script [WITH a, b] [FILES mask]", ;
      "ASSERT condition [, text]   QUIT", ;
      "Scope: FOR condition, WHILE condition, NEXT n, RECORD n, ALL, REST" }
