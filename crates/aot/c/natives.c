// Natives the VM implements in Rust, for executables: the current thread, stack guards (no-ops:
// stack.c guards the stack; thread_life.c with multithreading), and the LLVM intrinsics Scala
// Native's code calls.
#include "state.h"
#include <math.h>
#include <stdint.h>

void scalanative_assignCurrentThread(void *thread, void *native) {
    scivolo_aot_state.thread[0] = thread;
    scivolo_aot_state.thread[1] = native;
}
void *scalanative_currentThread(void) { return scivolo_aot_state.thread[0]; }
void *scalanative_currentNativeThread(void) { return scivolo_aot_state.thread[1]; }

#ifndef SCALANATIVE_MULTITHREADING_ENABLED
void scalanative_setupCurrentThreadInfo(void *stack_bottom, int32_t stack_size, int8_t main) {}
void scalanative_StackOverflowGuards_setup(int main) {}
void scalanative_StackOverflowGuards_reset(void) {}
void scalanative_StackOverflowGuards_close(void) {}
#endif
int64_t scalanative_StackOverflowGuards_size(void) { return 0; }
int64_t scalanative_Throwable_sizeOfExceptionWrapper(void) { return 0; }

#define UNARY(name, fn)                                                                            \
    double scivolo_aot_llvm_##name##_f64(double x) { return fn(x); }                               \
    float scivolo_aot_llvm_##name##_f32(float x) { return fn##f(x); }
#define BINARY(name, fn)                                                                           \
    double scivolo_aot_llvm_##name##_f64(double x, double y) { return fn(x, y); }                  \
    float scivolo_aot_llvm_##name##_f32(float x, float y) { return fn##f(x, y); }
UNARY(ceil, ceil)
UNARY(floor, floor)
UNARY(sqrt, sqrt)
UNARY(fabs, fabs)
UNARY(log, log)
UNARY(log10, log10)
UNARY(log2, log2)
UNARY(exp, exp)
UNARY(exp2, exp2)
UNARY(sin, sin)
UNARY(cos, cos)
UNARY(trunc, trunc)
UNARY(rint, rint)
UNARY(round, round)
UNARY(nearbyint, nearbyint)
BINARY(pow, pow)
BINARY(maxnum, fmax)
BINARY(minnum, fmin)
BINARY(copysign, copysign)
double scivolo_aot_frem_f64(double x, double y) { return fmod(x, y); }
float scivolo_aot_frem_f32(float x, float y) { return fmodf(x, y); }
int32_t scivolo_aot_llvm_ctlz_i32(int32_t x, int8_t undef) { return x ? __builtin_clz(x) : 32; }
int64_t scivolo_aot_llvm_ctlz_i64(int64_t x, int8_t undef) { return x ? __builtin_clzll(x) : 64; }
int32_t scivolo_aot_llvm_cttz_i32(int32_t x, int8_t undef) { return x ? __builtin_ctz(x) : 32; }
int64_t scivolo_aot_llvm_cttz_i64(int64_t x, int8_t undef) { return x ? __builtin_ctzll(x) : 64; }
void scivolo_aot_llvm_donothing(void) {}
int32_t scivolo_aot_llvm_ctpop_i32(int32_t x) { return __builtin_popcount(x); }
int64_t scivolo_aot_llvm_ctpop_i64(int64_t x) { return __builtin_popcountll(x); }
