import scala.scalajs.js

object OverrideDefaults {
  def main(args: Array[String]): Unit = {
    class Parent extends js.Object {
      def bar(x: Int, y: Int = 1): Int = x + y
      def dependent(x: Int)(y: Int = x + 1): Int = x + y
      def foobar(x: Int): Int = bar(x)
    }

    class Child extends Parent {
      override def bar(x: Int, y: Int): Int = x - y
      override def dependent(x: Int)(y: Int): Int = x - y
    }

    val foo = new Child
    println(foo.bar(4, 5))
    println(foo.bar(4))
    println(foo.foobar(3))
    println(foo.dependent(8)())
    val parent: Parent = foo
    println(parent.bar(4))
    println(parent.dependent(8)())
    val dyn = foo.asInstanceOf[js.Dynamic]
    println(dyn.bar(4))
    println(dyn.dependent(8))

    object InheritDefault extends TraitWithDefault {
      def foo(x: js.UndefOr[Int]): Int = x.getOrElse(5)
    }
    println(InheritDefault.foo())
    println(InheritDefault.asInstanceOf[js.Dynamic].foo())
    println(InheritDefault.foo(10))
  }

  trait TraitWithDefault extends js.Object {
    def foo(x: js.UndefOr[Int] = js.undefined): Int
  }
}
