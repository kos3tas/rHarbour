/*
 * Constants of the serial port functions COM_* of CT in rHarbour.
 *
 * Written for rHarbour: the names and values are those that programs
 * written for CA-Clipper Tools (ctcom.ch of Harbour's hbct) use.
 */

#ifndef _CTCOM_CH
#define _CTCOM_CH

/* Modem control register (COM_MCR()) */
#define MCR_ERROR             0
#define MCR_DTR               1
#define MCR_RTS               2
#define MCR_OUT_1             4
#define MCR_OUT_2             8
#define MCR_LOOP              16

/* Modem status register (COM_MSR()) */
#define MSR_ERROR             0
#define MSR_DELTA_CTS         1
#define MSR_DELTA_DSR         2
#define MSR_TERI              4
#define MSR_DELTA_DCD         8
#define MSR_CTS               16
#define MSR_DSR               32
#define MSR_RI                64
#define MSR_DCD               128

/* Line status register (COM_LSR()) */
#define LSR_ERROR             0
#define LSR_DATA_READY        1
#define LSR_OVERRUN_ERR       2
#define LSR_PARITY_ERR        4
#define LSR_FRAMING_ERR       8
#define LSR_BREAK             16
#define LSR_TRANS_HOLD_EMPTY  32
#define LSR_TRANS_EMPTY       64

/* Send mode (COM_SMode()) */
#define SMODE_EMPTY           1
#define SMODE_SOFT            2
#define SMODE_HARD            4
#define SMODE_RFLUSH          8

/* Polynomials (COM_CRC()) */
#define Parity                3
#define LCR_8                 257
#define CRC_12                5011
#define CRC_16_X25            69665
#define CRC_16                98309

#endif
