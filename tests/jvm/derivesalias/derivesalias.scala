import api.{Eq, Same}

enum Color derives Eq { case White, Black }
case class Box(n: Int) derives Same

@main def Test(): Unit = {
  println(summon[Eq[Color]].same(Color.White, Color.Black))
  println(summon[lib.Eq[Box]].same(Box(1), Box(1)))
}
