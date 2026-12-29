/*
 * The reference part of the help: commands, functions and classes.
 */

#define FN_NAME    1
#define FN_PARAMS  2
#define FN_RESULT  3
#define FN_TEXT    4
#define FN_PAGE    5
#define FN_SOURCE  6

MEMVAR aProblems, aIndex, hTargets, cRoot

STATIC s_hSource := { => }      // "txt:Strings" => { function, ... }
STATIC s_hFunction := { => }    // "ALLTRIM" => function
STATIC s_aClass := {}           // { name, parent, file, { { kind, text } } }

#define CRATES     "source/rharbour/crates/"

/* Url of a function, or an empty string. */
FUNCTION FunctionUrl( cName )

   cName := Upper( cName )
   IF cName $ s_hFunction
      RETURN s_hFunction[ cName ][ FN_PAGE ] + ".html#" + Lower( cName )
   ENDIF

   RETURN ""

/* Reads functions.txt and the PRG library and divides them among pages. */
PROCEDURE ReadLibrary( aPages )

   LOCAL hText := ReadDescriptions(), aFile, aPage, cSource, cKey, aFn, hUsed := { => }, cLine, nI

   ReadNatives()

   aFile := Directory( cRoot + CRATES + "rharbour-compiler/lib/*.prg" )
   ASort( aFile,,, {| a, b | a[ 1 ] < b[ 1 ] } )
   FOR EACH cLine IN aFile
      ReadPrg( CRATES + "rharbour-compiler/lib/" + cLine[ 1 ], Lower( cLine[ 1 ] ), hText )
   NEXT
   ReadPrg( CRATES + "rharbour-lsp/src/builtin.prg", "builtin.prg", hText )
   FOR EACH cKey IN hb_HKeys( hText )
      Problem( "library.txt: there is no function " + cKey )
   NEXT

   FOR EACH aPage IN aPages
      IF Left( aPage[ 1 ], 3 ) == "fn-"
         FOR EACH cSource IN hb_ATokens( aPage[ 3 ], "; " )
            IF ! cSource $ s_hSource
               Problem( "pages.txt: there is no source " + cSource )
               LOOP
            ENDIF
            hUsed[ cSource ] := .T.
            FOR nI := Len( s_hSource[ cSource ] ) TO 1 STEP -1
               aFn := s_hSource[ cSource ][ nI ]
               cKey := Upper( aFn[ FN_NAME ] )
               IF cKey $ s_hFunction
                  // in clip53.prg as well as in get.prg: the first one stays
                  hb_ADel( s_hSource[ cSource ], nI, .T. )
                  LOOP
               ENDIF
               aFn[ FN_PAGE ] := aPage[ 1 ]
               s_hFunction[ cKey ] := aFn
               hTargets[ aPage[ 1 ] + ".html#" + Lower( aFn[ FN_NAME ] ) ] := .T.
               AAdd( aIndex, { aFn[ FN_NAME ] + "()", "function", StrTran( aFn[ FN_TEXT ], "`", "" ), ;
                  aPage[ 1 ] + ".html#" + Lower( aFn[ FN_NAME ] ) } )
            NEXT
         NEXT
      ENDIF
   NEXT
   FOR EACH cKey IN hb_HKeys( s_hSource )
      IF ! cKey $ hUsed .AND. ! cKey == "prg:builtin.prg"
         Problem( "pages.txt: " + cKey + " is on no page" )
      ENDIF
   NEXT

   RETURN

STATIC PROCEDURE AddFunction( cSource, aFn )

   IF ! Right( aFn[ FN_TEXT ], 1 ) $ ".!?"
      aFn[ FN_TEXT ] += "."
   ENDIF
   IF ! cSource $ s_hSource
      s_hSource[ cSource ] := {}
   ENDIF
   AAdd( s_hSource[ cSource ], aFn )

   RETURN

