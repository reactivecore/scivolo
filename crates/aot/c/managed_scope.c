// The managed scope of Scala code C calls, in executables with multithreading: Scala Native's
// (externalThreads.c), entered and left with the thread's exception slot empty.
#include "state.h"
#include <stdint.h>
#include <stdio.h>

uintptr_t scalanative_enter_managed_automatic(void);
void scalanative_leave_managed(uintptr_t scope);
_Noreturn void scivolo_aot_stop(void);

// The depth of a scope, which Scala Native keeps above its lowest bit.
#define SCOPE_DEPTH(scope) ((scope) >> 1)

// Enters the managed scope of a call from C and returns it; Scala code the runtime runs on the
// way (adopting the thread, releasing ended ones) does not see a pending exception.
uintptr_t scivolo_aot_enter_managed(void) {
    void *pending = scivolo_aot_state.exception;
    scivolo_aot_state.exception = 0;
    uintptr_t scope = scalanative_enter_managed_automatic();
    scivolo_aot_state.exception = pending;
    return scope;
}

// Leaves `scope`, keeping the exception the call threw for its caller. Stops the program, as
// Scala Native's `scalanative_leave_managed_and_throw` does when no handler is found, if the
// exception leaves the outermost scope of a thread C created: no Scala code is below it.
void scivolo_aot_leave_managed(uintptr_t scope) {
    void *thrown = scivolo_aot_state.exception;
    if (thrown != 0 && SCOPE_DEPTH(scope) == 1 && !scivolo_aot_state.main_thread &&
        !scivolo_aot_state.scala_thread) {
        fprintf(stderr, "ScalaNative Fatal Error: Unhandled exception escaping native callback\n");
        scivolo_aot_stop();
    }
    scivolo_aot_state.exception = 0;
    scalanative_leave_managed(scope);
    scivolo_aot_state.exception = thrown;
}
