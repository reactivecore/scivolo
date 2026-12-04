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
}