/* functions.txt: Name( parameters ) -> result | description */
STATIC PROCEDURE ReadNatives()

   LOCAL cLine, cSection := "", nBar, nOpen, nArrow, cHead, lHeader := .T.

   FOR EACH cLine IN Lines( hb_MemoRead( cRoot + CRATES + "rharbour-lsp/src/functions.txt" ) )
      DO CASE
      CASE Empty( cLine )
         lHeader := .F.
      CASE Left( cLine, 1 ) == "#"
         IF ! lHeader
            cSection := AllTrim( SubStr( cLine, 2 ) )
         ENDIF
      OTHERWISE
         nBar := hb_At( " | ", cLine, Max( At( " -> ", cLine ), 1 ) )
         cHead := Left( cLine, nBar - 1 )
         nOpen := At( "(", cHead )
         nArrow := RAt( " -> ", cHead )
         IF nBar == 0 .OR. nOpen == 0 .OR. nArrow == 0
            Problem( "functions.txt: " + cLine )
         ELSEIF ! Left( cLine, 1 ) == "_"
            AddFunction( "txt:" + cSection, { Left( cHead, nOpen - 1 ), ;
               SubStr( cHead, nOpen, nArrow - nOpen ), SubStr( cHead, nArrow + 4 ), ;
               AllTrim( SubStr( cLine, nBar + 3 ) ), "", "" } )
         ENDIF
      ENDCASE
   NEXT

   RETURN

/* library.txt: { upper-case name => description } */
STATIC FUNCTION ReadDescriptions()

   LOCAL hText := { => }, cLine, nBar

   FOR EACH cLine IN Lines( hb_MemoRead( cRoot + "tools/help/library.txt" ) )
      nBar := At( " | ", cLine )
      IF nBar > 0 .AND. ! Left( cLine, 1 ) == "#"
         hText[ Upper( Left( cLine, nBar - 1 ) ) ] := AllTrim( SubStr( cLine, nBar + 3 ) )
      ENDIF
   NEXT

   RETURN hText

/* The public functions and classes of a source; a used description is
   removed from hText. */
STATIC PROCEDURE ReadPrg( cPath, cFile, hText )

   LOCAL aLine := Lines( hb_MemoRead( cRoot + cPath ) ), nI, cLine, cWord, cName, cParams, cResult, cText, nOpen, nNext

   nI := 1
   DO WHILE nI <= Len( aLine )
      cLine := aLine[ nI ]
      cWord := Upper( hb_TokenGet( cLine, 1, " " ) )
      IF Left( cLine, 1 ) $ " /*#" .OR. cLine == ""
         // not a definition
      ELSEIF cWord == "FUNCTION" .OR. cWord == "PROCEDURE"
         nNext := nI
         DO WHILE Right( RTrim( cLine ), 1 ) == ";" .AND. nNext < Len( aLine )
            cLine := RTrim( cLine )
            nNext++
            cLine := Left( cLine, Len( cLine ) - 1 ) + LTrim( aLine[ nNext ] )
         ENDDO
         cName := LTrim( SubStr( cLine, Len( cWord ) + 1 ) )
         nOpen := At( "(", cName )
         cParams := iif( nOpen > 0, SubStr( cName, nOpen, RAt( ")", cName ) - nOpen + 1 ), "()" )
         cName := AllTrim( iif( nOpen > 0, Left( cName, nOpen - 1 ), cName ) )
         IF ! Left( cName, 1 ) == "_" .OR. Upper( cName ) $ hText
            // the comment is read also for its parameters
            cResult := ""
            cText := CommentAbove( aLine, nI, @cParams, @cResult )
            IF Upper( cName ) $ hText
               cText := hText[ Upper( cName ) ]
               hb_HDel( hText, Upper( cName ) )
            ENDIF
            IF Empty( cText )
               IF ! FindFunction( cName )
                  Problem( cFile + ": " + cName + "() has no description, add it to library.txt" )
               ENDIF
            ELSE
               AddFunction( "prg:" + cFile, { cName, cParams, cResult, cText, "", cFile } )
            ENDIF
         ENDIF
      ELSEIF ( cWord == "CREATE" .AND. Upper( hb_TokenGet( cLine, 2, " " ) ) == "CLASS" ) .OR. cWord == "CLASS"
         nI := ReadClass( aLine, nI, cFile )
      ENDIF
      nI++
   ENDDO
   IF ! "prg:" + cFile $ s_hSource
      s_hSource[ "prg:" + cFile ] := {}
   ENDIF

   RETURN

/* A function of the same name was already read from another file. */
STATIC FUNCTION FindFunction( cName )

   LOCAL aList

   FOR EACH aList IN hb_HValues( s_hSource )
      IF AScan( aList, {| a | Upper( a[ FN_NAME ] ) == Upper( cName ) } ) > 0
         RETURN .T.
      ENDIF
   NEXT

   RETURN .F.

/* The first sentence of the comment above a definition. The comment can
   start with `Name( parameters ):`, these parameters are better than those
   of the source, because they show the optional ones. */
