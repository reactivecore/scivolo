package sdb.seqwild

object RestBind:
  def rest(xs: Seq[Int]): Seq[Int] = xs match
    case Seq(h, t*) => t
    case _ => xs

  def tail(xs: List[Int]): Seq[Int] = xs match
    case List(_, rest*) => rest
    case List(all @ _*) => all
