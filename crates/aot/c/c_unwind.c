// Exceptions that leave Scala code C called: back to the Scala code that called that C function,
// past the C frames between, when that call was guarded (codegen/c_unwind.rs).
#include "state.h"
#include <setjmp.h>

// The guard of a call from Scala code into C, on the stack of `scivolo_aot_guarded_call`.
typedef struct {
    jmp_buf back;
} guard_t;

// Calls `thunk` with `env`, a call of a C function, as the innermost guarded call: an exception
// that leaves the Scala code this C function calls returns here at once, pending in the state.
void scivolo_aot_guarded_call(void (*thunk)(void *), void *env) {
    guard_t guard;
    void *outer = scivolo_aot_state.guard;
    if (_setjmp(guard.back) == 0) {
        scivolo_aot_state.guard = &guard;
        thunk(env);
    }
    scivolo_aot_state.guard = outer;
}

// Enters Scala code from C: no call is guarded while it runs. Returns the guard to restore.
void *scivolo_aot_scala_enter(void) {
    void *guard = scivolo_aot_state.guard;
    scivolo_aot_state.guard = 0;
    return guard;
}

// Leaves Scala code to C, restoring `guard`, and returns to the guarded call that called this C
// code if an exception is pending.
void scivolo_aot_scala_leave(void *guard) {
    scivolo_aot_state.guard = guard;
    if (guard != 0 && scivolo_aot_state.exception != 0)
        _longjmp(((guard_t *)guard)->back, 1);
}
