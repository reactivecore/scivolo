object Outer {
  trait S4 { type E; def e: E }
  trait U4 { self: S4 { type E = Inner.T } => def v: Int = e }
  object Inner { type T = Int }
  class C4 extends S4 with U4 { type E = Inner.T; def e = 4 }
}

@main def Test(): Unit =
  println(new Outer.C4().v)
