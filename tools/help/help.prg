/*
 * Generator of the HTML help: the documents of docs/, the commands, the
 * functions and the classes of the library as static pages with a search
 * that works without a server.
 *
 *    rharbour run tools/help/help.hbp -- [output folder] [root folder]
 *
 * It ends with 1 when a link leads nowhere or something has no description.
 */

#include "fileio.ch"

MEMVAR aProblems, aIndex, hTargets, aLinks, cRoot

PROCEDURE Main( cOut, cRootFolder )

   LOCAL aPages, aPage, cBody, cHtml, hTitles := { => }, cText, aNav, nI

   PUBLIC aProblems := {}         // texts of what is wrong
   PUBLIC aIndex := {}            // { name, kind, description, url }
   PUBLIC hTargets := { => }      // "page.html" and "page.html#id"
   PUBLIC aLinks := {}            // { page, target } to check
   PUBLIC cRoot := WithSlash( hb_defaultValue( cRootFolder, "." ) )

   cOut := WithSlash( hb_defaultValue( cOut, cRoot + "help" ) )
   IF ! hb_FileExists( cRoot + "tools/help/pages.txt" )
      ? "Run the generator from the root of the repository."
      ErrorLevel( 2 )
      RETURN
   ENDIF
   hb_DirBuild( cOut )

   aPages := ReadPages()
   FOR EACH aPage IN aPages
      hTitles[ aPage[ 1 ] ] := aPage[ 2 ]
   NEXT
   aNav := Navigation( aPages )

   ReadLibrary( aPages )
   FOR nI := 1 TO Len( aPages )
      aPage := aPages[ nI ]
      hTargets[ aPage[ 1 ] + ".html" ] := .T.
      AAdd( aIndex, { aPage[ 2 ], "page", aPage[ 4 ], aPage[ 1 ] + ".html" } )
      DO CASE
      CASE aPage[ 3 ] == "=commands"
         cBody := CommandsPage( aPage[ 1 ] )
      CASE aPage[ 3 ] == "=functions"
         cBody := FunctionsPage( aPages )
      CASE aPage[ 3 ] == "=classes"
         cBody := ClassesPage( aPage[ 1 ] )
      CASE Left( aPage[ 1 ], 3 ) == "fn-"
         cBody := FunctionGroupPage( aPage )
      OTHERWISE
         cText := hb_MemoRead( cRoot + aPage[ 3 ] )
         IF Empty( cText )
            Problem( aPage[ 3 ] + ": the file is missing" )
         ENDIF
         cBody := Markdown( cText, aPage[ 1 ], aPage[ 3 ] )
      ENDCASE
      cHtml := PageHtml( aPage[ 1 ], aPage[ 2 ], cBody, aNav, Neighbours( aPages, nI ) )
      Save( cOut + aPage[ 1 ] + ".html", cHtml )
   NEXT

   hTargets[ "index.html" ] := .T.
   Save( cOut + "index.html", PageHtml( "index", "rHarbour", IndexPage( aPages ), aNav, "" ) )
   Save( cOut + "help.css", hb_MemoRead( cRoot + "tools/help/help.css" ) )
   Save( cOut + "help.js", hb_MemoRead( cRoot + "tools/help/help.js" ) )
   Save( cOut + "search-index.js", SearchIndex() )

   CheckLinks()

   IF Empty( aProblems )
      ? hb_ntos( Len( aPages ) + 1 ) + " pages, " + hb_ntos( Len( aIndex ) ) + ;
         " entries in the search: " + cOut + "index.html"
   ELSE
      FOR EACH cText IN aProblems
         ? cText
      NEXT
      ? hb_ntos( Len( aProblems ) ) + " problems"
      ErrorLevel( 1 )
   ENDIF
   ?

   RETURN

PROCEDURE Problem( cText )

   AAdd( aProblems, cText )

   RETURN

