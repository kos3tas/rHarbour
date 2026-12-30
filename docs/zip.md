# ZIP archives

A program can make, read and change ZIP archives with the functions of the Harbour libraries `hbziparc` and `hbmzip` and of `hbzip` of xHarbour. They are a part of rHarbour: no library, DLL or `.hbc` file is needed. The archives are the usual ones, Windows, 7-Zip and `unzip` open them, and rHarbour opens theirs.

```harbour
PROCEDURE Main()

   // Packs all tables of the folder "data"
   IF hb_ZipFile( "backup.zip", "data" + hb_ps() + "*.dbf",,, .T. )
      ? "Files:", hb_GetFileCount( "backup.zip" )
   ENDIF

   // Unpacks them to another folder and creates it
   ? hb_UnzipFile( "backup.zip",, .T.,, "restored" )

   RETURN
```

## Whole archives

A name without an extension gets `.zip`.

| Function | What it does |
| --- | --- |
| `hb_ZipFile( cZip, cFile \| aFiles, [nLevel], [bFile], [lOverwrite], [cPassword], [lWithPath], [lWithDrive], [bProgress], [lFullPath], [cExclude \| aExclude] )` | packs files; `.T.` when the archive is written |
| `hb_UnzipFile( cZip, [bFile], [lWithPath], [cPassword], [cPath], [xFiles], [bProgress] )` | unpacks files; `.T.` when nothing failed |
| `hb_GetFilesInZip( cZip, [lVerbose] )` | names of the files; with `.T.` an array for each file: name, size, method, packed size, ratio in %, date with time, time, CRC as text, attributes, whether it has a password, comment |
| `hb_GetFileCount( cZip )` | number of files |
| `hb_ZipDeleteFiles( cZip, xFiles )` | deletes files; `.F.` when one of them is not there. An archive that has no more files is deleted |
| `hb_ZipWithPassword( cZip )` | whether the first file has a password |
| `hb_SetZipComment( cText )`, `hb_GetZipComment( cZip )` | comment for the archives made from now on; comment of an archive |

- Files are names or masks (`*.dbf`), one or an array of them. For an archive that exists already, numbers of files work as well.
- `nLevel` is 0 (only store) to 9 (smallest); without it 6 is used. Higher levels take longer and rarely save more than a few percent.
- Without `lOverwrite` the files are added to an archive that exists. A file of the same name is not replaced, the archive then has both; use `hb_ZipDeleteFiles()` first.
- `bFile` gets the name and number of each file, `bProgress` the bytes done and all bytes of the file.
- `lWithPath` keeps the folders of the names; when unpacking it creates them. `lFullPath` adds the current folder to relative names.
- Files that do not exist are left out without an error.

The names `hb_ZipFileByTDSpan()`, `hb_ZipFileByPKSpan()`, `hb_UnzipFileIndex()` and `hb_UnzipAllFile()` do the same work. Archives on several disks do not exist any more, in Harbour neither: the size of a part in `hb_ZipFileByTDSpan()` is not used.

## Step by step

The constants are in `hbmzip.ch`. Results are 0 or a negative code, `hb_zipErrorStr( n )` and `hb_unzipErrorStr( n )` give its name; from -200 down it is an error of the system: -200 minus the number of `FError()`.

```harbour
#include "hbmzip.ch"

PROCEDURE Main()

   LOCAL hZip := hb_zipOpen( "report.zip" )
   LOCAL hUnzip, cName, nSize

   hb_zipStoreFile( hZip, "logo.png", "images/logo.png" )
   hb_zipFileCreate( hZip, "report.txt", hb_DateTime() )      // data made by the program
   hb_zipFileWrite( hZip, "Total: 1250" )
   hb_zipFileClose( hZip )
   hb_zipClose( hZip )

   hUnzip := hb_unzipOpen( "report.zip" )
   DO WHILE .T.
      hb_unzipFileInfo( hUnzip, @cName,,,,,, @nSize )
      ? cName, nSize
      IF hb_unzipFileNext( hUnzip ) != UNZ_OK
         EXIT
      ENDIF
   ENDDO
   hb_unzipClose( hUnzip )

   RETURN
```

