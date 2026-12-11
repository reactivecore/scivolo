// Local functions of a local class using both its instance and a value an enclosing local class
// captures: calls and closures between the functions staying in the class and those moved out.
trait M { def m: Int }

object twoinstances {
  def twice(n: => Int): Int = n + n

  def recursive(v: Int): M = new M {
    def m = {
      class Inner {
        def x = 1
        def both = {
          def g(n: Int): Int = if (n <= 0) x else h(n - 1) + x
          def h(n: Int): Int = v + g(n)
          g(3)
        }
      }
      new Inner().both
    }
  }

  def passed(v: Int): M = new M {
    def m = {
      class Inner {
        def x = 2
        def both = {
          def h(i: Int): Int = v + i
          def g(k: Int => Int): Int = k(x) + x
          def j(): Int = List(1, 2).map(h).sum + x
          def q(): Int = { def r(i: Int) = v * i; List(3).map(r).sum + x }
          g(h) * 10000 + j() * 100 + q()
        }
      }
      new Inner().both
    }
  }

  def defaults(v: Int): M = new M {
    def m = {
      class Inner {
        def x = 3
        def both = {
          def h(a: Int = v): Int = a + 1
          def g(b: Int = x): Int = h() + b
          def byName(n: => Int): Int = n * 2 + x
          def r(): Int = { def s() = v; byName(s()) + twice(s() + x) }
          g() * 10000 + r()
        }
      }
      new Inner().both
    }
  }

  def objectAndTrait(v: Int): M = new M {
    def m = {
      object Obj { def x = 5; def both = { def g() = { def h() = v; h() + x }; g() } }
      trait T { def x = 7; def both = { def g() = { def h() = v; h() + x }; g() } }
      val t = new T {}
      Obj.both * 100 + t.both
    }
  }

  def inherited(v: Int): M = new M {
    def m = {
      class Base { def x = 1; def both = { def g() = { def h() = v; h() + x }; g() } }
      class Sub extends Base {
        override def x = 2
        def more = { def g() = { def h() = v * 2; h() + x }; g() }
      }
      val s = new Sub()
      s.both * 100 + s.more
    }
  }

  def mutated(start: Int): M = {
    var v = start
    new M {
      def m = {
        class Inner {
          var x = 1
          def both = {
            def h(): Int = { v += 10; v }
            def g(): Int = { v += 1; x += 1; h() + x + v }
            g() + g()
          }
        }
        val r = new Inner().both
        v += 100
        r * 1000 + v
      }
    }
  }

  def lambdas(v: Int, w: Int): M = new M {
    def m = {
      class Inner {
        def x = 1
        def both = {
          def h() = List(1).map(i => i + v).sum
          def g() = List(1).map(i => h() + i + x + w).sum
          def k() = { val fn = (i: Int) => i + v; fn(x) + w }
          def q() = { val fn = (i: Int) => { def r() = v + i; r() }; fn(x) + x }
          g() * 10000 + k() * 10 + q()
        }
      }
      new Inner().both
    }
  }

  def main(args: Array[String]): Unit = {
    println(recursive(10).m)
    println(passed(10).m)
    println(defaults(10).m)
    println(objectAndTrait(10).m)
    println(inherited(10).m)
    val o = mutated(5)
    println(o.m)
    println(o.m)
    println(lambdas(10, 1000).m)
  }
}
