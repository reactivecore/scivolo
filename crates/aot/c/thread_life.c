// A thread's start and end, and its stops for the collector, in executables with
// multithreading.
#include "state.h"
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>

void scalanative_GC_add_roots(void *low, void *high);
void scalanative_GC_remove_roots(void *low, void *high);
void scalanative_GC_set_mutator_thread_state(int state);
void scalanative_GC_yield(void);
void scivolo_GC_switch_stack(void *low, void *high);
void scivolo_aot_thread_stack(char **low, char **high);
void scivolo_aot_stack_init(char *low, char *high);
void scivolo_aot_stack_close(void);

// `GC_MutatorThreadState_Managed` of ScalaNativeGC.h.
#define MANAGED 0

// Sets up a thread at its first entry into compiled code: its stack bounds, limit and signal
// stack, and its state as a collector root.
void scivolo_aot_thread_enter(void) {
    char *low, *high;
    scivolo_aot_thread_stack(&low, &high);
    scivolo_aot_stack_init(low, high);
    scalanative_GC_add_roots(&scivolo_aot_state, &scivolo_aot_state + 1);
}

// Gives the collector the bounds of the calling thread's stack.
void scalanative_setupCurrentThreadInfo(void *stack_bottom, int32_t stack_size, bool main) {
    if (!main)
        scivolo_GC_switch_stack(scivolo_aot_state.stack_low, scivolo_aot_state.stack_high);
}

// Stack guards are set up at a thread's first entry (scivolo_aot_thread_enter).
void scalanative_StackOverflowGuards_setup(int main) {}
void scalanative_StackOverflowGuards_reset(void) {}

// Undoes scivolo_aot_thread_enter when a thread other than main ends; called once by the
// thread's Scala code and again by the collector's thread end.
void scalanative_StackOverflowGuards_close(void) {
    if (scivolo_aot_state.stack_high == 0 || scivolo_aot_state.main_thread)
        return;
    scalanative_GC_remove_roots(&scivolo_aot_state, &scivolo_aot_state + 1);
    scivolo_aot_stack_close();
}

// Waits for a running collection to end, `errno` unchanged; the poll of compiled code calls it.
void scivolo_aot_gc_yield(void) {
    int saved = errno;
    scalanative_GC_yield();
    errno = saved;
}

// Takes part in collections again after a blocking call, `errno` unchanged.
void scivolo_aot_blocking_leave(void) {
    int saved = errno;
    scalanative_GC_set_mutator_thread_state(MANAGED);
    errno = saved;
}
