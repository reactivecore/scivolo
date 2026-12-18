import java.io.Serializable;

public interface J_1 {
  default <T extends Cloneable & Serializable> String foo(T x) {
    return "foo";
  }
}
