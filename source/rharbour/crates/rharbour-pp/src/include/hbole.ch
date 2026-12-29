/*
 * hbole.ch – variant types and result codes of OLE (win_oleCreateObject(),
 * __oleVariantNew(), win_oleError()).
 * Part of rHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (contrib/hbwin/hbole.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2012 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef HBOLE_CH_
#define HBOLE_CH_

#define WIN_VT_EMPTY                  0
#define WIN_VT_NULL                   1
#define WIN_VT_I2                     2
#define WIN_VT_I4                     3
#define WIN_VT_R4                     4
#define WIN_VT_R8                     5
#define WIN_VT_CY                     6
#define WIN_VT_DATE                   7
#define WIN_VT_BSTR                   8
#define WIN_VT_DISPATCH               9
#define WIN_VT_ERROR                  10
#define WIN_VT_BOOL                   11
#define WIN_VT_VARIANT                12
#define WIN_VT_UNKNOWN                13
#define WIN_VT_DECIMAL                14
#define WIN_VT_I1                     16
#define WIN_VT_UI1                    17
#define WIN_VT_UI2                    18
#define WIN_VT_UI4                    19
#define WIN_VT_I8                     20
#define WIN_VT_UI8                    21
#define WIN_VT_INT                    22
#define WIN_VT_UINT                   23
#define WIN_VT_VOID                   24
#define WIN_VT_HRESULT                25
#define WIN_VT_PTR                    26
#define WIN_VT_SAFEARRAY              27
#define WIN_VT_CARRAY                 28
#define WIN_VT_USERDEFINED            29
#define WIN_VT_LPSTR                  30
#define WIN_VT_LPWSTR                 31
#define WIN_VT_RECORD                 36
#define WIN_VT_INT_PTR                37
#define WIN_VT_UINT_PTR               38
#define WIN_VT_FILETIME               64
#define WIN_VT_BLOB                   65
#define WIN_VT_STREAM                 66
#define WIN_VT_STORAGE                67
#define WIN_VT_STREAMED_OBJECT        68
#define WIN_VT_STORED_OBJECT          69
#define WIN_VT_BLOB_OBJECT            70
#define WIN_VT_CF                     71
#define WIN_VT_CLSID                  72
#define WIN_VT_VERSIONED_STREAM       73
#define WIN_VT_BSTR_BLOB              0x0fff
#define WIN_VT_VECTOR                 0x1000
#define WIN_VT_ARRAY                  0x2000
#define WIN_VT_BYREF                  0x4000
#define WIN_VT_RESERVED               0x8000
#define WIN_VT_ILLEGAL                0xffff
#define WIN_VT_ILLEGALMASKED          0x0fff
#define WIN_VT_TYPEMASK               0x0fff
#define WIN_CO_E_CLASSSTRING          0x800401F3
#define WIN_OLE_E_WRONGCOMPOBJ        0x8004000E
#define WIN_REGDB_E_WRITEREGDB        0x80040151
#define WIN_REGDB_E_CLASSNOTREG       0x80040154
#define WIN_E_PENDING                 0x8000000A
#define WIN_E_NOTIMPL                 0x80004001
#define WIN_E_NOINTERFACE             0x80004002
#define WIN_E_POINTER                 0x80004003
#define WIN_E_ABORT                   0x80004004
#define WIN_E_FAIL                    0x80004005
#define WIN_E_UNEXPECTED              0x8000FFFF
#define WIN_E_ACCESSDENIED            0x80070005
#define WIN_E_HANDLE                  0x80070006
#define WIN_E_OUTOFMEMORY             0x8007000E
#define WIN_E_INVALIDARG              0x80070057
#define WIN_DISP_E_UNKNOWNINTERFACE   0x80020001
#define WIN_DISP_E_MEMBERNOTFOUND     0x80020003
#define WIN_DISP_E_PARAMNOTFOUND      0x80020004
#define WIN_DISP_E_TYPEMISMATCH       0x80020005
#define WIN_DISP_E_UNKNOWNNAME        0x80020006
#define WIN_DISP_E_NONAMEDARGS        0x80020007
#define WIN_DISP_E_BADVARTYPE         0x80020008
#define WIN_DISP_E_EXCEPTION          0x80020009
#define WIN_DISP_E_OVERFLOW           0x8002000A
#define WIN_DISP_E_BADINDEX           0x8002000B
#define WIN_DISP_E_UNKNOWNLCID        0x8002000C
#define WIN_DISP_E_ARRAYISLOCKED      0x8002000D
#define WIN_DISP_E_BADPARAMCOUNT      0x8002000E
#define WIN_DISP_E_PARAMNOTOPTIONAL   0x8002000F
#define WIN_DISP_E_BADCALLEE          0x80020010
#define WIN_DISP_E_NOTACOLLECTION     0x80020011
#define WIN_DISP_E_DIVBYZERO          0x80020012
#define WIN_DISP_E_BUFFERTOOSMALL     0x80020013

#endif
