package selected

import selectedj.Maker

@main def Selected(): Unit = {
  val maker = new Maker()
  println((maker.item().size, maker.field.size, Maker.made().size))
  println((maker.piece(new Box).weight, maker.inner(new Outer.Held("held")).value))
}
