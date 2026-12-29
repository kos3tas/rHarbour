/*
 * dbuui.prg - the DBU table manager: windows, messages and dialogs.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "directry.ch"
#include "error.ch"
#include "fileio.ch"
#include "dbu.ch"

/* ------------------------------------------------------------------ */
/* Screen                                                              */
/* ------------------------------------------------------------------ */

/* Where the texts of the program go when it runs without a screen. */
STATIC s_bQuiet := NIL

/* Runs the program without a screen: messages go to the block, questions
   get the answer "no". */
FUNCTION Quiet( bOut )

   IF bOut != NIL
      s_bQuiet := bOut
   ENDIF

   RETURN s_bQuiet != NIL

/* The bottom line of the screen, whichever window is current. */
PROCEDURE Status( cText )

   LOCAL nWin, nRow, nCol

   IF s_bQuiet != NIL
      RETURN
   ENDIF
   nWin := WSelect()
   WSelect( 0 )
   nRow := Row()
   nCol := Col()
   DispOutAt( MaxRow(), 0, PadR( " " + cText, MaxCol() + 1 ), CLR_BAR )
   SetPos( nRow, nCol )
   WSelect( nWin )

   RETURN

/* Progress of a long operation; called from the data part, which may have
   switched the program to the code page of the table. */
PROCEDURE Progress( nDone, nAll )

   LOCAL cPage := hb_SetCodepage( DBU_PAGE )

   Status( "Processed " + LTrim( Str( nDone ) ) + iif( nAll == NIL, "", " of " + LTrim( Str( nAll ) ) ) + " records" )
   hb_SetCodepage( cPage )

   RETURN

/* A window in the middle of the screen with a frame and a title. */
FUNCTION Window( nRows, nCols, cTitle, cColor )

   LOCAL nTop, nLeft

   WSelect( 0 )
   nRows := Min( nRows, MaxRow() - 4 )
   nCols := Min( nCols, MaxCol() - 5 )
   nTop := Int( ( MaxRow() - nRows - 1 ) / 2 )
   nLeft := Int( ( MaxCol() - nCols - 1 ) / 2 )
   WSetShadow( 8 )
   WOpen( nTop, nLeft, nTop + nRows + 1, nLeft + nCols + 1, .T. )
   SetColor( cColor )
   CLS
   WBox( 1 )
   IF ! Empty( cTitle )
      cTitle := " " + Left( cTitle, nCols - 4 ) + " "
      DispOutAt( -1, Int( ( nCols - Len( cTitle ) ) / 2 ), cTitle )
   ENDIF
   SetPos( 0, 0 )

   RETURN WSelect()

/* ------------------------------------------------------------------ */
/* Messages and errors                                                 */
/* ------------------------------------------------------------------ */

PROCEDURE Message( cText, lError )

   LOCAL nWin

   IF s_bQuiet != NIL
      Eval( s_bQuiet, StrTran( cText, ";", " " ) )
      RETURN
   ENDIF
   nWin := WSelect()
   WSelect( 0 )
   Alert( cText, { " OK " }, iif( lError == .T., CLR_ERROR, "W+/BG" ) )
   WSelect( nWin )

   RETURN

/* A question; "No" is offered first when the step cannot be undone. */
FUNCTION Ask( cText, lDanger )

   LOCAL nWin, nAnswer

   IF s_bQuiet != NIL
      Eval( s_bQuiet, StrTran( cText, ";", " " ) )
      RETURN .F.
   ENDIF
   nWin := WSelect()
   WSelect( 0 )
   IF lDanger == .T.
      nAnswer := Alert( cText, { " No ", " Yes " }, CLR_ERROR )
      nAnswer := iif( nAnswer == 2, 1, 2 )
   ELSE
      nAnswer := Alert( cText, { " Yes ", " No " }, "W+/BG" )
   ENDIF
   WSelect( nWin )

   RETURN nAnswer == 1

/* Runs a step of the program. An error shows a message, goes to the log,
   closes the windows of the step and returns .F. cAction: what the step
   does, in the words of the user. */