STATIC FUNCTION WithSlash( cFolder )

   cFolder := StrTran( cFolder, "\", "/" )

   RETURN iif( Right( cFolder, 1 ) == "/", cFolder, cFolder + "/" )

STATIC PROCEDURE Save( cFile, cText )

   IF ! hb_MemoWrit( cFile, cText )
      Problem( cFile + ": cannot be written" )
   ENDIF

   RETURN

/* The lines of a text without the ends of lines of any system. */
FUNCTION Lines( cText )
   RETURN hb_ATokens( StrTran( cText, Chr( 13 ), "" ), Chr( 10 ) )

/* { { page, title, sources, menu section } } of pages.txt. */
STATIC FUNCTION ReadPages()

   LOCAL aPages := {}, cLine, cSection := "", aPart, lHeader := .T.

   FOR EACH cLine IN Lines( hb_MemoRead( cRoot + "tools/help/pages.txt" ) )
      DO CASE
      CASE Empty( cLine )
         lHeader := .F.
      CASE Left( cLine, 1 ) == "#"
         IF ! lHeader
            cSection := AllTrim( SubStr( cLine, 2 ) )
         ENDIF
      OTHERWISE
         aPart := hb_ATokens( cLine, " | " )
         AAdd( aPages, { AllTrim( aPart[ 1 ] ), AllTrim( aPart[ 2 ] ), AllTrim( aPart[ 3 ] ), cSection } )
      ENDCASE
   NEXT

   RETURN aPages

/* { { section, { { page, title } } } } */
STATIC FUNCTION Navigation( aPages )

   LOCAL aNav := {}, aPage

   FOR EACH aPage IN aPages
      IF Empty( aNav ) .OR. ! ATail( aNav )[ 1 ] == aPage[ 4 ]
         AAdd( aNav, { aPage[ 4 ], {} } )
      ENDIF
      AAdd( ATail( aNav )[ 2 ], { aPage[ 1 ], aPage[ 2 ] } )
   NEXT

   RETURN aNav

STATIC FUNCTION Neighbours( aPages, nI )

   LOCAL cHtml := ""

   IF nI > 1
      cHtml += '<a class="prev" href="' + aPages[ nI - 1 ][ 1 ] + '.html">← ' + Esc( aPages[ nI - 1 ][ 2 ] ) + "</a>"
   ENDIF
   IF nI < Len( aPages )
      cHtml += '<a class="next" href="' + aPages[ nI + 1 ][ 1 ] + '.html">' + Esc( aPages[ nI + 1 ][ 2 ] ) + " →</a>"
   ENDIF

   RETURN '<nav class="neighbours">' + cHtml + "</nav>"

STATIC FUNCTION PageHtml( cPage, cTitle, cBody, aNav, cFooter )

   LOCAL cMenu := "", aSection, aItem, lOpen, cEol := Chr( 10 )

   FOR EACH aSection IN aNav
      lOpen := AScan( aSection[ 2 ], {| a | a[ 1 ] == cPage } ) > 0 .OR. ;
         ( cPage == "index" .AND. aSection[ 1 ] $ "Start,Language" )
      cMenu += "<details" + iif( lOpen, " open", "" ) + "><summary>" + Esc( aSection[ 1 ] ) + "</summary><ul>" + cEol
      FOR EACH aItem IN aSection[ 2 ]
         cMenu += '<li><a href="' + aItem[ 1 ] + '.html"' + ;
            iif( aItem[ 1 ] == cPage, ' aria-current="page"', "" ) + ">" + Esc( aItem[ 2 ] ) + "</a></li>" + cEol
      NEXT
      cMenu += "</ul></details>" + cEol
   NEXT

   RETURN "<!DOCTYPE html>" + cEol + ;
      '<html lang="en"><head><meta charset="utf-8">' + cEol + ;
      '<meta name="viewport" content="width=device-width, initial-scale=1">' + cEol + ;
      "<title>" + Esc( cTitle ) + iif( cPage == "index", " help", " – rHarbour help" ) + "</title>" + cEol + ;
      '<link rel="stylesheet" href="help.css"></head><body>' + cEol + ;
      '<header class="top"><button id="menu-button" type="button" aria-expanded="false" aria-controls="menu">Menu</button>' + ;
      '<a class="home" href="index.html">rHarbour</a>' + ;
      '<div class="search"><input id="search" type="search" placeholder="Search functions, commands, classes" ' + ;
      'aria-label="Search the help" autocomplete="off" spellcheck="false">' + ;
      '<ol id="results" hidden></ol></div></header>' + cEol + ;
      '<div class="layout"><nav id="menu" class="menu" aria-label="Pages">' + cEol + cMenu + "</nav>" + cEol + ;
      '<main id="content" class="page-' + cPage + '">' + cEol + cBody + cEol + cFooter + "</main></div>" + cEol + ;
      '<script src="search-index.js"></script><script src="help.js"></script></body></html>' + cEol

STATIC FUNCTION IndexPage( aPages )

   LOCAL cHtml, aPage, cSection := "", cEol := Chr( 10 )

   cHtml := "<h1>rHarbour</h1>" + cEol + ;
      '<p class="lead">A compiler of the Clipper language, compatible with Harbour and xHarbour. ' + ;
      "Type the name of a function, a command or a class into the search, or choose a page.</p>" + cEol + ;
      '<pre data-lang="prg"><code>' + Esc( "PROCEDURE Main()" + cEol + '   ? "Hello from rHarbour", Date()' + cEol + "   RETURN" ) + ;
      "</code></pre>" + cEol + '<pre data-lang="sh"><code>' + Esc( "rharbour run hello.prg" + cEol + "rharbour build hello.prg" ) + ;
      "</code></pre>" + cEol + '<div class="sections">'
   FOR EACH aPage IN aPages
      IF ! aPage[ 4 ] == cSection
         cHtml += iif( Empty( cSection ), "", "</ul></section>" ) + cEol + ;
            "<section><h2>" + Esc( aPage[ 4 ] ) + "</h2><ul>"
         cSection := aPage[ 4 ]
      ENDIF
      cHtml += '<li><a href="' + aPage[ 1 ] + '.html">' + Esc( aPage[ 2 ] ) + "</a></li>"
   NEXT

   RETURN cHtml + "</ul></section></div>"

/* A script instead of JSON, a page opened from the disk cannot load files. */
STATIC FUNCTION SearchIndex()

   LOCAL cText := "var HELP_INDEX = [" + Chr( 10 ), aEntry

   FOR EACH aEntry IN aIndex
      cText += "[" + Js( aEntry[ 1 ] ) + "," + Js( aEntry[ 2 ] ) + "," + Js( aEntry[ 3 ] ) + "," + ;
         Js( aEntry[ 4 ] ) + "]," + Chr( 10 )
   NEXT

   RETURN cText + "];" + Chr( 10 )

STATIC FUNCTION Js( cText )
   RETURN '"' + StrTran( StrTran( StrTran( cText, "\", "\\" ), '"', '\"' ), "</", "<\/" ) + '"'

STATIC PROCEDURE CheckLinks()

   LOCAL aLink

   FOR EACH aLink IN aLinks
      IF Left( aLink[ 2 ], 3 ) == "../"
         IF ! hb_FileExists( cRoot + SubStr( aLink[ 2 ], 4 ) )
            Problem( aLink[ 1 ] + ": the link to " + aLink[ 2 ] + " leads nowhere" )
         ENDIF
      ELSEIF ! aLink[ 2 ] $ hTargets
         Problem( aLink[ 1 ] + ": the link to " + aLink[ 2 ] + " leads nowhere" )
      ENDIF
   NEXT

   RETURN

FUNCTION Esc( cText )
   RETURN StrTran( StrTran( StrTran( StrTran( cText, "&", "&amp;" ), "<", "&lt;" ), ">", "&gt;" ), '"', "&quot;" )
