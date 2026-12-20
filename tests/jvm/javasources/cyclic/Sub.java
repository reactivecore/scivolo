package cyclicj;

import cyclic.Z;
import cyclic.Z.*;

public class Sub extends Z.Base implements Z.Mark {
  public Sub(int n) { super(n); }

  public static <X extends Z.F<X>> X same(X x) { return x; }
  public static <X extends Z.Bound> X first(X x) { return x; }

  public static class Nested implements Z.T { }

  public static class Rec extends Z.F<Rec> {
    public Rec self() { return this; }
  }

  public static class Holder<X extends Bound> {
    private final X x;
    public Holder(X x) { this.x = x; }
    public Item<X> item() { return new Item<>(x); }
  }
}
