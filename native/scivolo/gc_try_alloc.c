// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); copied and changed:
//   nativelib/src/main/resources/scala-native/gc/immix_commix/ScalaNativeGC.c
//   nativelib/src/main/resources/scala-native/gc/immix/Allocator.h
// The collector's allocation without its slow path, for executables, which take the slow path
// where an OutOfMemoryError it throws can return to them (crates/aot/c/c_unwind.c).

#include <stddef.h>
#include <string.h>
#include "immix/Allocator.h"
#include "immix/MutatorThread.h"
#include "immix/State.h"
#include "immix_commix/utils/MathUtils.h"
#include "nativeThreadTLS.h"
#include "shared/GCTypes.h"

// The largest object `zero` clears without a call, in bytes.
#define INLINE_ZERO 128

// Clears `size` bytes, a multiple of ALLOCATION_ALIGNMENT, from `start`.
static inline void zero(word_t *start, size_t size) {
    if (size > INLINE_ZERO) {
        memset(start, 0, size);
        return;
    }
    char *at = (char *)start;
    for (char *end = at + size; at < end; at += ALLOCATION_ALIGNMENT) {
        memset(at, 0, ALLOCATION_ALIGNMENT);
        // Keeps the compiler from making the loop a call of memset.
        __asm__("" : "+r"(at));
    }
}

// The allocator of the calling thread, the same until the collector's record of the thread ends;
// an empty one without such a record.
Allocator *scivolo_gc_allocator(void) {
    static Allocator none;
    return currentMutatorThread == NULL ? &none : &currentMutatorThread->allocator;
}

// What compiled code allocates with itself (crates/aot/src/codegen/allocation.rs).
_Static_assert(offsetof(Allocator, cursor) == 8, "CURSOR");
_Static_assert(offsetof(Allocator, limit) == 16, "LIMIT");
_Static_assert(ALLOCATION_ALIGNMENT == 16, "ALIGNMENT");
_Static_assert(om_allocated == 2 && sizeof(ObjectMeta) == 1, "ALLOCATED");

// The address the mark byte of address 0 would have: that of an object at `p` is `p` / 16 bytes on.
uintptr_t scivolo_gc_marks(void) {
    if (heap.bytemap == NULL)
        return 0;
    return (uintptr_t)heap.bytemap->data - (uintptr_t)heap.bytemap->firstAddress / ALLOCATION_ALIGNMENT;
}

// Allocates `size` bytes with metadata `info` from the block of `allocator`, that of the calling
// thread, as `scalanative_GC_alloc` does; NULL when that takes its slow path, for a large object or a
// full block, and when `allocator` is NULL.
void *scivolo_gc_try_alloc(Rtti *info, size_t size, Allocator *allocator) {
    size = MathUtils_RoundToNextMultiple(size, ALLOCATION_ALIGNMENT);
    if (size >= LARGE_BLOCK_SIZE || allocator == NULL)
        return NULL;
    word_t *start = allocator->cursor;
    word_t *end = (word_t *)((uint8_t *)start + size);
    if (start == NULL || end > allocator->limit)
        return NULL;
    allocator->cursor = end;
    zero(start, size);
    ObjectMeta_SetAllocated(Bytemap_Get(heap.bytemap, start));
    __builtin_prefetch(start + 36, 0, 3);
    Object *object = (Object *)start;
    object->rtti = info;
    return object;
}

// Allocates an array of `length` elements of `stride` bytes with metadata `info`, as
// `scalanative_GC_alloc_array` does; NULL when that takes its slow path.
void *scivolo_gc_try_alloc_array(Rtti *info, size_t length, size_t stride, Allocator *allocator) {
    size_t size;
    if (__builtin_mul_overflow(length, stride, &size) || __builtin_add_overflow(size, (size_t)info->size, &size))
        return NULL;
    ArrayHeader *array = scivolo_gc_try_alloc(info, size, allocator);
    if (array == NULL)
        return NULL;
    array->length = length;
    array->stride = stride;
    return array;
}
