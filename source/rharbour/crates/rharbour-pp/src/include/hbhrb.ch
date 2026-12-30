/*
 * hbhrb.ch – flags of hb_hrbLoad() and hb_hrbGetFunList(). Loading modules is not available yet.
 * Part of rHarbour.
 */

#ifndef RH_HBHRB_CH
#define RH_HBHRB_CH

#define HB_HRB_BIND_DEFAULT          0x0
#define HB_HRB_BIND_LOCAL            0x1
#define HB_HRB_BIND_OVERLOAD         0x2
#define HB_HRB_BIND_FORCELOCAL       0x3
#define HB_HRB_BIND_MODEMASK         0x3
#define HB_HRB_BIND_LAZY             0x4

#define HB_HRB_ARG_PRGNAME           0x10

#define HB_HRB_FUNC_PUBLIC           0x1
#define HB_HRB_FUNC_STATIC           0x2
#define HB_HRB_FUNC_LOCAL            0x3
#define HB_HRB_FUNC_EXTERN           0x4

#endif