FUNCTION Guard( bStep, cAction )

   LOCAL oError, nWin := WSelect(), lOk := .F., cPage := hb_SetCodepage(), bOld := ErrorBlock(), aStack := {}

   TRY
      ErrorBlock( {| e | aStack := DbuCallStack( 2 ), Break( e ) } )
      Eval( bStep )
      lOk := .T.
   CATCH oError
      ErrorBlock( bOld )
      hb_SetCodepage( cPage )
      DO WHILE WSelect() > nWin
         WClose()
      ENDDO
      ShowError( oError, cAction, aStack )
   END
   ErrorBlock( bOld )

   RETURN lOk

/* The window of an error: what happened and why, with the details on
   request. The same goes to the log. */
PROCEDURE ShowError( oError, cAction, aStack )

   LOCAL cText := ErrorText( oError ), aLines, nWin := WSelect(), cTitle, cLog, aShow

   cAction := iif( cAction == NIL, "", cAction )
   aLines := DbuErrorLines( oError, cAction, aStack )
   cLog := LogError( cText, aLines )
   cTitle := iif( cAction == "", "Error", cAction + ": failed" )
   WSelect( 0 )
   IF Alert( cTitle + ";;" + cText, { " OK ", " Details " }, CLR_ERROR ) == 2
      aShow := {}
      AEval( DbuSplit( cText, ";" ), {| c | AAdd( aShow, c ) } )
      AAdd( aShow, "" )
      AEval( aLines, {| c | AAdd( aShow, c ) } )
      AAdd( aShow, "" )
      AAdd( aShow, iif( cLog == "", "The log cannot be written.", "Written in the log " + cLog ) )
      ShowText( "Details of the error", FoldLines( aShow, MaxCol() - 9 ) )
   ENDIF
   WSelect( nWin )

   RETURN

/* Cuts long lines so that nothing is lost at the edge of the window. */
FUNCTION FoldLines( aLines, nWidth )

   LOCAL aOut := {}, cLine

   FOR EACH cLine IN aLines
      DO WHILE Len( cLine ) > nWidth
         AAdd( aOut, Left( cLine, nWidth ) )
         cLine := "     " + SubStr( cLine, nWidth + 1 )
      ENDDO
      AAdd( aOut, cLine )
   NEXT

   RETURN aOut

/* Writes an error to the log; returns the name of the log, "" when no
   place for it can be written. */
FUNCTION LogError( cText, aLines )

   LOCAL cFile, cTitle := StrTran( cText, ";", " " )

   FOR EACH cFile IN LogFiles()
      IF DbuLogWrite( cFile, cTitle, aLines )
         RETURN cFile
      ENDIF
   NEXT

   RETURN ""

/* The places of the log: beside the program, else the temporary folder. */
STATIC FUNCTION LogFiles()

   LOCAL cName := Lower( AppName() ) + ".log", cTemp := GetEnv( "TEMP" )

   IF cTemp == ""
      cTemp := iif( hb_OSPathSeparator() == "/", "/tmp", "." )
   ENDIF

   RETURN { hb_DirBase() + cName, cTemp + hb_OSPathSeparator() + cName }

/* The errors written down so far, the last ones first on the screen. */
PROCEDURE ShowLog()

   LOCAL cFile, cText, aLines, nHandle, nSize

   FOR EACH cFile IN LogFiles()
      IF File( cFile )
         nHandle := FOpen( cFile, FO_READ + FO_SHARED )
         IF nHandle != F_ERROR
            /* The end of a long log is enough. */
            nSize := FSeek( nHandle, 0, FS_END )
            FSeek( nHandle, Max( 0, nSize - 30000 ), FS_SET )
            cText := Space( 30000 )
            nSize := FRead( nHandle, @cText, 30000 )
            cText := Left( cText, nSize )
            FClose( nHandle )
            aLines := DbuSplit( StrTran( hb_UTF8ToStr( cText ), Chr( 13 ) ), Chr( 10 ) )
            ShowText( "Error log", FoldLines( LastFirst( aLines, cFile ), MaxCol() - 9 ) )
            RETURN
         ENDIF
      ENDIF
   NEXT
   Message( "The log is empty, no error has happened yet." )

   RETURN

