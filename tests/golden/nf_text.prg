// Text files by lines (FT_FUse(), FT_FSkip(), FT_FWriteLn()...). Moving and
// writing compared with Harbour (hbnf) where that does not damage the file:
// a new text longer than the old one, lines over 4096 bytes, deleting the
// last line. The second part are the functions of xHarbour only.
STATIC s_c := ""
PROCEDURE Main()
   Texts()
   Extras()
   RETURN
PROCEDURE P( c, x )
   LOCAL t := hb_MemoRead( "x_t.txt" )
   OutStd( c, iif( HB_ISSTRING( x ), "[" + x + "]", iif( HB_ISLOGICAL( x ), x, iif( HB_ISNUMERIC( x ), hb_ntos( x ), "NIL" ) ) ), "rec", hb_ntos( FT_FRecNo() ), "off", hb_ntos( FT_FOffset() ), "bof", FT_FBof(), "eof", FT_FEof(), "ln", "[" + Left( FT_FReadLn(), 8 ) + "]" )
   IF ! t == s_c
      OutStd( " FILE", StrTran( StrTran( t, Chr( 13 ), "\r" ), Chr( 10 ), "\n" ) )
      s_c := t
   ENDIF
   OutStd( Chr( 10 ) )
   RETURN
PROCEDURE Walk( cText )
   LOCAL n := 0
   FT_FUse()
   hb_MemoWrit( "x_t.txt", cText )
   s_c := cText
   OutStd( "=====", StrTran( StrTran( Left( cText, 40 ), Chr( 13 ), "\r" ), Chr( 10 ), "\n" ), Chr( 10 ) )
   P( "use", FT_FUse( "x_t.txt" ) > 0 )
   P( "last", FT_FLastRec() )
   DO WHILE ! FT_FEof() .AND. n++ < 12
      P( "skip", FT_FSkip() )
   ENDDO
   n := 0
   DO WHILE ! FT_FBof() .AND. n++ < 12
      P( "back", FT_FSkip( -1 ) )
   ENDDO
   P( "s3", FT_FSkip( 3 ) )
   P( "s-2", FT_FSkip( -2 ) )
   P( "s99", FT_FSkip( 99 ) )
   P( "s-99", FT_FSkip( -99 ) )
   P( "g2", FT_FGoto( 2 ) )
   P( "g99", FT_FGoto( 99 ) )
   P( "g0", FT_FGoto( 0 ) )
   P( "g1", FT_FGoto( 1 ) )
   P( "bot", FT_FGoBot() )
   P( "top", FT_FGoTop() )
   P( "s0", FT_FSkip( 0 ) )
   P( "err", FT_FError() )
   RETURN
PROCEDURE Texts()
   LOCAL L := Chr( 10 ), R := Chr( 13 ) + Chr( 10 )
   FT_FSetNewLine( L )
   P( "none", FT_FUse( "x_none" ) )
   P( "none", FT_FError() )
   P( "none", FT_FUse() )
   Walk( "aaa" + L + "bb" + L + "c" + L )
   Walk( "aaa" + R + "bb" + R + R + "ddddd" )
   Walk( "" )
   Walk( "one" )
   Walk( L )
   Walk( Replicate( "x", 4095 ) + R + Replicate( "y", 4095 ) + L + "z" + L )
   Walk( "aaa" + R + "bb" + R + "cccc" + R )
   FT_FGoto( 2 )
   P( "wrl", FT_FWriteLn( "BBBB" ) )
   P( "wrs", FT_FWriteLn( "b" ) )
   P( "ins", FT_FWriteLn( "new", .T. ) )
   P( "fins", FT_FInsert() )
   P( "fins2", FT_FInsert( 2 ) )
   P( "del", FT_FDelete() )
   P( "del2", FT_FDelete( 2 ) )
   P( "app", FT_FAppend() )
   P( "appw", FT_FWriteLn( "last" ) )
   P( "app3", FT_FAppend( 3 ) )
   P( "appw", FT_FWriteLn( "end" ) )
   P( "last", FT_FLastRec() )
   P( "top", FT_FGoTop() )
   P( "del", FT_FDelete() )
   P( "s99", FT_FSkip( 99 ) )
   P( "del", FT_FDelete() )
   P( "sel", FT_FSelect( 2 ) )
   P( "sel", FT_FSelect( 0 ) )
   P( "sel", FT_FSelect( 1 ) )
   P( "sel", FT_FSelect() )
   FT_FUse()
   P( "end", FT_FUse( "x_t.txt", 0 ) > 0 )
   P( "wr", FT_FWriteLn( "zz" ) )
   P( "err", FT_FError() )
   FT_FUse()
   FErase( "x_t.txt" )
   RETURN
PROCEDURE Extras()
   LOCAL c, a, n
   ? FT_FNew( "x_a.txt" ), FT_FFileName(), FT_FAlias(), FT_FActive(), FT_FWriteEnable(), FT_FChanged()
   ? FT_FAppend( , "first" ), FT_FAppend( , "second" ), FT_FAppend( , "third" ), FT_FAppend( , "sec 2" )
   ? FT_FRecNo(), FT_FLastRec(), FT_FChanged(), FT_FFlush(), FT_FChanged()
   ? FT_FSeek( "sec" ), FT_FRecNo(), FT_FRSeek( "sec" ), FT_FRecNo(), FT_FSeek( "q" ), FT_FEof()
   AEval( FT_FArray(), {| x | QOut( "<" + x + ">" ) } )
   ? FT_FWriteLn( "two", 2 ), FT_FRecNo(), FT_FReadLn( 2 ), FT_FReadLn( 9 ) == "", FT_FReadLn()
   ? FT_FWriteLn( "none", 9 )
   ? FT_FSelect( 0 ), FT_FSelect(), FT_FUse( "x_a.txt", 0, "other" ) > 0, FT_FAlias(), FT_FSelect( "x_a" ), FT_FSelect()
   FT_FGoTop()
   DO WHILE ! FT_FEof()
      ? FT_FReadLn_Ex()
   ENDDO
   ? FT_FBufferSize( 3 ), FT_FBufferSize(), FT_FLastRec(), FT_FReadLn( 1 ), FT_FReadLn( 3 )
   FT_FGoBottom()
   ? FT_FSkip( -2 ), FT_FReadLn(), FT_FBufferSize( 4096 )
   c := FT_FSetNewLine( "|" ); ? c == Chr( 10 ), FT_FSetNewLine( c )
   ? FT_FClose( "OTHER" ), FT_FClose( 2 ), FT_FCloseAll(), FT_FActive()
   n := FT_GetE()
   a := Array( n ); ? n > 0, FT_GetE( a ) == n, "=" $ a[ 1 ], ValType( ATail( a ) )
   c := ""; FT_GetE( @c ); ? Right( c, 2 ) == Chr( 13 ) + Chr( 10 )
   ? FErase( "x_a.txt" )
   RETURN
