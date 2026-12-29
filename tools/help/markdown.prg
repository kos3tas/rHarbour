/*
 * The part of Markdown used in docs/: headings, paragraphs, lists, tables,
 * code blocks, quotes, rules, inline code, bold, emphasis and links.
 */

MEMVAR aIndex, hTargets, aLinks

/* The HTML of a document; cSource is its path from the root. */
FUNCTION Markdown( cText, cPage, cSource )

   LOCAL aLine := Lines( cText ), nI := 1, cHtml := "", cLine, cEol := Chr( 10 )
   LOCAL cLang, cCode, nLevel, cId, cPara, cDir

   cDir := Left( cSource, RAt( "/", cSource ) )

   DO WHILE nI <= Len( aLine )
      cLine := aLine[ nI ]
      DO CASE
      CASE Empty( cLine )
         nI++

      CASE Left( LTrim( cLine ), 3 ) == "```"
         cLang := AllTrim( SubStr( LTrim( cLine ), 4 ) )
         cCode := ""
         nI++
         DO WHILE nI <= Len( aLine ) .AND. ! Left( LTrim( aLine[ nI ] ), 3 ) == "```"
            cCode += aLine[ nI ] + cEol
            nI++
         ENDDO
         nI++
         IF cLang $ "foxpro,clipper,harbour" .AND. ! Empty( cLang )
            cLang := "prg"
         ENDIF
         cHtml += '<pre data-lang="' + cLang + '"><code>' + Esc( cCode ) + "</code></pre>" + cEol

      CASE Left( cLine, 1 ) == "#" .AND. " " $ cLine
         nLevel := At( " ", cLine ) - 1
         cLine := AllTrim( SubStr( cLine, nLevel + 2 ) )
         cId := UniqueId( cPage, Slug( cLine ) )
         IF nLevel == 2 .OR. nLevel == 3
            AAdd( aIndex, { Plain( cLine ), "topic", "", cPage + ".html#" + cId } )
         ENDIF
         cHtml += "<h" + Str( nLevel, 1 ) + ' id="' + cId + '">' + Inline( cLine, cPage, cDir ) + ;
            "</h" + Str( nLevel, 1 ) + ">" + cEol
         nI++

      CASE Left( cLine, 1 ) == "|"
         cHtml += Table( aLine, @nI, cPage, cDir )

      CASE Left( cLine, 3 ) == "---"
         cHtml += "<hr>" + cEol
         nI++

      CASE Left( cLine, 1 ) == ">"
         cPara := ""
         DO WHILE nI <= Len( aLine ) .AND. Left( aLine[ nI ], 1 ) == ">"
            cPara += AllTrim( SubStr( aLine[ nI ], 2 ) ) + " "
            nI++
         ENDDO
         cHtml += "<blockquote><p>" + Inline( RTrim( cPara ), cPage, cDir ) + "</p></blockquote>" + cEol

      CASE MarkerWidth( cLine ) > 0
         cHtml += List( aLine, @nI, cPage, cDir )

      OTHERWISE
         cPara := AllTrim( cLine )
         nI++
         DO WHILE nI <= Len( aLine ) .AND. ! Empty( aLine[ nI ] ) .AND. ! StartsBlock( aLine[ nI ] )
            cPara += " " + AllTrim( aLine[ nI ] )
            nI++
         ENDDO
         cHtml += "<p>" + Inline( cPara, cPage, cDir ) + "</p>" + cEol
      ENDCASE
   ENDDO

   RETURN cHtml

STATIC FUNCTION StartsBlock( cLine )
   RETURN Left( cLine, 1 ) $ "#|>" .OR. Left( LTrim( cLine ), 3 ) == "```" .OR. MarkerWidth( cLine ) > 0

STATIC FUNCTION Indent( cLine )
   RETURN Len( cLine ) - Len( LTrim( cLine ) )

/* Width of `- `, `* ` or `1. ` at the start of the text of a line, or 0. */
STATIC FUNCTION MarkerWidth( cLine )

   LOCAL nDigits := 0

   cLine := LTrim( cLine )
   IF Left( cLine, 2 ) == "- " .OR. Left( cLine, 2 ) == "* "
      RETURN 2
   ENDIF
   DO WHILE IsDigit( SubStr( cLine, nDigits + 1, 1 ) )
      nDigits++
   ENDDO
   IF nDigits > 0 .AND. SubStr( cLine, nDigits + 1, 2 ) == ". "
      RETURN nDigits + 2
   ENDIF

   RETURN 0

