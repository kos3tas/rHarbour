// Xbase++ flags of DllCall() and DllPrepareCall()
#ifndef _DLL_CH
#define _DLL_CH

#define DLL_SYSTEM              0x04
#define DLL_CDECL               0x08
#define DLL_STDCALL             0x20
#ifdef __PLATFORM__WINDOWS
#define DLL_OSAPI               DLL_STDCALL
#else
#define DLL_OSAPI               DLL_CDECL
#endif

#define DLL_CALLMODE_COPY       0
#define DLL_CALLMODE_NORMAL     DLL_CALLMODE_COPY

#endif
