trait Gunk {
  type Seq
  def cons(s: Any): Option[Seq]
  object Cons {
    def unapply(s: Any): Option[Seq] = cons(s)
  }
}

abstract class Join extends Gunk {
  type Seq = String
  def tail(s: Any): Seq = s match {
    case Cons(xs) => xs
    case _ => ""
  }
}
