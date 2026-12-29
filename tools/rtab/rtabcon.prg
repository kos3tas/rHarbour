/*
 * rtabcon.prg - rTab: the command line under the tables and the run of
 * scripts without a screen.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "dbu.ch"

/* Lines of the output that are kept. */
#define OUT_MAX    5000

/* The output and the commands so far; the first line shown; .T. while the
   command line is open; the file of the output of a script. */
STATIC s_aOut := {}, s_aHistory := {}, s_nTop := 1, s_lOpen := .F., s_nLog := NIL

/* ------------------------------------------------------------------ */
/* On the screen                                                       */
/* ------------------------------------------------------------------ */

/* The rows that the command line takes from the tables. */
FUNCTION ConsoleRows()

   RETURN iif( s_lOpen, Min( 12, Int( MaxRow() / 2 ) ), 0 )

/* The command line. bPaint draws the tables above it, cFirst is a command
   to begin with. Returns .F. after
   the command QUIT, which ends the program. */
FUNCTION Console( bPaint, cFirst )

   LOCAL hCtx, cLine, bRun

   hCtx := { "out" => {| c | AddLine( c ) }, "batch" => .F., "quit" => .F., "depth" => 0, "place" => NIL, "progress" => {| n | MayStop( n ) } }
   s_lOpen := .T.
   IF Len( s_aOut ) == 0
      AddLine( "Commands as in FoxPro, for example LIST NEXT 5. HELP shows the list." )
   ENDIF
   Eval( bPaint )
   ShowOutput()
   bRun := {|| CmdRun( cLine, hCtx ) }
   DO WHILE ! hCtx[ "quit" ] .AND. ( cLine := iif( cFirst == NIL, ReadLine(), cFirst ) ) != NIL
      cFirst := NIL
      IF ! cLine == ""
         IF Len( s_aHistory ) == 0 .OR. ! ATail( s_aHistory ) == cLine
            AAdd( s_aHistory, cLine )
         ENDIF
         AddLine( "> " + cLine )
         hCtx[ "place" ] := NIL
         RunLine( bRun, cLine, hCtx )
         SetCursor( SC_NONE )
         IF ! hCtx[ "quit" ]
            Eval( bPaint )
            ShowOutput()
         ENDIF
      ENDIF
   ENDDO
   s_lOpen := .F.

   RETURN ! hCtx[ "quit" ]

/* Runs a command; an error goes to the output and to the log. */
STATIC FUNCTION RunLine( bRun, cLine, hCtx )

   LOCAL oError, bOld := ErrorBlock(), aStack := {}, cPage := hb_SetCodepage(), nWin := iif( Quiet(), 0, WSelect() ), lOk := .F.

   TRY
      ErrorBlock( {| e | aStack := DbuCallStack( 2 ), Break( e ) } )
      Eval( bRun )
      lOk := .T.
   CATCH oError
      ErrorBlock( bOld )
      hb_SetCodepage( cPage )
      IF ! Quiet()
         DO WHILE WSelect() > nWin
            WClose()
         ENDDO
      ENDIF
      IF hCtx[ "place" ] != NIL
         Eval( hCtx[ "out" ], "ERROR: " + hCtx[ "place" ] )
      ENDIF
      Eval( hCtx[ "out" ], iif( hCtx[ "place" ] == NIL, "ERROR: ", "   " ) + CmdErrorText( oError ) )
      IF Quiet() .OR. ! DbuText( oError:SubSystem ) == "RTAB"
         LogError( CmdErrorText( oError ), DbuErrorLines( oError, iif( hCtx[ "place" ] == NIL, cLine, hCtx[ "place" ] ), aStack ) )
      ENDIF
   END
   ErrorBlock( bOld )

   RETURN lOk

/* Esc stops a long walk over the records. */
STATIC PROCEDURE MayStop( nDone )

   Progress( nDone )
   IF Inkey() == K_ESC
      CmdFail( "Interrupted with the Esc key." )
   ENDIF

   RETURN

STATIC PROCEDURE AddLine( cText )

   LOCAL aRest, n

   FOR EACH cText IN DbuSplit( cText, Chr( 10 ) )
      AAdd( s_aOut, cText )
   NEXT
   IF Len( s_aOut ) > OUT_MAX * 2
      aRest := {}
      FOR n := Len( s_aOut ) - OUT_MAX + 1 TO Len( s_aOut )
         AAdd( aRest, s_aOut[ n ] )
      NEXT
      s_aOut := aRest
   ENDIF
   s_nTop := Max( 1, Len( s_aOut ) - PageRows() + 1 )

   RETURN

/* The rows for the output: without the title and the line to write in. */
STATIC FUNCTION PageRows()

   RETURN Max( 1, ConsoleRows() - 2 )

