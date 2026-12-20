import api.{Chain, Eq, PlainChain, Same}

enum Color derives Eq { case White, Black }
case class Box(n: Int) derives Same
case class Pair(n: Int) derives Chain
case class Triple(n: Int) derives PlainChain

@main def Test(): Unit = {
  println(summon[Eq[Color]].same(Color.White, Color.Black))
  println(summon[lib.Eq[Box]].same(Box(1), Box(1)))
  println(summon[lib.Eq[Pair]].same(Pair(1), Pair(2)))
  println(summon[lib.Eq[Triple]].same(Triple(1), Triple(1)))
}