/* A list; deeper lines are the content of its items. */
STATIC FUNCTION List( aLine, nI, cPage, cDir )

   LOCAL nBase := Indent( aLine[ nI ] ), lOrdered := IsDigit( LTrim( aLine[ nI ] ) )
   LOCAL cHtml, cText, cInner, cLine, nNext, cCode, cEol := Chr( 10 )

   cHtml := iif( lOrdered, "<ol>", "<ul>" ) + cEol
   DO WHILE nI <= Len( aLine ) .AND. MarkerWidth( aLine[ nI ] ) > 0 .AND. Indent( aLine[ nI ] ) == nBase .AND. ;
         IsDigit( LTrim( aLine[ nI ] ) ) == lOrdered
      cText := AllTrim( SubStr( LTrim( aLine[ nI ] ), MarkerWidth( aLine[ nI ] ) + 1 ) )
      cInner := ""
      nI++
      DO WHILE nI <= Len( aLine )
         cLine := aLine[ nI ]
         IF Empty( cLine )
            nNext := nI
            DO WHILE nNext <= Len( aLine ) .AND. Empty( aLine[ nNext ] )
               nNext++
            ENDDO
            IF nNext > Len( aLine ) .OR. Indent( aLine[ nNext ] ) <= nBase
               // an empty line between two items of the same list
               IF nNext <= Len( aLine ) .AND. MarkerWidth( aLine[ nNext ] ) > 0 .AND. Indent( aLine[ nNext ] ) == nBase
                  nI := nNext
               ENDIF
               EXIT
            ENDIF
            nI := nNext
         ELSEIF MarkerWidth( cLine ) > 0
            IF Indent( cLine ) <= nBase
               EXIT
            ENDIF
            cInner += List( aLine, @nI, cPage, cDir )
         ELSEIF Left( LTrim( cLine ), 3 ) == "```"
            cCode := ""
            nNext := Indent( cLine )
            cInner += '<pre data-lang="' + CodeLang( cLine ) + '"><code>'
            nI++
            DO WHILE nI <= Len( aLine ) .AND. ! Left( LTrim( aLine[ nI ] ), 3 ) == "```"
               cCode += SubStr( aLine[ nI ], nNext + 1 ) + cEol
               nI++
            ENDDO
            nI++
            cInner += Esc( cCode ) + "</code></pre>" + cEol
         ELSEIF StartsBlock( cLine ) .AND. Indent( cLine ) <= nBase
            EXIT
         ELSE
            IF Empty( cInner )
               cText += " " + AllTrim( cLine )
            ELSE
               cInner += "<p>" + Inline( AllTrim( cLine ), cPage, cDir ) + "</p>" + cEol
            ENDIF
            nI++
         ENDIF
      ENDDO
      cHtml += "<li>" + Inline( cText, cPage, cDir ) + cInner + "</li>" + cEol
   ENDDO

   RETURN cHtml + iif( lOrdered, "</ol>", "</ul>" ) + cEol

STATIC FUNCTION CodeLang( cLine )

   LOCAL cLang := AllTrim( SubStr( LTrim( cLine ), 4 ) )

   RETURN iif( cLang == "foxpro" .OR. cLang == "clipper", "prg", cLang )

STATIC FUNCTION Table( aLine, nI, cPage, cDir )

   LOCAL cHtml := '<div class="table"><table><thead>', cCell, lHead := .T., cEol := Chr( 10 )

   DO WHILE nI <= Len( aLine ) .AND. Left( aLine[ nI ], 1 ) == "|"
      IF Left( StrTran( aLine[ nI ], " ", "" ), 3 ) $ "|--,|:-"
         cHtml += "</thead><tbody>" + cEol
         lHead := .F.
      ELSE
         cHtml += "<tr>"
         FOR EACH cCell IN Cells( aLine[ nI ] )
            cHtml += iif( lHead, "<th>", "<td>" ) + Inline( cCell, cPage, cDir ) + iif( lHead, "</th>", "</td>" )
         NEXT
         cHtml += "</tr>" + cEol
      ENDIF
      nI++
   ENDDO

   RETURN cHtml + "</tbody></table></div>" + cEol

/* The cells of a row; `\|` is a bar inside a cell. */
STATIC FUNCTION Cells( cRow )

   LOCAL aCell, nI

   cRow := AllTrim( StrTran( cRow, "\|", Chr( 1 ) ) )
   cRow := SubStr( cRow, 2 )
   IF Right( cRow, 1 ) == "|"
      cRow := Left( cRow, Len( cRow ) - 1 )
   ENDIF
   aCell := hb_ATokens( cRow, "|" )
   FOR nI := 1 TO Len( aCell )
      aCell[ nI ] := AllTrim( StrTran( aCell[ nI ], Chr( 1 ), "|" ) )
   NEXT

   RETURN aCell