STATIC FUNCTION CommentAbove( aLine, nI, cParams, cResult )

   LOCAL cText := "", cLine, nAt, cName, nOpen, nDepth

   cName := AllTrim( hb_TokenGet( StrTran( aLine[ nI ], "(", " " ), 2, " " ) )
   nI--
   IF nI > 0 .AND. Right( RTrim( aLine[ nI ] ), 2 ) == "*/"
      DO WHILE nI > 0
         cLine := AllTrim( aLine[ nI ] )
         cText := iif( Left( cLine, 2 ) == "* ", SubStr( cLine, 3 ), cLine ) + " " + cText
         IF Left( cLine, 2 ) == "/*"
            EXIT
         ENDIF
         nI--
      ENDDO
      cText := AllTrim( StrTran( StrTran( cText, "/*", "" ), "*/", "" ) )
   ELSE
      DO WHILE nI > 0 .AND. Left( LTrim( aLine[ nI ] ), 2 ) == "//"
         cText := AllTrim( SubStr( LTrim( aLine[ nI ] ), 3 ) ) + " " + cText
         nI--
      ENDDO
   ENDIF
   cText := AllTrim( cText )
   IF Left( cText, 5 ) == "-----"
      RETURN ""
   ENDIF

   IF Upper( Left( cText, Len( cName ) + 1 ) ) == Upper( cName ) + "("
      nOpen := Len( cName ) + 1
      nDepth := 0
      FOR nAt := nOpen TO Len( cText )
         SWITCH SubStr( cText, nAt, 1 )
         CASE "(" ; nDepth++ ; EXIT
         CASE ")" ; nDepth-- ; EXIT
         ENDSWITCH
         IF nDepth == 0
            EXIT
         ENDIF
      NEXT
      cParams := SubStr( cText, nOpen, nAt - nOpen + 1 )
      cText := LTrim( SubStr( cText, nAt + 1 ) )
      IF Left( cText, 1 ) == ":"
         cText := LTrim( SubStr( cText, 2 ) )
      ELSEIF Left( cText, 3 ) == "-> "
         // `-> result: text`; without a colon the result is a name or a list
         nAt := At( ": ", cText )
         IF nAt == 0 .OR. nAt > 40
            nAt := hb_At( iif( SubStr( cText, 4, 1 ) == "{", "}", " " ), cText + " ", 4 )
            nAt += iif( SubStr( cText, nAt, 1 ) == "}", 1, 0 )
         ENDIF
         cResult := AllTrim( SubStr( cText, 4, nAt - 4 ) )
         cText := LTrim( SubStr( cText, nAt + 1 ) )
      ENDIF
   ENDIF

   // up to the end of the first sentence
   nAt := 1
   DO WHILE ( nAt := hb_At( ". ", cText, nAt ) ) > 0
      IF IsUpper( SubStr( cText, nAt + 2, 1 ) ) .OR. ! IsAlpha( SubStr( cText, nAt + 2, 1 ) )
         cText := Left( cText, nAt )
         EXIT
      ENDIF
      nAt += 2
   ENDDO
   IF ! Empty( cText )
      cText := Upper( Left( cText, 1 ) ) + SubStr( cText, 2 )
      IF ! Right( cText, 1 ) $ ".!?"
         cText += "."
      ENDIF
   ENDIF

   RETURN cText

