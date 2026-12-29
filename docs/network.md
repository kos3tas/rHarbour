# Networking: `hb_inet*` sockets and the TIP library

rHarbour has Harbour sockets (`hb_inet*`) and the TIP library (hbtip of
Harbour 3.2): sending and receiving mail (SMTP, POP3), HTTP and FTP, all of
them also encrypted (TLS). Programs written for Harbour 3.2 with
`#require "hbtip"` and `hbssl` compile unchanged. The line `#require "hbtip"`
does nothing, the library is built in.

## Sockets

- A socket is a **number** in rHarbour (a pointer, type "P", in Harbour), so
  `ValType()` returns "N". `hb_inetIsSocket()` tells whether a number belongs
  to an open socket. An invalid socket in an argument is argument error 3012
  as in Harbour.
- Error codes of `hb_inetErrorCode()`: 0 no error, -1 timeout, -2 the other
  side closed the connection, -3 buffer overflow, -4 closed socket, -5 bad
  address (also a server name that was not found); otherwise the system code
  (Windows 10061 = connection refused, Linux 111). The text of
  `hb_inetErrorDesc()` comes from the system, in English.
- `hb_inetTimeout()` in milliseconds applies to connecting, reading and
  writing; -1 waits without a limit.
- `hb_inetPeriodCallback()` is not supported (native functions do not call
  blocks). `hb_inetGetAlias()` and `hb_inetIfInfo()` return an empty array.
- `hb_inetPort()` of a server returns the actual port even if 0 was given
  (Harbour returns the given one).

## Encryption (TLS)

TLS is done by the **rustls** library (with the ring cryptography) and
Mozilla's root certificates (webpki-roots), compiled directly into
`rharbour.exe`. Neither OpenSSL nor any other DLL is needed. Building on
Windows requires a C compiler (cl.exe from the Visual Studio Build Tools,
which is usually installed along with Rust).

rHarbour extensions (Harbour does not have them, TIP uses them):

| Function | Meaning |
| --- | --- |
| `hb_inetTLSConnect( nSocket, [cServer] )` | turns on TLS on a connected socket (right after connecting or as STARTTLS); `cServer` is the name in the certificate |
| `hb_inetIsTLS( nSocket )` | is the connection encrypted? |
| `hb_inetTLSVerify( [lOn] )` | verification of the server certificate (default .T.); returns the previous state |

**Difference from Harbour:** Harbour with hbssl does not verify the server
certificate, rHarbour does. A connection to a server with its own (self-signed)
certificate is therefore refused with the text "invalid peer certificate". For
such a server call `hb_inetTLSVerify( .F. )` before connecting.

## The TIP library

Classes and functions have the same names and parameters as in hbtip of
Harbour 3.2; the code is our own (`lib/tip.prg`, `lib/tipcli.prg`).