STATIC PROCEDURE ShowOutput()

   LOCAL nRow, nFirst := MaxRow() - ConsoleRows(), nLast := Min( Len( s_aOut ), s_nTop + PageRows() - 1 ), cTitle

   cTitle := " Commands " + iif( Table() == NIL, "", "for " + Table()[ "alias" ] + " " ) + iif( Len( s_aOut ) > PageRows(), "  lines " + LTrim( Str( s_nTop ) ) + "-" + LTrim( Str( nLast ) ) + " z " + LTrim( Str( Len( s_aOut ) ) ), "" )
   WSelect( 0 )
   DispBegin()
   DispOutAt( nFirst, 0, PadR( cTitle, MaxCol() + 1 ), CLR_BAR )
   FOR nRow := 1 TO PageRows()
      DispOutAt( nFirst + nRow, 0, PadR( iif( s_nTop + nRow - 1 <= Len( s_aOut ), s_aOut[ Min( s_nTop + nRow - 1, Len( s_aOut ) ) ], "" ), MaxCol() + 1 ), "W/N" )
   NEXT
   DispEnd()
   Status( "Enter runs  " + Chr( 24 ) + Chr( 25 ) + " history  PgUp PgDn output  Tab field  F1 commands  Esc back" )

   RETURN

/* Reads a line; NIL after Esc on an empty one. */
STATIC FUNCTION ReadLine()

   LOCAL cText := "", nPos := 1, nKey, nHistory := Len( s_aHistory ) + 1, nLeft := 1, nWidth, nRow := MaxRow() - 1, cHelp

   SetCursor( SC_NORMAL )
   DO WHILE .T.
      nWidth := MaxCol() - 2
      nLeft := Max( nPos - nWidth + 1, Min( nLeft, nPos ) )
      DispBegin()
      DispOutAt( nRow, 0, "> " + PadR( SubStr( cText, nLeft ), nWidth + 1 ), "W+/N" )
      SetPos( nRow, 2 + nPos - nLeft )
      DispEnd()
      nKey := WaitKey()
      DO CASE
      CASE nKey == K_ENTER
         EXIT
      CASE nKey == K_ESC .OR. nKey == K_F11
         IF cText == "" .OR. nKey == K_F11
            cText := NIL
            EXIT
         ENDIF
         cText := ""
         nPos := 1
      CASE nKey == K_LEFT
         nPos := Max( 1, nPos - 1 )
      CASE nKey == K_RIGHT
         nPos := Min( Len( cText ) + 1, nPos + 1 )
      CASE nKey == K_HOME
         nPos := 1
      CASE nKey == K_END
         nPos := Len( cText ) + 1
      CASE nKey == K_BS
         IF nPos > 1
            nPos--
            cText := Stuff( cText, nPos, 1, "" )
         ENDIF
      CASE nKey == K_DEL
         cText := Stuff( cText, nPos, 1, "" )
      CASE nKey == K_CTRL_Y
         cText := ""
         nPos := 1
      CASE nKey == K_UP .OR. nKey == K_DOWN
         nHistory := Max( 1, Min( Len( s_aHistory ) + 1, nHistory + iif( nKey == K_UP, -1, 1 ) ) )
         cText := iif( nHistory > Len( s_aHistory ), "", s_aHistory[ Min( nHistory, Max( 1, Len( s_aHistory ) ) ) ] )
         nPos := Len( cText ) + 1
      CASE nKey == K_PGUP .OR. nKey == K_MWFORWARD
         Scroll( - iif( nKey == K_PGUP, PageRows() - 1, 3 ) )
      CASE nKey == K_PGDN .OR. nKey == K_MWBACKWARD
         Scroll( iif( nKey == K_PGDN, PageRows() - 1, 3 ) )
      CASE nKey == K_TAB
         Complete( @cText, @nPos )
      CASE nKey == K_F1
         FOR EACH cHelp IN CmdHelp()
            AddLine( cHelp )
         NEXT
         ShowOutput()
      CASE nKey >= 32 .AND. nKey <= 255 .AND. nKey != 127
         cText := Stuff( cText, nPos, 0, Chr( nKey ) )
         nPos++
      ENDCASE
   ENDDO
   SetCursor( SC_NONE )

   RETURN iif( cText == NIL, NIL, AllTrim( cText ) )

STATIC PROCEDURE Scroll( nBy )

   s_nTop := Max( 1, Min( Len( s_aOut ) - PageRows() + 1, s_nTop + nBy ) )
   ShowOutput()

   RETURN

