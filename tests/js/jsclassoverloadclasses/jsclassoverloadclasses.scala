import scala.scalajs.js

class Animal(val name: String)
class Dog(name: String) extends Animal(name)
class Car(val brand: String)

class Describer extends js.Object {
  def describe(a: Animal): String = "animal " + a.name
  def describe(d: Dog): String = "dog " + d.name
  def describe(c: Car): String = "car " + c.brand
  def describe(n: Int): String = "number " + n
  def describe(o: js.Object): String = "js object"
}

object Jsclassoverloadclasses {
  def main(args: Array[String]): Unit = {
    val d = new Describer
    println(d.describe(new Animal("cat")))
    println(d.describe(new Dog("rex")))
    println(d.describe(new Car("vw")))
    println(d.describe(3))
    println(d.describe(new js.Object))
    val dyn = d.asInstanceOf[js.Dynamic]
    println(dyn.describe(new Dog("fido").asInstanceOf[js.Any]))
  }
}
