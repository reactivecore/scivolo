// Local methods and lambdas in local methods of field initializers that read a value an enclosing local
// class captures (#847).
trait M { def m: String }

object initializerfunctions {
  def methods(v: Int): M = new M {
    def m = {
      class Inner {
        val x = 1
        val w = { def g() = { def h() = v * 3; h() + x }; g() }
      }
      new Inner().w.toString
    }
  }

  def lambdas(v: Int): M = new M {
    def m = {
      class Inner {
        val x = 1
        val z = { def g() = List(1, 2).map(i => i + v).sum + x; g() }
        println("z")
        val w = { def g() = { def h(i: Int) = v * 3 + i; List(1, 2).map(i => h(i) + x).sum }; g() }
      }
      val in = new Inner()
      s"${in.z} ${in.w}"
    }
  }

  def nested(v: Int, u: Int): M = new M {
    def m = {
      class Inner(p: Int) {
        val x = 7
        val w = {
          def g(i: Int) = {
            def h(j: Int) = { def k(n: Int) = s"$v-$u-$n"; k(j) + s"/$u-$v-$j" }
            h(i + 1) + s":$x-$p-$i"
          }
          g(p)
        }
      }
      new Inner(5).w
    }
  }

  def inConstructorToo(v: Int): M = new M {
    def m = {
      class Inner {
        val x = 2
        val w = { def h(i: Int) = v * 10 + i; def g() = h(x); h(1) + g() * 1000 }
      }
      new Inner().w.toString
    }
  }

  trait R { def r(n: Int): Int }

  class Top(a: Int) {
    // The lambda and the method around it go where `f` goes.
    def lambdaInMethod(b: Int): String = {
      def f(i: Int): Int = i * 10 + a
      val m = new R {
        val x = { def g(p: Int) = List(p).map(i => f(i) + b).sum; g(1) }
        def r(n: Int) = { def g(p: Int) = List(p).map(i => f(i)).sum; g(n) + x }
      }
      m.r(2).toString
    }

    def secondary(b: Int): Int = {
      class C(p: Int) {
        def this(s: String) = this({
          def f(i: Int): Int = i + s.length
          val m = new R { val x = { def g(p: Int) = List(p).map(i => f(i) + a).sum; g(b) }; def r(n: Int) = x + n }
          m.r(1)
        })
        def q = p
      }
      new C("ab").q
    }

    // `E` calls `f` from functions lifted into `Top`.
    def memberClass(b: Int): String = {
      def f(i: Int): Int = i * 10 + a
      class D(q: Int) {
        val k = 7
        class E(z: Int) {
          val x = { def g(p: Int) = List(p).map(i => f(i)).sum; g(1) }
          val y = { def g(p: Int) = { def h(o: Int) = f(o) + k; List(p).map(i => f(i) + h(i)).sum }; g(z) }
          def n = { def g(p: Int) = f(p); g(z) }
        }
      }
      val d = new D(10)
      val e = new d.E(20)
      s"${e.x} ${e.y} ${e.n}"
    }

    // `h` and the lambda calling it are in a field initializer of a trait in a local class.
    def memberTrait: Int = {
      def one(p: Int): Int = p + 1
      val l = (i: Int) => {
        def f: Int = {
          val g = (j: Int) => a
          class C {
            trait Q { val v = { def h(k: Int): Int = one(i) + k; List(1).map(x => h(x)).sum } }
            class K extends Q
            def m: Int = new K().v
          }
          new C().m + g(1)
        }
        f
      }
      l(2)
    }
  }

  def main(args: Array[String]): Unit = {
    println(methods(10).m)
    println(lambdas(10).m)
    println(nested(1, 2).m)
    println(inConstructorToo(3).m)
    println(new Top(3).lambdaInMethod(5))
    println(new Top(3).secondary(5))
    println(new Top(3).memberClass(5))
    println(new Top(3).memberTrait)
  }
}