/* Members of a class visible from outside. */
STATIC FUNCTION ReadClass( aLine, nI, cFile )

   LOCAL cLine, cWord, aWord, cName, cParent := "", aMember := {}, lPublic := .T., cText, nAt, cHead

   aWord := hb_ATokens( StrTran( StrTran( aLine[ nI ], "CREATE ", "" ), ",", " " ), " " )
   cName := aWord[ 2 ]
   nAt := AScan( aWord, {| c | Upper( c ) == "FROM" .OR. Upper( c ) == "INHERIT" } )
   IF nAt > 0
      cParent := aWord[ nAt + 1 ]
   ENDIF

   DO WHILE ++nI <= Len( aLine )
      cLine := AllTrim( aLine[ nI ] )
      nAt := At( "//", cLine )
      IF nAt > 0
         cLine := RTrim( Left( cLine, nAt - 1 ) )
      ENDIF
      cWord := Upper( hb_TokenGet( cLine, 1, " " ) )
      DO CASE
      CASE cWord == "ENDCLASS" .OR. ( cWord == "END" .AND. Upper( hb_TokenGet( cLine, 2, " " ) ) == "CLASS" )
         EXIT
      CASE cWord $ "EXPORTED:,VISIBLE:,PUBLIC:,EXPORT:" .AND. ! Empty( cWord )
         lPublic := .T.
      CASE cWord $ "PROTECTED:,HIDDEN:,PRIVATE:" .AND. ! Empty( cWord )
         lPublic := .F.
      CASE ! lPublic .OR. Empty( cLine )
         // not shown
      CASE cWord $ "VAR,DATA,CLASSDATA,CLASSVAR,METHOD,ACCESS,ASSIGN,MESSAGE"
         cHead := LTrim( SubStr( cLine, Len( cWord ) + 1 ) )
         IF " HIDDEN" $ Upper( cHead ) .OR. " PROTECTED" $ Upper( cHead )
            LOOP
         ENDIF
         IF cWord $ "METHOD,ACCESS,ASSIGN,MESSAGE" .AND. "(" $ Left( cHead, At( " ", cHead + " " ) )
            cText := Left( cHead, At( ")", cHead ) )
         ELSE
            cText := hb_TokenGet( cHead, 1, " " )
            IF cWord == "METHOD"
               cText += "()"
            ENDIF
         ENDIF
         IF cWord == "ASSIGN" .OR. " SETGET" $ Upper( cHead ) .OR. cWord == "ACCESS"
            cText := hb_TokenGet( StrTran( cText, "(", " " ), 1, " " )
            cWord := "VAR"
         ENDIF
         cWord := iif( cWord == "METHOD" .OR. cWord == "MESSAGE", "METHOD", "VAR" )
         IF ! Left( cText, 1 ) == "_" .AND. AScan( aMember, {| a | Upper( a[ 2 ] ) == Upper( cText ) } ) == 0
            AAdd( aMember, { cWord, cText } )
         ENDIF
      ENDCASE
   ENDDO
   AAdd( s_aClass, { cName, cParent, cFile, aMember } )

   RETURN nI

/* ----- pages ----------------------------------------------------------- */

FUNCTION FunctionGroupPage( aPage )

   LOCAL cHtml := "<h1>" + Esc( aPage[ 2 ] ) + "</h1>" + Chr( 10 ), cSource, aList, aAll := {}, aFn

   FOR EACH cSource IN hb_ATokens( aPage[ 3 ], "; " )
      IF cSource $ s_hSource
         FOR EACH aFn IN s_hSource[ cSource ]
            AAdd( aAll, aFn )
         NEXT
      ENDIF
   NEXT
   aList := ASort( aAll,,, {| a, b | Upper( a[ FN_NAME ] ) < Upper( b[ FN_NAME ] ) } )
   cHtml += '<p class="count">' + hb_ntos( Len( aList ) ) + " functions</p>" + Chr( 10 ) + '<dl class="reference">' + Chr( 10 )
   FOR EACH aFn IN aList
      cHtml += '<dt id="' + Lower( aFn[ FN_NAME ] ) + '"><code><b>' + Esc( aFn[ FN_NAME ] ) + "</b>" + ;
         Esc( aFn[ FN_PARAMS ] ) + ;
         iif( Empty( aFn[ FN_RESULT ] ), "", ' <span class="result">→ ' + Esc( aFn[ FN_RESULT ] ) + "</span>" ) + ;
         "</code></dt><dd>" + Inline( aFn[ FN_TEXT ], aPage[ 1 ], "" ) + "</dd>" + Chr( 10 )
   NEXT

   RETURN cHtml + "</dl>"

FUNCTION FunctionsPage( aPages )

   LOCAL cHtml, aName := hb_HKeys( s_hFunction ), cName, cLetter := "", aFn, aPage, cJump := "", cList := ""

   ASort( aName )
   FOR EACH cName IN aName
      aFn := s_hFunction[ cName ]
      IF ! Left( cName, 1 ) == cLetter
         cLetter := Left( cName, 1 )
         cJump += '<a href="#letter-' + cLetter + '">' + cLetter + "</a> "
         cList += iif( Empty( cList ), "", "</ul>" ) + '<h2 id="letter-' + cLetter + '">' + cLetter + ;
            '</h2><ul class="names">' + Chr( 10 )
      ENDIF
      cList += '<li><a href="' + FunctionUrl( cName ) + '">' + Esc( aFn[ FN_NAME ] ) + "</a></li>"
   NEXT

   cHtml := "<h1>All functions</h1>" + '<p class="count">' + hb_ntos( Len( aName ) ) + " functions</p><p>By subject: "
   FOR EACH aPage IN aPages
      IF Left( aPage[ 1 ], 3 ) == "fn-"
         cHtml += iif( Right( cHtml, 2 ) == ": ", "", ", " ) + '<a href="' + aPage[ 1 ] + '.html">' + Esc( aPage[ 2 ] ) + "</a>"
      ENDIF
   NEXT

   RETURN cHtml + '.</p><p class="letters">' + cJump + "</p>" + cList + "</ul>"

