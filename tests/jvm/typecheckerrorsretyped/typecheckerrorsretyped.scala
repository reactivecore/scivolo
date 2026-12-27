import scala.compiletime.testing.{Error, typeCheckErrors, typeChecks}

sealed trait Fruit[T <: Fruit[T]] extends Product with Serializable
final case class Apple(family: String) extends Fruit[Apple]
final case class Orange(color: Int) extends Fruit[Orange]
case class Basket[T <: Fruit[T]](fruits: List[T])

enum FruitEnum[T <: FruitEnum[T]] {
  case Apple(family: String) extends FruitEnum[FruitEnum.Apple]
  case Orange(color: Int) extends FruitEnum[FruitEnum.Orange]
}
case class EnumBasket[T <: FruitEnum[T]](fruits: List[T])

final class Sink[-In, +L](val n: Int) {
  def zip[In1 <: In, L1 >: L <: In1](that: Sink[In1, L1]): Sink[In1, L1] = new Sink[In1, L1](n + that.n)
}

class W {
  def m(a: Int): Int = a
  def n(a: Int): Int = a
  def two(a: Int, b: Int): Int = a
  def list(a: List[Int]): Int = 1
  def text(a: String, b: Int): Int = 1
  def label(a: String): String = a
  def ints(a: List[Int]): List[Int] = a
  def function(a: Int => Int): Int = 1
  def scalaInt(a: scala.Int): Int = a
  def default(a: Int, b: Int = 1): Int = 1
}
case class C(a: Int)
case class C2(a: Int, b: Int)
class D(a: Int)
class D2(a: Int, b: Int = 2)

object Test {
  val oneFruit: Basket[Apple] = Basket(List(Apple("golden")))
  val oneEnum: EnumBasket[FruitEnum.Apple] = EnumBasket(List(FruitEnum.Apple("golden")))
  val w = new W
  val c2 = C2(1, 2)
  val ints: List[Int] = Nil
  def own(a: Int, b: Int = 1): Int = a

  def show(code: String, errors: List[Error]): Unit = {
    println(code)
    errors.foreach(e => println(s"  ${e.column}: ${e.message.replace("\n", " ")}"))
  }

  def main(args: Array[String]): Unit = {
    show("infix", typeCheckErrors("oneFruit.copy(fruits = oneFruit.fruits :+ Orange(0))"))
    show("enum", typeCheckErrors("oneEnum.copy(fruits = oneEnum.fruits :+ FruitEnum.Orange(0))"))
    show("list", typeCheckErrors("w.list(ints :+ \"s\")"))

    show("nested", typeCheckErrors("w.m(w.n(\"s\"))"))
    show("nested twice", typeCheckErrors("w.m(w.m(w.n(\"s\")))"))
    show("nested infix", typeCheckErrors("w m w.n(\"s\")"))
    show("apply", typeCheckErrors("C(w.n(\"s\"))"))
    show("constructor", typeCheckErrors("new D(w.n(\"s\"))"))
    show("other parameter type", typeCheckErrors("w.text(w.n(\"s\"), 1)"))
    show("written alike", typeCheckErrors("w.text(w.label(1), 1)"))
    show("applied type", typeCheckErrors("w.list(w.ints(1))"))
    show("qualified Int", typeCheckErrors("w.m(w.scalaInt(\"s\"))"))
    show("library", typeCheckErrors("ints.take(w.n(\"s\"))"))
    show("library twice", typeCheckErrors("ints.take(ints.apply(\"s\"))"))
    show("function value", typeCheckErrors("w.function(x => w.function(1))"))
    show("typed function value", typeCheckErrors("w.function((x: Int) => w.function(1))"))
    show("both", typeCheckErrors("w.two(w.n(\"s\"), w.n(\"t\"))"))
    show("second own", typeCheckErrors("w.two(w.n(\"s\"), \"t\")"))
    show("first own", typeCheckErrors("w.two(\"s\", w.n(\"t\"))"))
    show("both own", typeCheckErrors("w.m(w.two(\"s\", \"t\"))"))

    show("default", typeCheckErrors("w.default(\"s\")"))
    show("own default", typeCheckErrors("own(\"s\")"))
    show("copy", typeCheckErrors("c2.copy(a = \"s\")"))
    show("copy last", typeCheckErrors("c2.copy(b = \"s\")"))
    show("copy nested", typeCheckErrors("c2.copy(a = w.n(\"s\"))"))
    show("constructor default", typeCheckErrors("new D2(\"s\")"))

    println(typeChecks("new Sink[Int, String](1).zip(new Sink[Int, String](2))"))
    println(typeChecks("new Sink[Any, String](1).zip(new Sink[Any, String](2))"))
  }
}
