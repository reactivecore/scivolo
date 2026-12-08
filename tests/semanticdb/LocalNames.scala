package sdb9

object LocalNames:
  type Of = { type Req; def call(r: Int): Int }

  def nested(): Int = { class L { class M }; val after = 1; after }

  def forms(): Int =
    class A
    class B(x: Int)
    class C { val y = 1 }
    class D extends Object
    class I:
      def i = 3
    val last = 2
    last