STATIC FUNCTION LastFirst( aLines, cFile )

   LOCAL aOut := { "File " + cFile, "" }, n, nEnd := Len( aLines ), i

   FOR n := Len( aLines ) TO 1 STEP -1
      IF Left( aLines[ n ], 4 ) == "=== "
         FOR i := n TO nEnd
            AAdd( aOut, aLines[ i ] )
         NEXT
         nEnd := n - 1
      ENDIF
   NEXT

   RETURN aOut

/* What an error means, for the user; ";" divides the lines. */
FUNCTION ErrorText( oError )

   LOCAL cText := "", cFile := DbuText( oError:FileName ), hFile, cOper := Left( DbuText( oError:Operation ), 60 )

   IF ! cFile == ""
      cText := Right( cFile, 60 ) + ";"
      hFile := DbuInspect( cFile )
   ENDIF
   DO CASE
   CASE oError:OsCode == 2 .OR. oError:OsCode == 3
      IF hFile != NIL .AND. Lower( DbuExt( cFile ) ) $ ".fpt.dbt"
         RETURN cText + "The table has memo fields, but there is no memo file beside it.;Copy it to the table."
      ENDIF
      RETURN cText + "The file or folder does not exist."
   CASE oError:OsCode == 32 .OR. oError:OsCode == 33 .OR. oError:OsCode == 11
      RETURN cText + "Another program is using the file."
   CASE oError:OsCode == 5 .OR. oError:OsCode == 13
      RETURN cText + "Access to the file is denied (rights, or another program holds it)."
   CASE oError:OsCode == 112 .OR. oError:OsCode == 28
      RETURN cText + "There is no space on the disk."
   CASE hFile != NIL .AND. ( oError:GenCode == EG_READ .OR. oError:GenCode == EG_CORRUPTION .OR. oError:GenCode == EG_OPEN )
      RETURN cText + FileFault( cFile, hFile )
   ENDCASE

   SWITCH oError:GenCode
   CASE EG_NOVAR
      IF hFile != NIL .AND. Lower( DbuExt( cFile ) ) $ ".cdx.ntx.idx"
         RETURN cText + "The index belongs to another table, it uses the field " + cOper + ",;which this table does not have."
      ENDIF
      cText += "The field or variable " + cOper + " does not exist."
      EXIT
   CASE EG_NOALIAS
      cText += "The table " + cOper + " is not open."
      EXIT
   CASE EG_NOFUNC
      cText += "The function " + cOper + " does not exist."
      EXIT
   CASE EG_SYNTAX
      cText += "The expression is written wrongly" + iif( cOper == "" .OR. cOper == "&", ".", ": " + cOper )
      EXIT
   CASE EG_ARG
      cText += "A value has an unsuitable type" + iif( cOper == "", ".", " (operation " + cOper + ")." )
      EXIT
   CASE EG_ZERODIV
      cText += "Division by zero."
      EXIT
   CASE EG_DATATYPE
      cText += "The value has another type than the field."
      EXIT
   CASE EG_DATAWIDTH
      cText += "The value does not fit in the field."
      EXIT
   CASE EG_CREATE
      cText += "The file cannot be created."
      EXIT
   CASE EG_WRITE
      cText += "Writing to the file failed."
      EXIT
   CASE EG_UNLOCKED
      cText += "The record is not locked for writing."
      EXIT
   CASE EG_READONLY
      cText += "The table is read-only."
      EXIT
   CASE EG_SHARED
      cText += "The table must be open exclusively."
      EXIT
   CASE EG_LOCK
   CASE EG_APPENDLOCK
      cText += "Another program holds the record now."
      EXIT
   DEFAULT
      cText += oError:Description + iif( cOper == "", "", ": " + cOper )
   END

   RETURN cText + ";(" + DbuText( oError:SubSystem ) + "/" + LTrim( Str( oError:SubCode ) ) + ")"

