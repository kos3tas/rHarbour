// TIP helpers without a network: TUrl, encoders, digests, TIPMail.
PROCEDURE Main()
   LOCAL o, oMail, oPart, oBack, a, c, h

   o := TUrl():New( "https://john:secret@www.example.com:8443/path/more/file.php?a=1&b=x" )
   ? o:cProto, o:cServer, o:nPort, o:cPath, o:cFile, o:cQuery, o:cUserid, o:cPassword
   ? o:BuildQuery()
   o:AddGetForm( { "q" => "a b", "z" => "ä&" } )
   ? o:BuildAddress()
   o := TUrl():New( "ftp://user@firm.org:phrase@ftp.firm.org" )
   ? o:cUserid, o:cPassword, o:cServer, o:nPort, "[" + o:cPath + "]"
   o := TUrl():New( "pop://u:p@[::1]:110/" )
   ? o:cServer, o:nPort, o:cPath

   ? tip_GetRawEmail( "Jan Novák <jan@example.com>" ), tip_GetRawEmail( " x@y.cz " )
   ? tip_GetNameEmail( '"Novák, Jan" <jan@example.com>' )
   ? tip_URLEncode( "a b/c?d=é" ), tip_URLEncode( "a b/c?d", .F. ), tip_URLDecode( "a+b%2Fc%3f" )
   ? tip_QPEncode( "Price = 10 €  " + Chr( 13 ) + Chr( 10 ) + Replicate( "x", 80 ) )
   ? tip_QPDecode( "a=3Db=" + Chr( 13 ) + Chr( 10 ) + "c=C3=A9" )
   ? tip_HtmlSpecialChars( [<a href="x">&'</a>] )
   ? tip_FileNameMimeType( "Invoice.PDF" ), tip_FileNameMimeType( "x.unknown", "application/octet-stream" ), tip_FileNameMimeType( "a.xlsx" )
   ? tip_MimeType( "%PDF-1.4" ), tip_MimeType( Chr( 0x89 ) + "PNG" ), tip_MimeType( "none" )
   ? tip_FAttrToUmask( 0x01000000 + 0x00800000 + 0x00200000 + 0x00040000 ), tip_FAttrToUmask( 32 )
   ? Len( tip_TimeStamp() ) > 25, tip_TimeStamp( SToD( "20261223" ), 3661 ) = "Wed, 23 Dec 2026 01:01:01 "
   ? tip_GetEncoder( "base64" ):Encode( "Hello" ), tip_GetEncoder( "QP" ):cName, tip_GetEncoder( "x" ):Encode( "y" )

   ? hb_MD5( "" ), hb_MD5( "abc", .T. ) == hb_HexToStr( "900150983cd24fb0d6963f7d28e17f72" )
   ? hb_SHA1( "abc" )
   ? hb_SHA256( "abc" )
   ? hb_HMAC_MD5( "what do ya want for nothing?", "Jefe" )
   ? hb_HMAC_SHA256( "what do ya want for nothing?", "Jefe" )
   ? hb_CRC32( "123456789" ), hb_CRC32( "6789", hb_CRC32( "12345" ) )
   ? hb_base64Encode( "Hello wörld" ), hb_base64Decode( "SGVsbG8gd8O2cmxk" )
   ? hb_base64Encode( Replicate( "a", 30 ), 20 )
   ? hb_StrToHex( "AB" + Chr( 0 ) ), hb_StrToHex( "ABC", ":" ), hb_HexToStr( "41 42-43" )

   h := { => }
   ? hb_HCaseMatch( h, .F. ), hb_HCaseMatch( h )
   h[ "Key" ] := 1
   ? hb_HGetDef( h, "key", 0 ), hb_HGetDef( h, "other", "def" )
   ? hb_HSetDef( h, "new", 5 ), hb_HSetDef( h, "new", 6 ), Len( h )
   ? hb_At( "b", "abcabc", 3 ), hb_At( "b", "abcabc", 3, 4 ), hb_CStr( 12.50 ), hb_CStr( .T. ), hb_CStr( NIL )

   a := { "one", "two", "three" }
   FOR EACH c IN a
      ?? "", c:__enumIndex(), c:__enumIsFirst(), c:__enumIsLast(), Len( c:__enumBase() )
   NEXT
   h := { "a" => 1, "b" => 2 }
   FOR EACH c IN h
      ?? "", c:__enumKey(), c
   NEXT

   oMail := TIPMail():New()
   oMail:cBoundary := "BOUNDARY"
   oMail:SetCharset( "UTF-8" )
   oPart := TIPMail():New( "Text at the café" + Chr( 13 ) + Chr( 10 ), "quoted-printable" )
   oPart:hHeaders[ "Content-Type" ] := "text/plain; charset=UTF-8"
   oMail:Attach( oPart )
   oPart := TIPMail():New( Chr( 0 ) + Chr( 255 ) + "naïve", "base64" )
   oPart:hHeaders[ "Content-Type" ] := 'application/octet-stream; name="a.bin"'
   oPart:hHeaders[ "Content-Disposition" ] := 'attachment; filename="a.bin"'
   oMail:Attach( oPart )
   oMail:SetHeader( "Résumé", "Zoë <zoe@example.com>", { "You <you@example.com>", "him@example.com" }, "cc@example.com" )
   c := oMail:ToString()
   ? c
   oBack := TIPMail():New()
   oBack:FromString( c )
   ? oBack:hHeaders[ "subject" ], oBack:GetFieldPart( "Content-Type" ), oBack:GetFieldOption( "content-type", "BOUNDARY" )
   ? oBack:CountAttachments(), oBack:IsMultiPart()
   FOR EACH oPart IN oBack:aAttachments
      ? oPart:GetContentType(), oPart:GetFileName(), hb_StrToHex( oPart:GetBody() )
   NEXT
   ? oBack:NextAttachment():GetBody() == "Text at the café" + Chr( 13 ) + Chr( 10 ), oBack:NextAttachment() != NIL, oBack:NextAttachment() == NIL
RETURN
