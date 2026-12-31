trait Ord[T]
trait Keyed {
  type E <: Ord[E]
  type L <: List[L]
  def es: List[E] = Nil
  def e: Option[E] = None
  def m: Map[E, E] = Map()
  def ls: Set[L] = Set()
}
def keyed: Keyed = new Keyed {}
def id[T](t: T): T = t

// Members bounded by themselves, of a local value that the type of the block cannot name.
val es: List[Ord[?]] = id({ val k = keyed; k.es })
val ls: Set[? <: List[Any]] = id({ val k = keyed; k.ls })

@main def selfboundedmembers(): Unit =
  println(es)
  println(ls)
  println(id({ val k = keyed; k.m }))
  println(List({ val k = keyed; k.es }, Nil))
  println(Option({ val k = keyed; k.e }).map(_.size))
