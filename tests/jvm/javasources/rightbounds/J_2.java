public class J_2 extends D<A> {

  public J_2() {
    super(null);
  }

  public static D<B> getDB() {
    return new D<B>(new B());
  }

  public static final D<Object> fieldDO = new D<Object>("DO");

  public static void useDA(D<A> ds) {}

  public static <X extends D<A>> void genericDA() {}

  public static D<?> getOK() {return null;}

  public static java.util.List<D<String>> nestedDS(D<String>[] ds, D<String>... more) {return null;}

  public static <X extends java.util.List<D<String>>> void boundDS() {}

  public static class ListDS extends java.util.ArrayList<D<String>> {}
}