/* Tab: completes the name of a field; more of them go to the output. */
STATIC PROCEDURE Complete( cText, nPos )

   LOCAL nFrom := nPos, cStart, aFound := {}, n, cList := "", cName, c

   DO WHILE nFrom > 1 .AND. ( c := SubStr( cText, nFrom - 1, 1 ), IsAlpha( c ) .OR. IsDigit( c ) .OR. c == "_" )
      nFrom--
   ENDDO
   cStart := Upper( SubStr( cText, nFrom, nPos - nFrom ) )
   IF Table() == NIL
      RETURN
   ENDIF
   FOR n := 1 TO FCount()
      IF Left( FieldName( n ), Len( cStart ) ) == cStart
         AAdd( aFound, FieldName( n ) )
         cList += FieldName( n ) + " "
      ENDIF
   NEXT
   IF Len( aFound ) == 0
      RETURN
   ENDIF
   /* The part that all of them begin with. */
   cName := aFound[ 1 ]
   FOR n := 2 TO Len( aFound )
      DO WHILE ! Left( aFound[ n ], Len( cName ) ) == cName
         cName := Left( cName, Len( cName ) - 1 )
      ENDDO
   NEXT
   IF Len( aFound ) > 1 .AND. cName == cStart
      AEval( FoldLines( { RTrim( cList ) }, MaxCol() ), {| x | AddLine( x ) } )
      ShowOutput()
      RETURN
   ENDIF
   cText := Left( cText, nFrom - 1 ) + cName + SubStr( cText, nPos )
   nPos := nFrom + Len( cName )

   RETURN

/* ------------------------------------------------------------------ */
/* Without a screen                                                    */
/* ------------------------------------------------------------------ */

/* .T. when the arguments ask for a run without a screen. */
FUNCTION IsBatch( aArgs )

   RETURN Len( aArgs ) > 0 .AND. Left( aArgs[ 1 ], 1 ) == "-"

/* rtab [-l file] -b script [parameters], rtab [-l file] -c command ...
   Returns the exit code: 0, 1 after an error, 2 for wrong arguments. */
FUNCTION RunBatch( aArgs )

   LOCAL n := 1, cScript, aParams := {}, aCommands := {}, hCtx, cItem, cBad, lOk := .T., cLog, cArg, cFail

   Quiet( {| c | BatchOut( c ) } )
   DO WHILE n <= Len( aArgs ) .AND. cBad == NIL
      cArg := Lower( aArgs[ n ] )
      DO CASE
      CASE ! ( cArg == "-l" .OR. cArg == "-b" .OR. cArg == "-c" )
         cBad := iif( cArg == "-h" .OR. cArg == "--help", "", "Unknown option " + aArgs[ n ] )
      CASE n == Len( aArgs )
         cBad := "After the option " + aArgs[ n ] + " something is missing."
      CASE cArg == "-l"
         cLog := aArgs[ ++n ]
      CASE cArg == "-c"
         AAdd( aCommands, aArgs[ ++n ] )
      OTHERWISE
         cScript := aArgs[ ++n ]
         DO WHILE ++n <= Len( aArgs )
            AAdd( aParams, aArgs[ n ] )
         ENDDO
      ENDCASE
      n++
   ENDDO
   IF cBad == NIL .AND. cScript == NIL .AND. Len( aCommands ) == 0
      cBad := "A script or a command is missing."
   ENDIF
   IF cBad != NIL
      IF ! cBad == ""
         BatchOut( cBad )
      ENDIF
      AEval( { "rtab [-l log] -b script.rts [parameters]   runs the commands of a file", ;
         'rtab [-l log] -c "command" [-c "command"]   runs commands', ;
         "The commands are described in docs/rtab.md, a short list: rtab -c HELP" }, {| c | BatchOut( c ) } )
      RETURN iif( cBad == "", 0, 2 )
   ENDIF
   IF cLog != NIL
      s_nLog := FCreate( cLog )
      IF s_nLog < 0
         s_nLog := NIL
         BatchOut( "The log cannot be written: " + cLog )
         RETURN 2
      ENDIF
   ENDIF

   hCtx := { "out" => {| c | BatchOut( c ) }, "batch" => .T., "quit" => .F., "depth" => 0, "place" => NIL, "progress" => NIL }
   FOR EACH cItem IN aCommands
      IF lOk .AND. ! hCtx[ "quit" ]
         lOk := RunLine( {|| CmdRun( cItem, hCtx ) }, cItem, hCtx )
      ENDIF
   NEXT
   IF lOk .AND. ! hCtx[ "quit" ] .AND. cScript != NIL
      cFail := iif( DbuExt( cScript ) == "" .AND. ! File( cScript ), cScript + ".rts", cScript )
      lOk := RunLine( {|| CmdScript( cFail, aParams, hCtx ) }, cFail, hCtx )
   ENDIF
   CLOSE DATABASES
   IF s_nLog != NIL
      FClose( s_nLog )
   ENDIF

   RETURN iif( lOk, 0, 1 )

STATIC PROCEDURE BatchOut( cText )

   QQOut( cText + hb_osNewLine() )
   IF s_nLog != NIL
      FWrite( s_nLog, hb_StrToUTF8( cText ) + hb_osNewLine() )
   ENDIF

   RETURN
