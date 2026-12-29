/*
 * Makes the package of rHarbour for the system it runs on:
 *
 *    dist/rharbour-<version>-windows-x64.zip
 *    dist/rharbour-<version>-linux-x64.tar.gz
 *
 * with the compiler, the help, the tools DBU, rTab and smt2fpt, samples,
 * the extension for VS Code and the licenses. The compiler is taken from
 * source/rharbour/target/release, or from the folder given as an argument.
 */

#ifdef __PLATFORM__WINDOWS
   #define EXE        ".exe"
   #define SYSTEM     "windows"
#else
   #define EXE        ""
   #define SYSTEM     "linux"
#endif

STATIC s_cFolder       // the folder being packed, with a slash at the end

PROCEDURE Main( cBinaries )

   LOCAL cVersion, cName, cCompiler, cPackage, cTool, cFile

   cBinaries := hb_defaultValue( cBinaries, "source/rharbour/target/release" )
   cCompiler := cBinaries + "/rharbour" + EXE
   IF ! hb_FileExists( "tools/release/release.prg" )
      Fail( "Run the program from the root of the repository." )
   ENDIF
   IF ! hb_FileExists( cCompiler )
      Fail( cCompiler + " is missing, run `cargo build --release` in source/rharbour first." )
   ENDIF

   cVersion := ProjectVersion()
   IF ! Lower( Output( cCompiler, "--version" ) ) = "rharbour " + Lower( cVersion )
      Fail( cCompiler + " is not the version " + cVersion + ", build it again." )
   ENDIF

   cName := "rharbour-" + cVersion + "-" + SYSTEM + "-x64"
   s_cFolder := "dist/" + cName + "/"
   IF hb_DirExists( s_cFolder ) .AND. ! hb_DirRemoveAll( s_cFolder )
      Fail( s_cFolder + " cannot be deleted, is a program from it running?" )
   ENDIF
   hb_DirBuild( s_cFolder )

   Copy( cCompiler, "rharbour" + EXE )
   FOR EACH cTool IN { "dbu", "rtab", "smt2fpt" }
      Call( cCompiler, "build tools/" + cTool + "/" + cTool + ".hbp -o " + s_cFolder + cTool + EXE )
   NEXT
   Call( cCompiler, "run tools/help/help.hbp -- " + s_cFolder + "help" )

   FOR EACH cFile IN { "samples/demo.prg", "samples/excel.prg", "samples/stock.hbp", "samples/stock.prg", ;
         "LICENSE", "LICENSE-EXCEPTION", "NOTICE.md", "THIRD-PARTY-LICENSES.txt" }
      Copy( cFile, cFile )
   NEXT
   Copy( "tools/release/LICENSE-GPL-3", "LICENSE-GPL-3" )
   CopyFolder( "tools/editors/vscode/", "vscode/" )
   hb_MemoWrit( s_cFolder + "README.txt", StrTran( StrTran( ;
      hb_MemoRead( "tools/release/README.txt" ), Chr( 13 ), "" ), "<version>", cVersion ) )

   cPackage := Pack( cName )
   hb_MemoWrit( "dist/" + cPackage + ".sha256", ;
      hb_SHA256( hb_MemoRead( "dist/" + cPackage ) ) + "  " + cPackage + Chr( 10 ) )
   ? "dist/" + cPackage, hb_ntos( Round( hb_FSize( "dist/" + cPackage ) / 1048576, 1 ) ) + " MB"
   ?

   RETURN

STATIC PROCEDURE Fail( cText )

   ? cText
   ?
   ErrorLevel( 1 )
   QUIT

/* The version in the workspace of Cargo. */
STATIC FUNCTION ProjectVersion()

   LOCAL cLine

   FOR EACH cLine IN hb_ATokens( StrTran( hb_MemoRead( "source/rharbour/Cargo.toml" ), Chr( 13 ), "" ), Chr( 10 ) )
      IF Left( cLine, 7 ) == "version"
         RETURN hb_TokenGet( cLine, 2, '"' )
      ENDIF
   NEXT
   Fail( "There is no version in source/rharbour/Cargo.toml." )

   RETURN ""

STATIC FUNCTION Program( cFile )
#ifdef __PLATFORM__WINDOWS
   cFile := StrTran( cFile, "/", "\" )
#endif
   RETURN '"' + cFile + '" '

STATIC FUNCTION Output( cProgram, cArguments )

   LOCAL cOut := "", cErr := ""

   IF hb_processRun( Program( cProgram ) + cArguments,, @cOut, @cErr ) != 0
      Fail( cProgram + " " + cArguments + hb_eol() + cOut + cErr )
   ENDIF

   RETURN cOut

STATIC PROCEDURE Call( cProgram, cArguments )

   LOCAL cOut

   ? cArguments
   cOut := AllTrim( StrTran( StrTran( Output( cProgram, cArguments ), Chr( 13 ), "" ), Chr( 10 ), " " ) )
   IF ! Empty( cOut )
      ? "   " + cOut
   ENDIF

   RETURN

/* Copies a file into the package, cTarget is its name there. */
STATIC PROCEDURE Copy( cSource, cTarget )

   IF "/" $ cTarget
      hb_DirBuild( s_cFolder + Left( cTarget, RAt( "/", cTarget ) ) )
   ENDIF
   IF hb_FCopy( cSource, s_cFolder + cTarget ) != 0
      Fail( cSource + " cannot be copied." )
   ENDIF

   RETURN

STATIC PROCEDURE CopyFolder( cSource, cTarget )

   LOCAL aFile

   FOR EACH aFile IN Directory( cSource + "*", "D" )
      IF "D" $ aFile[ 5 ]
         IF ! Left( aFile[ 1 ], 1 ) == "."
            CopyFolder( cSource + aFile[ 1 ] + "/", cTarget + aFile[ 1 ] + "/" )
         ENDIF
      ELSE
         Copy( cSource + aFile[ 1 ], cTarget + aFile[ 1 ] )
      ENDIF
   NEXT

   RETURN

/* tar is a part of Windows since version 10 and makes a zip as well; the
   full path avoids another tar, for example the one of Git. */
STATIC FUNCTION Pack( cName )

#ifdef __PLATFORM__WINDOWS
   LOCAL cPackage := cName + ".zip"
   LOCAL cTar := GetEnv( "SystemRoot" ) + "\System32\tar.exe", cOptions := "-a -c -f "
#else
   LOCAL cPackage := cName + ".tar.gz"
   LOCAL cTar := "tar", cOptions := "--owner=0 --group=0 -c -z -f "
#endif

   FErase( "dist/" + cPackage )
   Output( cTar, cOptions + "dist/" + cPackage + " -C dist " + cName )

   RETURN cPackage