FUNCTION ClassesPage( cPage )

   LOCAL cHtml, aClass, aMember, cId, cKind, cList, hId := { => }

   ASort( s_aClass,,, {| a, b | Upper( a[ 1 ] ) < Upper( b[ 1 ] ) } )
   FOR EACH aClass IN s_aClass
      hId[ Upper( aClass[ 1 ] ) ] := UniqueId( cPage, Lower( aClass[ 1 ] ) )
   NEXT

   cHtml := "<h1>Classes of the library</h1><p>Members visible from outside. An inherited member is listed only at its class. " + ;
      'How to write a class is in <a href="classes.html">Classes in PRG</a>.</p><ul class="names">'
   FOR EACH aClass IN s_aClass
      cHtml += '<li><a href="#' + hId[ Upper( aClass[ 1 ] ) ] + '">' + Esc( aClass[ 1 ] ) + "</a></li>"
   NEXT
   cHtml += "</ul>" + Chr( 10 )

   FOR EACH aClass IN s_aClass
      cId := hId[ Upper( aClass[ 1 ] ) ]
      AAdd( aIndex, { aClass[ 1 ], "class", iif( Empty( aClass[ 2 ] ), "", "inherits " + aClass[ 2 ] ), cPage + ".html#" + cId } )
      cHtml += '<h2 id="' + cId + '">' + Esc( aClass[ 1 ] )
      IF Upper( aClass[ 2 ] ) $ hId
         cHtml += ' <small>inherits <a href="#' + hId[ Upper( aClass[ 2 ] ) ] + '">' + Esc( aClass[ 2 ] ) + "</a></small>"
      ENDIF
      cHtml += "</h2>" + Chr( 10 )
      FOR EACH cKind IN { "METHOD", "VAR" }
         cList := ""
         FOR EACH aMember IN aClass[ 4 ]
            IF aMember[ 1 ] == cKind
               cList += "<li><code>" + Esc( aMember[ 2 ] ) + "</code></li>"
            ENDIF
         NEXT
         IF ! Empty( cList )
            cHtml += "<h3>" + iif( cKind == "METHOD", "Methods", "Variables" ) + '</h3><ul class="members ' + ;
               Lower( cKind ) + '">' + cList + "</ul>" + Chr( 10 )
         ENDIF
      NEXT
      IF Empty( aClass[ 4 ] )
         cHtml += "<p>No members of its own.</p>"
      ENDIF
   NEXT

   RETURN cHtml

/* The commands of commands.txt, checked against std.ch. */
FUNCTION CommandsPage( cPage )

   LOCAL cHtml, cLine, nBar, cSyntax, cText, cId, aHead := {}, lHeader := .T., lList := .F.

   cHtml := "<h1>Commands</h1><p>The commands of the built-in <code>std.ch</code>. Parts in brackets are optional, " + ;
      "<code>|</code> separates the choices. Every <code>ON | OFF</code> also takes a logical value in parentheses, " + ;
      "for example <code>SET DELETED (lHide)</code>. In names that start with <code>xc</code>, a name can be written as it is, " + ;
      "or as an expression in parentheses.</p><p><code>&lt;scope&gt;</code> stands for " + ;
      "<code>[FOR lCondition] [WHILE lCondition] [NEXT nCount] [RECORD nRecord] [REST] [ALL]</code>. " + ;
      'Statements such as <code>IF</code>, <code>FOR</code> or <code>LOCAL</code> are in the <a href="language.html">Language overview</a>.</p>'

   FOR EACH cLine IN Lines( hb_MemoRead( cRoot + "tools/help/commands.txt" ) )
      DO CASE
      CASE Empty( cLine )
         lHeader := .F.
      CASE Left( cLine, 1 ) == "#"
         IF ! lHeader
            cText := AllTrim( SubStr( cLine, 2 ) )
            cHtml += iif( lList, "</dl>", "" ) + '<h2 id="' + UniqueId( cPage, Lower( StrTran( StrTran( cText, ":", "" ), " ", "-" ) ) ) + ;
               '">' + Esc( cText ) + '</h2><dl class="reference">' + Chr( 10 )
            lList := .T.
         ENDIF
      OTHERWISE
         nBar := RAt( " | ", cLine )
         cSyntax := AllTrim( Left( cLine, nBar - 1 ) )
         cText := AllTrim( SubStr( cLine, nBar + 3 ) )
         AAdd( aHead, LeadingWords( cSyntax ) )
         cId := UniqueId( cPage, "cmd-" + CommandId( cSyntax ) )
         AAdd( aIndex, { iif( Left( cSyntax, 1 ) == "@", AtName( cSyntax ), ATail( aHead ) ), "command", cText, cPage + ".html#" + cId } )
         cHtml += '<dt id="' + cId + '"><code>' + CommandHtml( cSyntax ) + "</code></dt><dd>" + Inline( cText, cPage, "" ) + "</dd>" + Chr( 10 )
      ENDCASE
   NEXT
   CheckCommands( aHead )

   RETURN cHtml + "</dl>"

