package mir

sealed trait Animal
case class Dog(name: String) extends Animal
case object Cat extends Animal
