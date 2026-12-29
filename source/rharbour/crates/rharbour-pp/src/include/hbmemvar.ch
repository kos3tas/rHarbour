/* Kinds of memory variables for __mvScope() and __mvDbgInfo(). */

#ifndef HB_MEMVAR_CH_
#define HB_MEMVAR_CH_

#define HB_MV_NOT_FOUND        -2   /* the name is not known at all */
#define HB_MV_UNKNOWN          -1   /* the variable does not exist now */
#define HB_MV_ERROR             0
#define HB_MV_PUBLIC            1
#define HB_MV_PRIVATE_GLOBAL    2   /* PRIVATE of a caller */
#define HB_MV_PRIVATE_LOCAL     4   /* PRIVATE of this function */
#define HB_MV_PRIVATE           6   /* any PRIVATE */

#endif
