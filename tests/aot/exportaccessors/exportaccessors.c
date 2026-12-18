/* Calls the accessors exportaccessors.scala exports. */

int scivolo_get_counter(void);
void scivolo_set_counter(int x);
int get_limit(void);
int get_step(void);
void set_step(int x);
long long scivolo_base(void);
int scivolo_get_total(void);
void scivolo_set_total(int x);
int scivolo_tenfold(void);
int scivolo_seven(void);

int scivolo_accessors(void) {
  scivolo_set_total(scivolo_get_total() * 3);
  set_step(get_step() + 1);
  scivolo_set_counter(scivolo_get_counter() + 40);
  return scivolo_get_counter() + get_limit() + get_step() + (int)scivolo_base() + scivolo_tenfold()
    + scivolo_seven();
}