| Class / function | Contents |
| --- | --- |
| `TUrl` | splits an address `proto://user:password@server:port/path/file?query`; the user may contain `@` (the last `@` before the server is taken) |
| `TIPClient` | common base: `Open()`, `Read()`, `Write()`, `Close()`, `nConnTimeout`, `SocketCon`, `cReply`, a trace of the communication (`xTrace`) |
| `TIPClientSMTP` | `Open( , lTLS )`, `OpenSecure( , lSSL )`, `Auth()` (LOGIN), `AuthPlain()`, `AuthCramMD5()`, `lAuthLogin`, `lAuthPlain`, `lTLS`, `Write()`, `Commit()`, `SendMail( oTIPMail )` |
| `TIPClientPOP` | `Open()`, `OpenDigest()` (APOP), `Stat()`, `List()`, `UIDL()`, `Retrieve()`, `Top()`, `Delete()`, `CountMail()`, `RetrieveAll()` |
| `TIPClientHTTP` | `Get()`, `Post()`, `Put()`, `Delete()`, `Head()`, `Read()` (also `chunked`), `ReadHeaders()`, `hHeaders`, `hFields`, `hCookies`, `nReplyCode`, `PostMultiPart()` with `Attach()`, `WriteAll()` |
| `TIPClientFTP` | `UploadFile()`, `DownloadFile()`, `ListFiles()`, `List()`, `Nlst()`, `FileSize()`, `Cwd()`, `Pwd()`, `Mkd()`, `Rmd()`, `Dele()`, `Rename()`, `MPut()`, `MGet()`, `Read()`/`Write()` |
| `TIPMail` | a message and MIME parts: `SetBody()`, `SetEncoder()`, `SetCharset()`, `Attach()`, `SetHeader()`, `ToString()`, `FromString()`, `GetFieldPart()`, `GetFieldOption()`, `AttachFile()`, `DetachFile()` |
| encoders | `tip_GetEncoder()`: base64, quoted-printable, url, 7bit, 8bit |
| functions | `tip_MailSend()` (old name `hb_SendMail()`), `tip_MailAssemble()`, `tip_GetRawEmail()`, `tip_GetNameEmail()`, `tip_TimeStamp()`, `tip_FileNameMimeType()`, `tip_FileMimeType()`, `tip_MimeType()`, `tip_URLEncode()`, `tip_URLDecode()`, `tip_QPEncode()`, `tip_QPDecode()`, `tip_HtmlSpecialChars()`, `tip_FAttrToUmask()` |

Encrypted protocols: `https`, `smtps` (port 465) and `pop3s`/`pops` (995)
connect directly over TLS; SMTP with `OpenSecure()` uses STARTTLS if the
server offers it. `ftps://` uses `AUTH TLS` and encrypts the data connections
as well.

Differences from hbtip:

- FTP supports only passive mode (`bUsePasv` can be set, but data always go
  through `PASV`). If the server returns the address 0.0.0.0 in its reply to
  `PASV`, the address of the server is used.
- The trace of the communication (`xTrace` = .T., a file name or a block)
  records sent (`>>`) and received (`<<`) lines; passwords are not in it.
- Headers of `TIPMail` and HTTP are a case-insensitive hash; hash keys are
  sorted in rHarbour, so message headers go in alphabetical order.
- SMTP doubles a dot at the start of a body line (RFC 5321).

## Other functions

TIP also brought general Harbour functions: `hb_MD5()`, `hb_MD5File()`,
`hb_SHA1()`, `hb_SHA256()`, `hb_SHA384()`, `hb_SHA512()`, `hb_HMAC_MD5()`,
`hb_HMAC_SHA1()`, `hb_HMAC_SHA256()`, `hb_HMAC_SHA384()`,
`hb_HMAC_SHA512()`, `hb_CRC32()`, `hb_base64Encode()`, `hb_base64Decode()`,
`hb_StrToHex()`, `hb_HexToStr()`, `hb_UTCOffset()`, `hb_MilliSeconds()`,
`hb_HGetDef()`, `hb_HSetDef()`, `hb_HCaseMatch()`, `hb_HAutoAdd()`,
`hb_HKeepOrder()`, `hb_HBinary()`, `hb_HScan()`, `hb_HEval()`, `hb_HMerge()`,
`hb_AScan()`, `hb_ASort()`, `hb_At()`, `hb_SToD()`, `hb_CStr()`,
`hb_DirSepAdd()`, `hb_FSize()`. `hb_Translate()`, `hb_cdpExists()` and
`hb_cdpUniID()` know `UTF8`. In `FOR EACH` the messages of the loop variable
`:__enumIndex()`, `:__enumValue()`, `:__enumKey()`, `:__enumBase()`,
`:__enumIsFirst()` and `:__enumIsLast()` work.

## What was tried

Golden tests `inet_local` (sockets on 127.0.0.1) and `tip_funcs` (TUrl,
encoders, digests, TIPMail). The clients were tried on Linux against test
servers: SMTP with STARTTLS, SMTPS, AUTH LOGIN/PLAIN, attachments; POP3; HTTP
with Basic authorisation, `chunked`, cookies, POST, HTTPS; FTP (upload,
download, listing, deleting). Not tried on Windows yet.
