trait M { def m: String }

object anonouterread {
  def anonNoVal(v: Int): M = new M {
    def m = new M {
      def m = { class B { def y = v + 7 }; new B().y.toString }
    }.m
  }

  def anonVal(v: Int): M = new M {
    def m = {
      val inner = new M {
        def m = { class B { def y = v + 8 }; new B().y.toString }
      }
      inner.m
    }
  }

  def named(v: Int): M = {
    class O extends M {
      def m = new M {
        def m = { class B { def y = v + 9 }; new B().y.toString }
      }.m
    }
    new O
  }

  def main(args: Array[String]): Unit = {
    println(anonNoVal(1).m)
    println(anonVal(2).m)
    println(named(3).m)
  }
}
