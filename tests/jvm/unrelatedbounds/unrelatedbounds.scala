object Layers {
  class Layer[-R, +E](val log: List[String])

  trait Aspect[+LowR, -UpR, +LowE, -UpE] { self =>
    def apply[R >: LowR <: UpR, E >: LowE <: UpE](layer: Layer[R, E]): Layer[R, E]

    def andThen[LowR1 >: LowR, UpR1 <: UpR, LowE1 >: LowE, UpE1 <: UpE](
      that: Aspect[LowR1, UpR1, LowE1, UpE1]
    ): Aspect[LowR1, UpR1, LowE1, UpE1] =
      new Aspect[LowR1, UpR1, LowE1, UpE1] {
        def apply[R >: LowR1 <: UpR1, E >: LowE1 <: UpE1](layer: Layer[R, E]): Layer[R, E] =
          that(self(layer))
      }
  }

  class Say(s: String) extends Aspect[Nothing, Any, Nothing, Any] {
    def apply[R, E](layer: Layer[R, E]): Layer[R, E] = new Layer(layer.log :+ s)
  }
}

object Effects {
  class Eff[+E, +A](val e: List[String]) { def flip: Eff[A, E] = new Eff(e :+ "flip") }

  trait Aspect[+LowE, -UpE, +LowA, -UpA] { self =>
    def apply[E >: LowE <: UpE, A >: LowA <: UpA](eff: Eff[E, A]): Eff[E, A]

    def flip: Aspect[LowA, UpA, LowE, UpE] =
      new Aspect[LowA, UpA, LowE, UpE] {
        def apply[E >: LowA <: UpA, A >: LowE <: UpE](eff: Eff[E, A]): Eff[E, A] = self(eff.flip).flip
      }
  }

  class Say(s: String) extends Aspect[Nothing, Any, Nothing, Any] {
    def apply[E, A](eff: Eff[E, A]): Eff[E, A] = new Eff(eff.e :+ s)
  }
}

@main def unrelatedbounds(): Unit =
  println(Layers.Say("a").andThen(Layers.Say("b"))(new Layers.Layer[Any, Nothing](Nil)).log)
  println(Effects.Say("a").flip(new Effects.Eff[Int, String](Nil)).e)
