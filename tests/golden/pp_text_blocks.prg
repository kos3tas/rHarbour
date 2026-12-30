// Blocks of text #pragma __text, __stream, __cstream and __streaminclude, strings
// in brackets from rules, functions as values of STATIC variables. As in Harbour.

#define X [a "b" d]

proc main
local cHtml := "", a := { 1, 2 }, i, s
static q := { Chr( 65 ), Int( 7 / 2 ), @main(), Upper( "ab" ), hb_SToD( "20260102" ), Max( 1, 2 ) }
#pragma __cstream | cHtml := %s
<a href="x">\n&amp; [z] 'q' \\ \x
; end // not a comment
#pragma __endtext
? cHtml
#pragma __stream | cHtml += %s | QOut( %s ) | s := 5
  two \n "x"
ENDTEXT
? cHtml, s
#pragma __text | QOut( %s ) | QOut( "end" ) | QOut( "begin" )
 line 1 "x" 'y' ]
line 2

#pragma __endtext
#pragma __streaminclude "modules/stream_text.prg" | cHtml := %s
? cHtml, Len( cHtml )
#pragma __binarystreaminclude "modules/stream_text.prg" | cHtml := %s
? Len( cHtml )
? X, [z "] + X, a[ 1 ]
IF [b] $ X
  ? "ok", q[ 1 ], q[ 2 ], q[4], q[5], q[6]
ENDIF
if ( i := 3, i ) == 3 .and. a[2]==2
 ? "if"
endif
for i := 1 to 3
switch Chr( 64 + i )
case Chr( 65 )
  ? "A"; exit
case "B"
 ? "B"; exit
otherwise
 ? "other"
end
next
? Eval( {| o | o:&( "className" ) }, a )
s := "className"
third()
? par( 5 )
return return_it( [tet "x"] )
func par
parameters p
local z := 2
static w := 7
return p + z + w
func return_it( x )
? x
return [abc]
#xcommand ADDF TO <hash> FILE <(cFile)> => ;
    #pragma __streaminclude <(cFile)> | <hash>\[ <(cFile)> \] := %s
#command MK <a> TO <n> => ? hb_jsonEncode( { <(n)> => <a> } )
proc third
local h := { => }
ADDF TO h FILE "modules/stream_text.prg"
? h[ "modules/stream_text.prg" ]
MK 5 + 1 TO ab
return
