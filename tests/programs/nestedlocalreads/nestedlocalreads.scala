class Base(val x: Int)

abstract class Early { def make(): Int; val r = make() }

object nestedlocalreads {
  def objectInObject(k: Int) = {
    object L { object M { val v = k } }
    L.M.v
  }

  def classInClass(k: Int) = {
    class L { class M { val v = k + 1 }; def m = new M }
    new L().m.v
  }

  def outsideCreation(k: Int) = {
    class L { class M { val v = k + 2 } }
    val l = new L
    new l.M().v
  }

  def statement(k: String) = {
    object L { object M { println("M sees " + k) } }
    L.M
    ()
  }

  def threeDeep(k: Int) = {
    object L { object M { object N { val v = k * 3 } } }
    L.M.N.v
  }

  def lambdas(k: Int) = {
    object L { object M { val g = () => k + 4; val h = List(1, 2).map(_ + k) } }
    (L.M.g(), L.M.h)
  }

  def parentArgs(k: Int) = {
    object L { object M extends Base(k + 5) }
    L.M.x
  }

  def secondary(k: Int) = {
    class L { class M(val a: Int) { def this() = this(k + 6) }; def m = new M() }
    new L().m.a
  }

  def inLocalCtor(k: Int) = {
    class L { class M { val v = k + 7 }; val m = new M }
    new L().m.v
  }

  def subclass(k: Int) = {
    class L { class M { val v = k + 8 }; class N extends M { val w = k + 9 }; def n = new N }
    val n = new L().n
    (n.v, n.w)
  }

  def mixed(k: Int, j: Int) = {
    class L { def get = j; class M { val v = k + get; def g = k * 2 } }
    val l = new L
    val m = new l.M
    (m.v, m.g)
  }

  def traitInit(k: Int) = {
    object L { trait T { val v = k + 10 }; object M extends T }
    L.M.v
  }

  def inSuperCtor(k: Int) = {
    class L extends Early { class M { val v = k + 11 }; def make() = new M().v }
    new L().r
  }

  def objectInSuperCtor(k: String) = {
    class L extends Early { object M { val v = k.length }; def make() = M.v }
    new L().r
  }

  def traitInObject(k: Int) = {
    class L { object O { trait T { val v = k + 12 }; class C extends T }; def c = new O.C }
    new L().c.v
  }

  def traitInLambda(k: Int) = {
    val g = (j: Int) => {
      class L { trait T { val v = k + j }; class C extends T; def c = new C }
      new L().c.v
    }
    g(13)
  }

  def traitInMethod(k: Int) = {
    class L {
      def f(j: Int) = {
        class Q { trait T { val v = k + j }; class C extends T; def c = new C }
        new Q().c.v
      }
    }
    new L().f(14)
  }

  def main(args: Array[String]): Unit = {
    println(objectInObject(42))
    println(classInClass(1))
    println(outsideCreation(1))
    statement("hi")
    println(threeDeep(2))
    println(lambdas(10))
    println(parentArgs(1))
    println(secondary(1))
    println(inLocalCtor(1))
    println(subclass(1))
    println(mixed(3, 4))
    println(traitInit(1))
    println(inSuperCtor(1))
    println(objectInSuperCtor("abc"))
    println(traitInObject(1))
    println(traitInLambda(1))
    println(traitInMethod(1))
  }
}
