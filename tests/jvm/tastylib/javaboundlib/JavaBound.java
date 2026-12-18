package javaboundlib;

import java.io.Serializable;

public class JavaBound {
  public <T extends Object & Serializable> String foo(T x) {
    return "foo1";
  }

  public <T extends Cloneable & Serializable> String foo(T x) {
    return "foo2";
  }

  public <T extends Cloneable & Serializable> T same(T x) {
    return x;
  }
}
