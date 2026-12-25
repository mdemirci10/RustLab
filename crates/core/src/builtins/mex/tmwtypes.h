/* Number types used by MEX files; part of RustLab. */
#ifndef RL_TMWTYPES_H
#define RL_TMWTYPES_H
#include <stddef.h>
#include <stdint.h>
typedef int8_t int8_T;
typedef uint8_t uint8_T;
typedef int16_t int16_T;
typedef uint16_t uint16_T;
typedef int32_t int32_T;
typedef uint32_t uint32_T;
typedef int64_t int64_T;
typedef uint64_t uint64_T;
typedef float real32_T;
typedef double real64_T;
typedef double real_T;
typedef unsigned char boolean_T;
typedef char char_T;
typedef int int_T;
typedef unsigned uint_T;
typedef unsigned char byte_T;
typedef struct { real_T re, im; } creal_T;
typedef struct { real_T re, im; } creal64_T;
typedef struct { real32_T re, im; } creal32_T;
typedef struct { int8_T re, im; } cint8_T;
typedef struct { uint8_T re, im; } cuint8_T;
typedef struct { int16_T re, im; } cint16_T;
typedef struct { uint16_T re, im; } cuint16_T;
typedef struct { int32_T re, im; } cint32_T;
typedef struct { uint32_T re, im; } cuint32_T;
typedef size_t mwSize;
typedef size_t mwIndex;
typedef ptrdiff_t mwSignedIndex;
#define MWSIZE_MAX SIZE_MAX
#endif
