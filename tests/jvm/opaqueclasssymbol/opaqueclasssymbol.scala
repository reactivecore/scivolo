object Ids:
  opaque type Id = Int
  val r = List(T.m[Id], T.m[Ids.Id])

@main def opaqueclasssymbol(): Unit =
  println(Ids.r)
