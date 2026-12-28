object Ids:
  opaque type Id = Int
  opaque type Sub <: AnyVal = Int
  type Al = Id
  opaque type L[A] = List[A]
  opaque type B[+A] <: Iterable[A] = List[A]
  opaque type N = List[Int]
  opaque type Two = N
  type Up <: Id
  val v: Id = 1

  object In:
    opaque type I = Id
    def in() =
      T.p("nested Id", T.all[Id])
      T.p("nested Ids.Id", T.all[Ids.Id])
      T.p("nested I", T.all[I])
      T.p("nested Ids.In.I", T.all[Ids.In.I])

  def in() =
    T.p("Id", T.all[Id])
    T.p("Ids.Id", T.all[Ids.Id])
    T.p("Sub", T.all[Sub])
    T.p("Ids.Sub", T.all[Ids.Sub])
    T.p("Al", T.all[Al])
    T.p("L", T.all[L[Int]])
    T.p("Ids.L", T.all[Ids.L[Int]])
    T.p("B", T.all[B[Int]])
    T.p("Ids.B", T.all[Ids.B[Int]])
    T.p("Two", T.all[Two])
    T.p("Up", T.all[Up])
    T.p("v", T.all[v.type])
    T.p("In.I", T.all[In.I])

class K:
  opaque type T1 = Int
  val self: this.type = this
  val other: K = this
  def in() =
    T.p("K T1", T.all[T1])
    T.p("K self.T1", T.all[self.T1])
    T.p("K other.T1", T.all[other.T1])

object Use:
  def main(a: Array[String]): Unit =
    Ids.in()
    Ids.In.in()
    val k = K()
    k.in()
    T.p("out Id", T.all[Ids.Id])
    T.p("out Sub", T.all[Ids.Sub])
    T.p("out Al", T.all[Ids.Al])
    T.p("out L", T.all[Ids.L[Int]])
    T.p("out B", T.all[Ids.B[Int]])
    T.p("out Two", T.all[Ids.Two])
    T.p("out v", T.all[Ids.v.type])
    T.p("out I", T.all[Ids.In.I])
    T.p("out k.T1", T.all[k.T1])