/* `@ ... GET CHECKBOX` for the search. */
STATIC FUNCTION AtName( cSyntax )

   LOCAL cName := "@ ...", cWord

   IF "[" $ cSyntax
      cSyntax := StrTran( cSyntax, "[SAY xText]", "" )
      cSyntax := iif( "[TO " $ cSyntax, cSyntax, Left( cSyntax, At( "[", cSyntax + "[" ) - 1 ) )
   ENDIF
   FOR EACH cWord IN hb_ATokens( cSyntax, " " )
      IF IsWord( cWord ) .AND. Len( cWord ) > 1
         cName += " " + cWord
      ENDIF
   NEXT

   RETURN cName

/* A word of the command itself: only upper-case letters. */
STATIC FUNCTION IsWord( cWord )

   LOCAL cChar

   IF Empty( cWord )
      RETURN .F.
   ENDIF
   FOR EACH cChar IN cWord
      IF ! IsUpper( cChar )
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

STATIC FUNCTION LeadingWords( cSyntax )

   LOCAL cHead := "", cWord, aWord := hb_ATokens( cSyntax, " " )

   FOR EACH cWord IN aWord
      IF ! IsWord( cWord ) .AND. ! ( Empty( cHead ) .AND. Left( cWord, 1 ) $ "?@" )
         EXIT
      ENDIF
      IF cWord:__enumIndex() < Len( aWord ) .AND. aWord[ cWord:__enumIndex() + 1 ] == "|"
         EXIT                    // the first of several choices
      ENDIF
      cHead += iif( Empty( cHead ), "", " " ) + cWord
   NEXT

   RETURN cHead

STATIC FUNCTION CommandId( cSyntax )

   LOCAL cId := "", cWord

   FOR EACH cWord IN hb_ATokens( Left( cSyntax, At( "[", SubStr( cSyntax, 2 ) + "[" ) ), " " )
      IF IsWord( cWord )
         cId += iif( Empty( cId ), "", "-" ) + Lower( cWord )
      ENDIF
   NEXT

   RETURN iif( Empty( cId ), iif( Left( cSyntax, 1 ) == "@", "at", "output" ), cId )

/* The words of the command are bold. */
STATIC FUNCTION CommandHtml( cSyntax )

   LOCAL cHtml := "", cWord := "", cChar

   FOR EACH cChar IN cSyntax + " "
      IF IsAlNum( cChar ) .OR. cChar == "_"
         cWord += cChar
      ELSE
         cHtml += iif( IsWord( cWord ), "<b>" + cWord + "</b>", cWord ) + Esc( cChar )
         cWord := ""
      ENDIF
   NEXT

   RETURN RTrim( cHtml )

/* Every command of std.ch has to begin as one of the described. */
STATIC PROCEDURE CheckCommands( aHead )

   LOCAL cLine, cRule, hDone := { => }

   FOR EACH cLine IN Lines( hb_MemoRead( cRoot + CRATES + "rharbour-pp/src/std.ch" ) )
      IF Left( cLine, 9 ) == "#command " .OR. Left( cLine, 10 ) == "#xcommand "
         cRule := LeadingWords( LTrim( SubStr( cLine, 10 ) ) )
         IF ! Empty( cRule ) .AND. ! Left( cRule, 1 ) $ "?@" .AND. ! cRule $ hDone
            hDone[ cRule ] := .T.
            IF AScan( aHead, {| c | cRule + " " = c + " " .OR. c + " " = cRule + " " } ) == 0
               Problem( "commands.txt: " + cRule + " is missing" )
            ENDIF
         ENDIF
      ENDIF
   NEXT

   RETURN