/* Inline code, bold, emphasis and links. */
FUNCTION Inline( cText, cPage, cDir )

   LOCAL cHtml := "", nEnd, nMid, cPart, cFirst

   DO WHILE ! cText == ""
      cFirst := Left( cText, 1 )
      nEnd := 0
      DO CASE
      CASE cFirst == "`"
         nEnd := hb_At( "`", cText, 2 )
         IF nEnd > 0
            cHtml += CodeHtml( SubStr( cText, 2, nEnd - 2 ) )
         ENDIF
      CASE Left( cText, 2 ) == "**"
         nEnd := hb_At( "**", cText, 3 )
         IF nEnd > 0
            cHtml += "<strong>" + Inline( SubStr( cText, 3, nEnd - 3 ), cPage, cDir ) + "</strong>"
            nEnd++
         ENDIF
      CASE cFirst == "*" .AND. ! SubStr( cText, 2, 1 ) == " "
         nEnd := hb_At( "*", cText, 2 )
         IF nEnd > 2 .AND. ! SubStr( cText, nEnd - 1, 1 ) == " "
            cHtml += "<em>" + Inline( SubStr( cText, 2, nEnd - 2 ), cPage, cDir ) + "</em>"
         ELSE
            nEnd := 0
         ENDIF
      CASE cFirst == "["
         nMid := At( "](", cText )
         IF nMid > 0
            nEnd := hb_At( ")", cText, nMid )
         ENDIF
         IF nEnd > 0
            cPart := SubStr( cText, nMid + 2, nEnd - nMid - 2 )
            cHtml += LinkHtml( Inline( SubStr( cText, 2, nMid - 2 ), cPage, cDir ), cPart, cPage, cDir )
         ENDIF
      ENDCASE
      IF nEnd == 0
         // the text up to the next character that can start something
         nEnd := 1
         DO WHILE nEnd < Len( cText ) .AND. ! SubStr( cText, nEnd + 1, 1 ) $ "`*["
            nEnd++
         ENDDO
         cHtml += Esc( Left( cText, nEnd ) )
      ENDIF
      cText := SubStr( cText, nEnd + 1 )
   ENDDO

   RETURN cHtml

/* `Name()` of a known function leads to its description. */
STATIC FUNCTION CodeHtml( cCode )

   LOCAL cUrl := ""

   IF Right( cCode, 2 ) == "()"
      cUrl := FunctionUrl( Left( cCode, Len( cCode ) - 2 ) )
   ENDIF
   IF Empty( cUrl )
      RETURN "<code>" + Esc( cCode ) + "</code>"
   ENDIF

   RETURN '<a href="' + cUrl + '"><code>' + Esc( cCode ) + "</code></a>"

STATIC FUNCTION LinkHtml( cHtml, cTarget, cPage, cDir )

   LOCAL cAnchor := "", nAt, cFile

   IF Left( cTarget, 4 ) == "http"
      RETURN '<a href="' + Esc( cTarget ) + '">' + cHtml + "</a>"
   ENDIF
   nAt := At( "#", cTarget )
   IF nAt > 0
      cAnchor := SubStr( cTarget, nAt )
      cTarget := Left( cTarget, nAt - 1 )
   ENDIF
   IF Empty( cTarget )
      cFile := cPage + ".html"
   ELSE
      // the path from the root, then the page made from it
      DO WHILE Left( cTarget, 3 ) == "../"
         cTarget := SubStr( cTarget, 4 )
         cDir := Left( cDir, RAt( "/", Left( cDir, Len( cDir ) - 1 ) ) )
      ENDDO
      cTarget := cDir + cTarget
      DO CASE
      CASE cTarget == "docs/README.md"
         cFile := "index.html"
      CASE cTarget == "NOTICE.md"
         cFile := "notice.html"
      CASE Left( cTarget, 5 ) == "docs/" .AND. Right( cTarget, 3 ) == ".md"
         cFile := StrTran( SubStr( cTarget, 6, Len( cTarget ) - 8 ), "/", "-" ) + ".html"
      CASE "/" $ cTarget
         // sources are not a part of the packages with the help
         RETURN cHtml
      OTHERWISE
         cFile := "../" + cTarget
      ENDCASE
   ENDIF
   AAdd( aLinks, { cPage, cFile + cAnchor } )

   RETURN '<a href="' + cFile + cAnchor + '">' + cHtml + "</a>"

/* The text of a heading without marks. */
STATIC FUNCTION Plain( cText )
   RETURN StrTran( StrTran( cText, "`", "" ), "**", "" )

/* The anchor of a heading as GitHub makes it. */
STATIC FUNCTION Slug( cText )

   LOCAL cSlug := "", cChar

   FOR EACH cChar IN Lower( cText )
      IF IsAlNum( cChar ) .OR. cChar $ "-_" .OR. Asc( cChar ) > 127
         cSlug += cChar
      ELSEIF cChar == " "
         cSlug += "-"
      ENDIF
   NEXT

   RETURN cSlug

/* Notes the anchor of a page; a repeated one gets a number. */
FUNCTION UniqueId( cPage, cId )

   LOCAL nNo := 0, cUnique := cId

   DO WHILE cPage + ".html#" + cUnique $ hTargets
      nNo++
      cUnique := cId + "-" + hb_ntos( nNo )
   ENDDO
   hTargets[ cPage + ".html#" + cUnique ] := .T.

   RETURN cUnique
