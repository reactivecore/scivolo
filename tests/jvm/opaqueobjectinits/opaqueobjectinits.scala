object Called {
  println("Called")
  opaque type T = Int
  def t: T = 1
  object In { println("Called.In"); inline def v: T = t }
  def in: In.type = { println("in()"); In }
}
object Unused {
  println("Unused")
  opaque type T = Int
  def u = 2
  object In { println("Unused.In"); inline def w: Int = u }
  def in: In.type = In
}
object Around {
  println("Around")
  opaque type T = Int
  object Own { println("Around.Own"); opaque type S = String; def s: S = "s"; inline def v: S = s }
}
object Both {
  println("Both")
  opaque type T = Int
  object Own { println("Both.Own"); opaque type S = String; def s: S = "s"; inline def v: S = s; inline def w: Int = 3 }
  def own: Own.type = Own
}
object Plain {
  println("Plain")
  opaque type T = Int
  object In { println("Plain.In"); inline def one: Int = 1 }
}

@main def opaqueobjectinits(): Unit =
  println(Called.in.v)
  println(Unused.in.w)
  println(Around.Own.v)
  println(Both.own.w)
  println(Both.own.v)
  println(Plain.In.one)
