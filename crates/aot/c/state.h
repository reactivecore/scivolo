// The state of the thread that runs compiled code; its address is in the pinned register while
// compiled code runs (codegen/thread_state.rs).
#ifndef SCIVOLO_AOT_STATE_H
#define SCIVOLO_AOT_STATE_H

#include <stddef.h>

typedef struct {
    // The thrown object while it propagates to a handler (ADR 0028).
    void *exception;
    // Below this stack pointer a compiled function throws StackOverflowError.
    char *stack_limit;
    // The stack: its lowest address and the address past its end.
    char *stack_low, *stack_high;
    // `stack_limit` while the stack's reserve is open, and whether it is.
    char *saved_limit;
    int overflowing;
    // The current `java.lang.Thread` and native thread objects.
    void *thread[2];
} scivolo_aot_state_t;

// The offsets compiled code uses: EXCEPTION and STACK_LIMIT in codegen/thread_state.rs.
_Static_assert(offsetof(scivolo_aot_state_t, exception) == 0, "EXCEPTION");
_Static_assert(offsetof(scivolo_aot_state_t, stack_limit) == 8, "STACK_LIMIT");

#ifdef SCALANATIVE_MULTITHREADING_ENABLED
#define THREAD_LOCAL __thread
#else
#define THREAD_LOCAL
#endif

// The state of the calling thread; the main thread's is a collector root.
extern THREAD_LOCAL scivolo_aot_state_t scivolo_aot_state;

#endif
