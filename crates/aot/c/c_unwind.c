// Exceptions that leave C code: back to the Scala code that called it, past the C frames between,
// when that call was guarded (codegen/c_unwind.rs): calls of the program's C functions, which may
// call Scala code back, and the collector's slow path, which may throw an OutOfMemoryError.
#include "state.h"
#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

// The guard of a call from Scala code into C, on the stack of the C function that made it.
typedef struct {
    jmp_buf back;
} guard_t;

// Calls `thunk` with `env`, a call of a C function, as the innermost guarded call: an exception
// that leaves the Scala code this C function calls returns here at once, pending in the state.
void scivolo_aot_guarded_call(void (*thunk)(void *), void *env) {
    guard_t guard = {0};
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

// Stops the program for an exhausted heap.
_Noreturn static void out_of_heap(void) {
    fprintf(stderr, "[ScalaNative GC|Error] Out of heap space allocation\n");
    fflush(stdout);
    _Exit(1);
}

// Throws `exc`, an OutOfMemoryError of the collector, to the innermost guarded call; stops the
// program when none runs.
void scalanative_throw(void *exc) {
    if (scivolo_aot_state.guard == 0)
        out_of_heap();
    scivolo_aot_state.exception = exc;
    _longjmp(((guard_t *)scivolo_aot_state.guard)->back, 1);
}

void *scalanative_GC_alloc(void *info, uint64_t size);
void *scalanative_GC_alloc_array(void *info, uint64_t length, uint64_t stride);
void *scivolo_gc_allocator(void);
void *scivolo_gc_try_alloc(void *info, uint64_t size, void *allocator);
void *scivolo_gc_try_alloc_array(void *info, uint64_t length, uint64_t stride, void *allocator);

// Allocates through the collector's slow path, as a guarded call: an array of `n` elements of
// `stride` bytes if `stride` is not 0, else an object of `n` bytes. NULL with the OutOfMemoryError
// pending when the heap is exhausted.
static void *alloc_slow(void *info, uint64_t n, uint64_t stride) {
    guard_t guard = {0};
    void *outer = scivolo_aot_state.guard;
    void *volatile allocated = 0;
    if (_setjmp(guard.back) == 0) {
        scivolo_aot_state.guard = &guard;
        allocated = stride != 0 ? scalanative_GC_alloc_array(info, n, stride) : scalanative_GC_alloc(info, n);
    }
    scivolo_aot_state.guard = outer;
    scivolo_aot_state.allocator = scivolo_gc_allocator();
    return allocated;
}

// What compiled code calls where `scivolo_gc_try_alloc` gave NULL: a zeroed object of `size` bytes
// with metadata `info`, or NULL with an OutOfMemoryError pending.
void *scivolo_aot_new_slow(void *info, int64_t size) { return alloc_slow(info, size, 0); }

// The same for `scivolo_gc_try_alloc_array`: a zeroed array of `length` elements of `stride` bytes.
void *scivolo_aot_new_array_slow(void *info, int64_t length, int64_t stride) {
    return alloc_slow(info, length, stride);
}

// Stops the program when the heap is exhausted for an allocation `allocated` the runtime makes.
static void *or_exit(void *allocated) {
    if (allocated == 0)
        out_of_heap();
    return allocated;
}

// A zeroed object of `size` bytes with metadata `info`; stops the program when the heap is exhausted.
void *scivolo_aot_alloc(void *info, int64_t size) {
    void *object = scivolo_gc_try_alloc(info, size, scivolo_aot_state.allocator);
    return object != 0 ? object : or_exit(scivolo_aot_new_slow(info, size));
}

// A zeroed array of `length` elements of `stride` bytes with metadata `info`; stops the program
// when the heap is exhausted.
void *scivolo_aot_alloc_array(void *info, int64_t length, int64_t stride) {
    void *array = scivolo_gc_try_alloc_array(info, length, stride, scivolo_aot_state.allocator);
    return array != 0 ? array : or_exit(scivolo_aot_new_array_slow(info, length, stride));
}