/* Why a file is no good as a table or an index. */
STATIC FUNCTION FileFault( cFile, hFile )

   LOCAL cExt := Lower( DbuExt( cFile ) ), cKind := hFile[ "kind" ], cIs, lIndex := cExt $ ".cdx.ntx.idx"
   LOCAL cWant := iif( lIndex, "an index", iif( cExt $ ".fpt.dbt", "a memo file", "a DBF table" ) )

   SWITCH cKind
   CASE "missing"
      RETURN "The file does not exist."
   CASE "folder"
      RETURN "It is a folder, not a file."
   CASE "locked"
      RETURN "The file cannot be read, another program holds it or rights are missing."
   CASE "empty"
      RETURN "The file is empty (0 bytes)."
   CASE "text"
      cIs := "a text file"
      EXIT
   CASE "xlsx"
      cIs := "an Excel workbook (XLSX)"
      EXIT
   CASE "xls"
      cIs := "an older Office document (XLS or DOC)"
      EXIT
   CASE "zip"
      cIs := "a ZIP archive"
      EXIT
   CASE "pdf"
      cIs := "a PDF document"
      EXIT
   CASE "sqlite"
      cIs := "an SQLite database"
      EXIT
   CASE "mdb"
      cIs := "an Access database"
      EXIT
   CASE "exe"
      cIs := "a program"
      EXIT
   CASE "image"
      cIs := "a picture"
      EXIT
   CASE "cdx"
   CASE "ntx"
      cIs := iif( lIndex, "", IndexKind( cKind ) )
      IF lIndex .AND. ! cExt == "." + cKind .AND. ! ( cExt == ".idx" .AND. cKind == "cdx" )
         cIs := IndexKind( cKind ) + ", a format other than the extension says"
      ENDIF
      EXIT
   CASE "fpt"
   CASE "dbt"
      cIs := iif( cExt $ ".fpt.dbt", "", "a memo file" )
      EXIT
   CASE "dbf"
      IF lIndex
         cIs := "a DBF table"
      ELSEIF hFile[ "fault" ] == "header"
         RETURN "The header of the table is damaged or incomplete."
      ELSEIF hFile[ "fault" ] == "smt"
         RETURN "The table has memos in the SMT format (driver SIXNSX or SIXCDX).;The program smt2fpt converts them to FPT."
      ELSEIF hFile[ "fault" ] == "field"
         RETURN "The description of fields in the table header is damaged;or a field has a type that rTab does not know."
      ENDIF
      EXIT
   DEFAULT
      RETURN "The contents are not " + cWant + ". The file is damaged or of another kind."
   END
   IF ! Empty( cIs )
      RETURN "This is not " + cWant + ", by its contents it is " + cIs + "." + ;
         iif( cKind == "text" .AND. cWant == "a DBF table", ";The menu File, New table from CSV loads a text.", "" )
   ENDIF
   IF lIndex
      RETURN "The index is damaged or incomplete. Create it again from the table."
   ENDIF

   RETURN "The file is damaged."

/* Compiles an expression over the current table. cTypes: the types that
   its value may have. Returns the block, NIL after a message. */
FUNCTION Compile( cExpr, cTypes )

   LOCAL bExpr, cType, cText, oError

   TRY
      bExpr := &( "{||" + cExpr + "}" )
      cType := ValType( Eval( bExpr ) )
   CATCH oError
      cText := "There is an error in the expression.;" + ErrorText( oError )
   END
   IF cText == NIL .AND. ! cType $ cTypes
      cText := iif( cTypes == "L", "The condition must have a logical value.", "The expression has a type that cannot be used here (" + cType + ")." )
   ENDIF
   IF cText != NIL
      Message( cText, .T. )
      RETURN NIL
   ENDIF

   RETURN bExpr

/* ------------------------------------------------------------------ */
/* Lists                                                               */
/* ------------------------------------------------------------------ */

/* A list to choose from; returns the number of the item, 0 after Esc. */
FUNCTION Choose( cTitle, aItems, nStart, cHint )

   LOCAL nWidth := Len( cTitle ) + 6, nRows := Len( aItems ), nItem, nOld := WSelect()

   IF nRows == 0
      RETURN 0
   ENDIF
   AEval( aItems, {| c | nWidth := Max( nWidth, Len( c ) + 2 ) } )
   nWidth := Min( nWidth, MaxColumn() - 5 )
   Window( nRows, nWidth, cTitle, CLR_LIST )
   Status( iif( cHint == NIL, "Arrows and letters select  Enter confirms  Esc back", cHint ) )
   nItem := AChoice( 0, 1, MaxRow(), MaxCol() - 1, aItems, .T.,, Max( 1, iif( nStart == NIL, 1, nStart ) ), ;
      Min( MaxRow(), Max( 0, iif( nStart == NIL, 1, nStart ) - 1 ) ) )
   WClose()
   WSelect( nOld )

   RETURN nItem

