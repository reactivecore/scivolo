package lib

opaque type Cap = Int

object Cap:
  given default: Cap = 16

opaque type Names[A] <: Seq[A] = List[A]

object Names:
  given none: Names[Int] = Nil
