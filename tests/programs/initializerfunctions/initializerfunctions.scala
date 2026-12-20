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

  def main(args: Array[String]): Unit = {
    println(methods(10).m)
    println(lambdas(10).m)
    println(nested(1, 2).m)
    println(inConstructorToo(3).m)
  }
}
