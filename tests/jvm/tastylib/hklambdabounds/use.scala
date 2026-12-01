import pp.St

object Use {
  def flat[F[_], T](s: St[F, Seq[T]]): St[F, T] = s.flatMap(St.emits(_))

  def main(args: Array[String]): Unit =
    println(flat[Option, Int](new St(List(Seq(1, 2), Seq(3)))).items)
}
