package proxyorder

object Outer:
  def make(k: Int): () => Int =
    class C:
      lazy val v: Int = k + 1
      def get = k + v
    val c = new C
    () => c.get