STATIC FUNCTION MaxColumn()

   LOCAL nWin := WSelect(), nCol

   WSelect( 0 )
   nCol := MaxCol()
   WSelect( nWin )

   RETURN nCol

/* The fields of the current table; returns the field number or 0. */
FUNCTION ChooseField( cTitle, nStart, cKinds )

   LOCAL aItems := {}, aNumbers := {}, aField, n, nItem

   FOR EACH aField IN dbStruct()
      n := HB_EnumIndex()
      IF cKinds == NIL .OR. DbuKind( aField[ 2 ] ) $ cKinds
         AAdd( aItems, PadR( aField[ 1 ], 11 ) + aField[ 2 ] + Str( aField[ 3 ], 6 ) + ;
            iif( aField[ 4 ] > 0, "," + LTrim( Str( aField[ 4 ] ) ), "" ) )
         AAdd( aNumbers, n )
      ENDIF
   NEXT
   nItem := Choose( cTitle, aItems, iif( nStart == NIL, 1, Max( 1, AScan( aNumbers, nStart ) ) ) )

   RETURN iif( nItem == 0, 0, aNumbers[ nItem ] )

/* A code page; lUtf8 offers UTF-8, too. Returns NIL after Esc. */
FUNCTION ChoosePage( cTitle, cNow, lUtf8 )

   LOCAL aPages := {}, aItems := {}, nItem, cId

   IF lUtf8 == .T.
      AAdd( aPages, "UTF8" )
      AAdd( aItems, PadR( "UTF8", 9 ) + "Unicode UTF-8" )
   ENDIF
   FOR EACH nItem IN { ;
      { "CSWIN",  "Czech Windows-1250" }, ;
      { "CS852",  "Czech CP852 (DOS)" }, ;
      { "CSKAM",  "Czech Kamenický" }, ;
      { "CSISO",  "Czech ISO 8859-2" }, ;
      { "CS852C", "Czech CP852, Clipper collation" }, ;
      { "SKWIN",  "Slovak Windows-1250" }, ;
      { "SK852",  "Slovak CP852 (DOS)" }, ;
      { "SKKAM",  "Slovak Kamenický" }, ;
      { "PLWIN",  "Polish Windows-1250" }, ;
      { "PL852",  "Polish CP852 (DOS)" }, ;
      { "DEWIN",  "German Windows-1252" }, ;
      { "DE850",  "German CP850 (DOS)" }, ;
      { "EN",     "no conversion (CP437)" } }
      AAdd( aPages, nItem[ 1 ] )
      AAdd( aItems, PadR( nItem[ 1 ], 9 ) + nItem[ 2 ] )
   NEXT
   FOR EACH cId IN ASort( hb_CdpList() )
      IF AScan( aPages, {| c | c == cId } ) == 0
         AAdd( aPages, cId )
         AAdd( aItems, cId )
      ENDIF
   NEXT
   nItem := Choose( cTitle, aItems, AScan( aPages, {| c | c == cNow } ) )

   RETURN iif( nItem == 0, NIL, aPages[ nItem ] )

/* ------------------------------------------------------------------ */
/* Files                                                               */
/* ------------------------------------------------------------------ */

/* Chooses an existing file with one of the extensions (".dbf"). The list
   shows the folders first. Returns NIL after Esc. */