| Function | What it does |
| --- | --- |
| `hb_zipOpen( cZip, [nMode], [@cComment] )` | opens for writing: `HB_ZIP_OPEN_CREATE` a new archive, `HB_ZIP_OPEN_ADDINZIP` adds to one, `HB_ZIP_OPEN_CREATEAFTER` a new one behind the data of a file; `NIL` when it fails |
| `hb_zipStoreFile( hZip, cFile, [cName], [cPassword], [cComment], [lUnicode] )` | packs a whole file |
| `hb_zipStoreFileHandle( hZip, nHandle, cName, … )`, `hb_zipStoreFileMem( hZip, cData, cName, … )` | the same from an open file and from a string |
| `hb_zipFileCreate( hZip, cName, dDate, cTime, … )`, `hb_zipFileWrite()`, `hb_zipFileClose()` | writes one file by pieces |
| `hb_zipClose( hZip, [cComment] )` | writes the list of files; without it the archive is ready only when the program loses the variable |
| `hb_unzipOpen( cZip )`, `hb_unzipClose( hUnzip )` | opens for reading; `NIL` when it is not an archive |
| `hb_unzipGlobalInfo( hUnzip, @nFiles, @cComment )` | number of files and the comment |
| `hb_unzipFileFirst()`, `hb_unzipFileNext()`, `hb_unzipFilePos()`, `hb_unzipFileGoto()` | moves over the files |
| `hb_unzipFileInfo( hUnzip, @cName, @tTime, … )` | what the archive knows about the file |
| `hb_unzipExtractCurrentFile( hUnzip, [cFile], [cPassword] )` | unpacks a whole file with its folders, time and attributes |
| `hb_unzipExtractCurrentFileToHandle( hUnzip, nHandle, [cPassword] )`, `hb_unzipExtractCurrentFileToMem( hUnzip, [cPassword], @cData )` | the same to an open file and to a string |
| `hb_unzipFileOpen( hUnzip, [cPassword] )`, `hb_unzipFileRead( hUnzip, @cBuffer, [nLength] )`, `hb_unzipFileClose()` | reads one file by pieces |
| `hb_zipDeleteFile( cZip, cMask )` | deletes files from an archive |
| `hb_zipFileCRC32( cFile )` | CRC-32 of a file |

All parameters are in the editor and in the function reference of the HTML help.

## Passwords

The password protection is the old one of PKZIP 2, the same as in Harbour. Every program can read it, but somebody who wants to can break it. Do not rely on it for personal data. Archives with AES encryption (made by 7-Zip or WinZip) cannot be read.

## Names with accents

Names are stored in the code page of the program, as Harbour does it. That is right for archives exchanged between DOS programs and with Windows of the same language, when the program works in the OEM code page. With `lUnicode` set to `.T.` the name and the comment are stored in UTF-8 and every newer program shows them well. When reading, names in UTF-8 are converted to the code page of the program.

## Files over 4 GB

The format needs to know in advance that a file may be so large. `hb_ZipFile()`, `hb_zipStoreFile()` and `hb_zipStoreFileHandle()` see to it. For `hb_zipFileCreate()` give the size as the last, 13th parameter, which is an addition of rHarbour.

## Differences

From Harbour:

- `hb_UnzipFile()` returns `.F.` when the password is wrong or the data are damaged, as xHarbour does; Harbour returns `.T.` and leaves a broken file. rHarbour reads the first piece before it creates the file, so a wrong password normally does not destroy a file of the same name.
- `hb_UnzipFile()` with `lWithPath` creates the folders of the files, as xHarbour does. Without it a file whose folder does not exist is left out and the result stays `.T.`, as in Harbour.
- `hb_ZipFile()` returns `.F.` when the archive could not be written, for instance on a full disk.
- A name such as `../../file` or `C:\file` in an archive never leaves the folder it is unpacked to: `hb_UnzipFile()` leaves the file out and returns `.F.`, `hb_unzipExtractCurrentFile()` without a file name returns `UNZ_BADZIPFILE`.
- `hb_unzipExtractCurrentFile()` returns `UNZ_CRCERROR` for damaged data; Harbour says nothing.
- A password given for a file without one is not used; Harbour then reads nonsense.
- On Windows, `\` in the names is stored as `/`, which the format demands; masks fit both.
- `hb_ZipDeleteFiles()` takes numbers of files, too, as in xHarbour.
- `hb_zipStoreFileMem()` and `hb_unzipExtractCurrentFileToMem()` come from Harbour 3.4.
- The packed data differ from those of zlib in bytes, not in size.

From xHarbour:

- `lFullPath` and `aExclude` are in the order of Harbour. A program with the order of xHarbour works, too: rHarbour tells them by their types.
- `hb_GetFilesInZip( cZip, .T. )` gives the method and the attributes as numbers.
- `hb_SetDiskZip()`, `hb_ZipTestPK()`, `TransferFromZip()` and `SetZipReadOnly()` do nothing, as in Harbour.
