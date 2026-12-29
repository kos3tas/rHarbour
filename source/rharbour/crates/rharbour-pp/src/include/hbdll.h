// Flags of DllCall() and DllPrepareCall()
#ifndef __DLL_H
#define __DLL_H

#define DC_MICROSOFT            0x0000
#define DC_BORLAND              0x0001
#define DC_CALL_CDECL           0x0010
#define DC_CALL_STD             0x0020
#define DC_RETVAL_MATH4         0x0100   // the result is a float
#define DC_RETVAL_MATH8         0x0200   // the result is a double

#endif
