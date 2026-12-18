package javaboundlib

object Calls {
  inline def foo(j: JavaBound, y: Cloneable & java.io.Serializable): String = j.foo(y)
  inline def same(j: JavaBound, y: Cloneable & java.io.Serializable): Cloneable = j.same(y)
}
