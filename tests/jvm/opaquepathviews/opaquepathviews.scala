import scala.language.implicitConversions

/** Conversions of an opaque type named by its path (`Ids.Id`) or its simple name inside its object. */
class M(val n: String) { def me: String = n; def plus(i: Int): String = n + i }
object M { implicit def any[A](a: A): M = M("any") }

class L[A]
class Tc[A](val n: String)
object Tc { given low: [A] => Tc[A] = Tc("any") }

object Imported { implicit def i(x: Int): M = M("int") }

object Outer {
  def m(x: M): String = x.n
  def tc[A](x: A)(using t: Tc[A]): String = t.n

  object Methods {
    implicit def i(x: Int): M = M("int")
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${m(y)}, name ${m(z)}, literal ${m(2)}, ascribed ${m(2: Ids.Id)}, ${m(2: Id)}"
    }
  }

  object Values {
    given i: Conversion[Int, M] = _ => M("int")
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${m(y)}, name ${m(z)}, literal ${m(2)}"
    }
  }

  object Within {
    object Ids {
      opaque type Id = Int
      implicit def i(x: Int): M = M("int")
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${m(y)}, name ${m(z)}, literal ${m(2)}"
    }
  }

  object Local {
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      def s = { implicit def i(x: Int): M = M("int"); s"path ${m(y)}, literal ${m(2)}" }
    }
  }

  object ByImport {
    import Imported.*
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${m(y)}, name ${m(z)}, literal ${m(2)}"
    }
  }

  object InnerImport {
    object Ids {
      opaque type Id = Int
      import Imported.*
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${m(y)}, name ${m(z)}, literal ${m(2)}"
    }
  }

  object ToOpaque {
    implicit def i(x: String): Int = x.length
    object Ids {
      opaque type Id = Int
      implicit def j(x: String): Id = -1
      def f(x: Ids.Id): Int = x
      def g(x: Id): Int = x
      val s = s"path ${f("abc")}, name ${g("abc")}"
    }
  }

  object Arguments {
    implicit def i(x: L[Int]): M = M("ints")
    object Ids {
      opaque type Id = Int
      val y: L[Ids.Id] = L[Int]
      val z: L[Id] = L[Int]
      val s = s"path ${m(y)}, name ${m(z)}, plain ${m(L[Int])}"
    }
  }

  object Bounded {
    implicit def i[A <: Int](x: A): M = M("int")
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${m(y)}, name ${m(z)}, literal ${m(2)}"
    }
  }

  object Constructor {
    implicit def i(x: List[Int]): M = M("ints")
    object Ids {
      opaque type F[A] = List[A]
      val y: Ids.F[Int] = List(1)
      val z: F[Int] = List(1)
      val s = s"path ${m(y)}, name ${m(z)}, plain ${m(List(1))}"
    }
  }

  object Givens {
    given i: Tc[Int] = Tc("int")
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${tc(y)}, name ${tc(z)}, literal ${tc(2)}"
    }
  }
}

@main def opaquepathviews(): Unit = {
  import Outer.*
  println(s"Methods: ${Methods.Ids.s}")
  println(s"Values: ${Values.Ids.s}")
  println(s"Within: ${Within.Ids.s}")
  println(s"Local: ${Local.Ids.s}")
  println(s"ByImport: ${ByImport.Ids.s}")
  println(s"InnerImport: ${InnerImport.Ids.s}")
  println(s"ToOpaque: ${ToOpaque.Ids.s}")
  println(s"Arguments: ${Arguments.Ids.s}")
  println(s"Bounded: ${Bounded.Ids.s}")
  println(s"Constructor: ${Constructor.Ids.s}")
  println(s"Givens: ${Givens.Ids.s}")
}
