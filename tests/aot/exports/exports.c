/* Calls the functions exports.scala exports, also on a thread it creates. */
#include <pthread.h>

int scivolo_twice(int x);
int thrice(int x);
void add_counter(int x);
int scivolo_init_value(void);

int scivolo_call(int x) {
  add_counter(thrice(x));
  return scivolo_init_value();
}

static void *twice_on_thread(void *arg) {
  int *x = arg;
  *x = scivolo_twice(*x);
  return 0;
}

int scivolo_call_on_thread(int x) {
  pthread_t thread;
  if (pthread_create(&thread, 0, twice_on_thread, &x) != 0) return -1;
  pthread_join(thread, 0);
  return x;
}
