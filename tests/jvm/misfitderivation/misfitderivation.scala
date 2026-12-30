import misfitderivation.*
import misfitderivation.DeriveDiff.gen

class Instant

case class Pet(name: String, hasBone: Boolean, foods: List[String], birthday: Instant)
case class Person(name: String, nick: Option[String], age: Int, pet: Pet, partner: Option[Person])
case class Toy(name: String, price: Int)
case class Shelf(label: String, toy: Toy)

sealed trait Color
case class Red(brightness: Int, age: Int) extends Color
case class Blue(depth: Double, cool: String) extends Color

@main def misfitderivationMain(): Unit = {
  val pet = Pet("a", true, List("b"), new Instant)
  val person = Person("a", Some("b"), 1, pet, None)
  println(Smart.compare(pet, pet))
  println(Smart.compare(person, person))
  println(Smart.compare(Shelf("a", Toy("b", 1)), Shelf("a", Toy("b", 2))))
  println(Smart.compare[Color](Red(1, 2), Red(1, 3)))
  println(Smart.compare[Color](Red(1, 2), Blue(1, "")))
}
