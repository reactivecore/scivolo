/* The C libraries of linked.scala: compiled once for each, with the library's name defined. */
#ifdef scivoloancestor
int scivolo_ancestor(void) { return 1; }
#endif

/* Used by scivolofunction only, whose name sorts after this one's. */
#ifdef scivolobase
int scivolo_base(int x) { return 2 * x; }
#endif

#ifdef scivolofunction
int scivolo_base(int x);
int scivolo_function(int x) { return scivolo_base(x); }
#endif

#ifdef scivolomethod
int scivolo_method(void) { return 3; }
#endif

#ifdef scivolovariable
int scivolo_variable = 4;
#endif

#ifdef scivolovariadic
#include <stdarg.h>
int scivolo_variadic(int n, ...) {
  va_list args;
  int sum = 0;
  va_start(args, n);
  for (int i = 0; i < n; i++) sum += va_arg(args, int);
  va_end(args);
  return sum;
}
#endif