FUNCTION ChooseFile( cTitle, aExt, cFolder )

   LOCAL aItems, aNames, aDir, a, nItem, cFile

   cFolder := iif( cFolder == NIL, "", cFolder )
   DO WHILE .T.
      aItems := { "<type a file name>", ".." + hb_OSPathSeparator() }
      aNames := { "", "" }
      aDir := ASort( Directory( cFolder + hb_OSFileMask(), "D" ),,, {| x, y | Lower( x[ F_NAME ] ) < Lower( y[ F_NAME ] ) } )
      FOR EACH a IN aDir
         IF "D" $ a[ F_ATTR ] .AND. ! Left( a[ F_NAME ], 1 ) == "."
            AAdd( aItems, a[ F_NAME ] + hb_OSPathSeparator() )
            AAdd( aNames, a[ F_NAME ] + hb_OSPathSeparator() )
         ENDIF
      NEXT
      FOR EACH a IN aDir
         IF ! "D" $ a[ F_ATTR ] .AND. AScan( aExt, {| c | c == Lower( DbuExt( a[ F_NAME ] ) ) } ) > 0
            AAdd( aItems, PadR( a[ F_NAME ], 28 ) + Str( a[ F_SIZE ], 12 ) + " B  " + DToC( a[ F_DATE ] ) + " " + Left( a[ F_TIME ], 5 ) )
            AAdd( aNames, a[ F_NAME ] )
         ENDIF
      NEXT
      /* The first file, or the first folder. */
      nItem := AScan( aNames, {| c | ! c == "" .AND. ! Right( c, 1 ) == hb_OSPathSeparator() } )
      nItem := Choose( cTitle + iif( cFolder == "", "", " - " + Right( cFolder, 40 ) ), aItems, iif( nItem == 0, 1, nItem ), ;
         "Enter opens a folder or a file  Esc back" )
      DO CASE
      CASE nItem == 0
         RETURN NIL
      CASE nItem == 1
         cFile := AskText( cTitle, "File", cFolder, 200 )
         IF cFile != NIL .AND. ! cFile == ""
            IF IsDirectory( cFile )
               cFolder := cFile + iif( Right( cFile, 1 ) $ "/\", "", hb_OSPathSeparator() )
            ELSE
               IF DbuExt( cFile ) == ""
                  cFile += aExt[ 1 ]
               ENDIF
               IF File( cFile )
                  RETURN cFile
               ENDIF
               Message( "The file does not exist.;" + Right( cFile, 60 ) )
            ENDIF
         ENDIF
      CASE nItem == 2
         cFolder := ParentFolder( cFolder )
      CASE Right( aNames[ nItem ], 1 ) == hb_OSPathSeparator()
         cFolder += aNames[ nItem ]
      OTHERWISE
         RETURN cFolder + aNames[ nItem ]
      ENDCASE
   ENDDO

   RETURN NIL

STATIC FUNCTION ParentFolder( cFolder )

   LOCAL cUp := ".." + hb_OSPathSeparator(), cName

   IF cFolder == "" .OR. Right( cFolder, 3 ) == cUp
      RETURN cFolder + cUp
   ENDIF
   cName := Left( cFolder, Len( cFolder ) - 1 )
   IF cName == "" .OR. Right( cName, 1 ) == ":"
      /* The root folder. */
      RETURN cFolder
   ENDIF

   RETURN DbuPath( cName )

/* The name of a file to write; asks before an existing one is
   overwritten. Returns NIL after Esc. */
FUNCTION AskNewFile( cTitle, cFile, cExt )

   DO WHILE .T.
      cFile := AskText( cTitle, "File", cFile, 200 )
      IF cFile == NIL .OR. cFile == ""
         RETURN NIL
      ENDIF
      IF DbuExt( cFile ) == ""
         cFile += cExt
      ENDIF
      IF IsOpen( cFile )
         Message( "This table is open here. Choose another name." )
      ELSEIF ! File( cFile ) .OR. Ask( "The file already exists. Overwrite it?;" + Right( cFile, 60 ), .T. )
         RETURN cFile
      ENDIF
   ENDDO

   RETURN NIL

/* ------------------------------------------------------------------ */
/* Small forms                                                         */
/* ------------------------------------------------------------------ */

/* One text; returns it without spaces at the ends, NIL after Esc. */
FUNCTION AskText( cTitle, cLabel, cValue, nLen )

   LOCAL GetList := {}, nOld := WSelect(), cText := PadR( iif( cValue == NIL, "", cValue ), nLen )

   Window( 3, 70, cTitle, CLR_FORM )
   Status( "Enter confirms  Esc back" )
   @ 1, 2 SAY cLabel GET cText PICTURE "@S" + LTrim( Str( 66 - Len( cLabel ) ) )
   IF ! Empty( cText )
      KEYBOARD Chr( K_END )
   ENDIF
   ReadForm( GetList )
   WClose()
   WSelect( nOld )

   RETURN iif( LastKey() == K_ESC, NIL, AllTrim( cText ) )

/* An expression over the current table, F2 inserts a field name. */
FUNCTION AskExpr( cTitle, cLabel, cValue, cTypes )

   LOCAL cText := cValue

   DO WHILE .T.
      cText := AskFields( cTitle, cLabel, cText )
      IF cText == NIL .OR. cText == "" .OR. Compile( cText, cTypes ) != NIL
         RETURN cText
      ENDIF
   ENDDO

   RETURN NIL

STATIC FUNCTION AskFields( cTitle, cLabel, cValue )

   LOCAL GetList := {}, nOld := WSelect(), cText := PadR( iif( cValue == NIL, "", cValue ), 250 )

   Window( 4, 72, cTitle, CLR_FORM )
   Status( "Enter confirms  F2 inserts a field  Esc back" )
   @ 0, 2 SAY cLabel
   @ 1, 2 GET cText PICTURE "@S68"
   @ 3, 2 SAY "F2 inserts the name of a field" COLOR "N/BG"
   ReadForm( GetList )
   WClose()
   WSelect( nOld )

   RETURN iif( LastKey() == K_ESC, NIL, AllTrim( cText ) )

/* READ where F2 inserts a field name into a text. */
PROCEDURE ReadForm( GetList )

   LOCAL bOld := SetKey( K_F2, {|| InsertField() } ), nCursor := SetCursor( SC_NORMAL )

   ReadModal( GetList )
   SetKey( K_F2, bOld )
   SetCursor( nCursor )

   RETURN

STATIC PROCEDURE InsertField()

   LOCAL oGet := GetActive(), nField, bOld, cName, n

   IF oGet == NIL .OR. ! oGet:Type == "C" .OR. ! Used()
      RETURN
   ENDIF
   bOld := SetKey( K_F2, NIL )
   nField := ChooseField( "Field" )
   SetKey( K_F2, bOld )
   IF nField > 0
      cName := FieldName( nField )
      FOR n := 1 TO Len( cName )
         oGet:Insert( SubStr( cName, n, 1 ) )
      NEXT
      oGet:Display()
   ENDIF
   hb_SetLastKey( 0 )

   RETURN

/* A text over the screen, for help and reports. */
PROCEDURE ShowText( cTitle, aLines )

   LOCAL nOld := WSelect(), nWidth := Len( cTitle ) + 6, nTop := 1, nKey, nRow

   AEval( aLines, {| c | nWidth := Max( nWidth, Len( c ) + 4 ) } )
   Window( Len( aLines ), nWidth, cTitle, CLR_LIST )
   Status( "Arrows scroll  Esc back" )
   DO WHILE .T.
      DispBegin()
      FOR nRow := 0 TO MaxRow()
         DispOutAt( nRow, 0, PadR( iif( nTop + nRow <= Len( aLines ), "  " + aLines[ nTop + nRow ], "" ), MaxCol() + 1 ) )
      NEXT
      DispEnd()
      nKey := WaitKey()
      DO CASE
      CASE nKey == K_DOWN .OR. nKey == K_MWBACKWARD
         nTop++
      CASE nKey == K_UP .OR. nKey == K_MWFORWARD
         nTop--
      CASE nKey == K_PGDN
         nTop += MaxRow()
      CASE nKey == K_PGUP
         nTop -= MaxRow()
      CASE nKey == K_ESC .OR. nKey == K_ENTER .OR. nKey == K_LBUTTONDOWN
         EXIT
      ENDCASE
      nTop := Max( 1, Min( nTop, Len( aLines ) - MaxRow() ) )
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN

/* A key or a mouse button pressed; moves and releases are left out. */
FUNCTION WaitKey()

   RETURN Inkey( 0, INKEY_KEYBOARD + INKEY_LDOWN + INKEY_MWHEEL )

STATIC FUNCTION IndexKind( cKind )

   RETURN iif( cKind == "ntx", "an ", "a " ) + Upper( cKind ) + " index"
