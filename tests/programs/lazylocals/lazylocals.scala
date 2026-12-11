import scala.deriving.Mirror

// The locals of lazy values of local classes and objects, in a by-name argument, a lambda, a
// class body, with a match, and in a super constructor argument.

trait CommonDerivation[TypeClass[_]]:
  def join[T](fromProduct: Product => T): TypeClass[T]

  inline def derivedMirrorProduct[A](product: Mirror.ProductOf[A]): TypeClass[A] =
    join(p => product.fromProduct(p))

trait ProductDerivation[TypeClass[_]] extends CommonDerivation[TypeClass]:
  inline def derivedMirror[A](using mirror: Mirror.Of[A]): TypeClass[A] =
    inline mirror match
      case product: Mirror.ProductOf[A] => derivedMirrorProduct[A](product)

  inline given derived[A](using Mirror.Of[A]): TypeClass[A] = derivedMirror[A]

trait Show[T]:
  def show(p: Product): String

object Show extends ProductDerivation[Show]:
  def join[T](fromProduct: Product => T): Show[T] = p => fromProduct(p).toString

class ByName:
  def in(body: => Any): Unit = body

  in {
    final case class SomeInt(int: Int) derives Show
    println(summon[Show[SomeInt]].show(Tuple1(1)))
  }

class InLambda:
  val f: () => Any = () => {
    object O:
      lazy val v: String =
        val t = "x"
        t + t
    println(O.v)
  }
  f()

class Captures(seed: String):
  println {
    val outer = seed + "o"
    var count = 0
    object O:
      lazy val v: String =
        val t = outer + "x"
        count += 1
        t + t
    class C:
      lazy val w: String =
        val t = O.v + outer
        lazy val inner =
          val u = t + count
          u + u
        inner
    O.v + (new C).w + count
  }

class Matched:
  println {
    object O:
      lazy val v: String = ("x": Any) match
        case s: String => s + s
        case other     => other.toString
    O.v
  }

class Base(val s: String)

class TopSuperArg extends Base({
  object O:
    lazy val v: String =
      val t = "x"
      t + t
  O.v
})

class SuperArgs:
  println {
    class Local extends Base({
      object O:
        lazy val v: String =
          val t = "y"
          t + t
      O.v
    })
    (new Local).s + (new TopSuperArg).s
  }

@main def lazylocals(): Unit =
  new ByName
  new InLambda
  new Captures("s")
  new Matched
  new SuperArgs
