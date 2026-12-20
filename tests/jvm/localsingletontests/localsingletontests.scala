object localsingletontests {
  def main(args: Array[String]): Unit = {
    enum Color { case Red, Green }
    object Local { val inner = new Object }
    val text = new String("a")

    val lambda = (c: Color) => c.isInstanceOf[Color.Red.type]
    println(s"${lambda(Color.Red)} ${lambda(Color.Green)}")

    val both = new Function1[Any, Boolean] {
      def apply(a: Any): Boolean = a.isInstanceOf[Color.Green.type & Color]
    }
    println(s"${both(Color.Red)} ${both(Color.Green)} ${both(1)}")

    val either = new Function1[Any, Boolean] {
      def apply(a: Any): Boolean = a.isInstanceOf[Color.Green.type | Int]
    }
    println(s"${either(Color.Red)} ${either(Color.Green)} ${either(1)}")

    class Nested {
      def local(a: Any): Boolean = a.isInstanceOf[Local.type]
      def member(a: Any): Boolean = a.isInstanceOf[Local.inner.type]
      def value(a: Any): Boolean = a.isInstanceOf[text.type]
    }
    val n = new Nested
    println(s"${n.local(Local)} ${n.local(text)}")
    println(s"${n.member(Local.inner)} ${n.member(Local)}")
    println(s"${n.value(text)} ${n.value(new String("a"))}")

    def deeper(a: Any): Boolean = {
      def test: Boolean = a.isInstanceOf[Color.Red.type]
      test
    }
    println(s"${deeper(Color.Red)} ${deeper(Color.Green)}")

    var count = 0
    def next(): Any = { count += 1; Color.Red }
    val once = () => next().isInstanceOf[Color.Red.type]
    println(s"${once()} $count")
  }
}
