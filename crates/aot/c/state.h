// The state of the thread that runs compiled code; its address is in the pinned register while
// compiled code runs (codegen/thread_state.rs).
#ifndef SCIVOLO_AOT_STATE_H
#define SCIVOLO_AOT_STATE_H

#include <stddef.h>
#include <stdint.h>

typedef struct {
    // The thrown object while it propagates to a handler (ADR 0028).
    void *exception;
    // Below this stack pointer a compiled function throws StackOverflowError.
    char *stack_limit;
    // The collector's allocator of the thread (scivolo_gc_allocator), set when C enters compiled
    // code and after a slow allocation, and the address of the mark byte of address 0 (scivolo_gc_marks).
    void *allocator;
    uintptr_t marks;
    // The stack that runs: its lowest usable address and the address past its end.
    char *stack_low, *stack_high;
    // The bytes from `stack_low` to the usual `stack_limit`, and the lowest address a fault at
    // which is an overflow of the stack.
    size_t margin;
    char *fault_low;
    // Whether this is the main thread, and whether Scala code started it.
    int main_thread, scala_thread;
    // The thread's alternate stack for signal handlers.
    void *signal_stack;
    // The current `java.lang.Thread` and native thread objects.
    void *thread[2];
    // The innermost guarded call from Scala code into C while C code runs (c_unwind.c), else 0.
    void *guard;
} scivolo_aot_state_t;

// The offsets compiled code uses: EXCEPTION, STACK_LIMIT, ALLOCATOR and MARKS in codegen/thread_state.rs.
_Static_assert(offsetof(scivolo_aot_state_t, exception) == 0, "EXCEPTION");
_Static_assert(offsetof(scivolo_aot_state_t, stack_limit) == 8, "STACK_LIMIT");
_Static_assert(offsetof(scivolo_aot_state_t, allocator) == 16, "ALLOCATOR");
_Static_assert(offsetof(scivolo_aot_state_t, marks) == 24, "MARKS");

#ifdef SCALANATIVE_MULTITHREADING_ENABLED
#define THREAD_LOCAL __thread
#else
#define THREAD_LOCAL
#endif

// The state of the calling thread, a collector root while the thread runs compiled code.
extern THREAD_LOCAL scivolo_aot_state_t scivolo_aot_state;

#endif
