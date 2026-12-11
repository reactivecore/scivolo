// Local classes in local classes reading a value an enclosing local class captures, through the
// outer accessors of the local classes between.
trait M { def m: Int }

object nestedlocals {
  def plain(v: Int): M = new M {
    def m = {
      class A {
        def run = {
          class B { def y = v }
          new B().y
        }
      }
      new A().run
    }
  }

  def three(v: Int): M = new M {
    def m = {
      class A {
        def run = {
          class B {
            def run = {
              class C { def y = v + 1 }
              new C().y
            }
          }
          new B().run
        }
      }
      new A().run
    }
  }

  def mutated(start: Int): M = new M {
    def m = {
      var v = start
      class A {
        def run = {
          class B { def bump() = { v += 1; v } }
          val b = new B()
          b.bump()
          b.bump()
        }
      }
      val r = new A().run
      r * 100 + v
    }
  }

  def lambda(v: Int): M = new M {
    def m = {
      class A {
        def run = {
          class B { def y = List(1, 2).map(_ + v).sum }
          new B().y
        }
      }
      new A().run
    }
  }

  def extending(v: Int): M = new M {
    def m = {
      class A {
        def run = {
          class Base(val k: Int) { def b = k * 2 }
          class B extends Base(3) { def y = v + b }
          new B().y
        }
      }
      new A().run
    }
  }

  def inConstructor(v: Int): M = new M {
    def m = {
      class A {
        val r = {
          class B { def y = v }
          new B().y
        }
      }
      new A().r
    }
  }

  def inTrait(v: Int): M = new M {
    def m = {
      class A {
        def run = {
          trait T { def y = v }
          new T {}.y
        }
      }
      new A().run
    }
  }

  def twoInstances(v: Int): M = new M {
    def m = {
      class A {
        def run = {
          class B {
            def x = 1
            def both = { def g() = { def h() = v; h() + x }; g() }
          }
          new B().both
        }
      }
      new A().run
    }
  }

  def main(args: Array[String]): Unit = {
    println(plain(41).m)
    println(three(41).m)
    println(mutated(40).m)
    println(lambda(41).m)
    println(extending(41).m)
    println(inConstructor(41).m)
    println(inTrait(41).m)
    println(twoInstances(41).m)
  }
}
