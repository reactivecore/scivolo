class Name[A](val text: String)
object Name {
  given int: Name[Int] = Name("Int")
  given wild: [A] => Name[List[? <: A]] = Name("wildcard")
  given list: [A: Name] => Name[List[A]] = Name(s"List[${summon[Name[A]].text}]")
}
class Cell[A](val a: A)
trait Lists { def lists: Option[List[Int]] }
class Overriding extends Lists { def lists: Option[List[? <: Int]] = Some(List(3)) }

/** Wildcards within type arguments, which only conform once captured, so not to a type argument:
  * the givens and overloads this selects; the types of overriding members do conform. */
object wildcardarguments {
  def nested(x: List[Cell[Cell[Int]]]): String = "Cell[Int]"
  def nested(x: Any): String = "Any"
  def function(f: Cell[Cell[Int]] => Int): String = "Cell[Int]"
  def function(f: Any): String = "Any"
  def direct(x: Cell[? <: Int]): String = "wildcard"
  def direct(x: Any): String = "Any"

  def main(args: Array[String]): Unit = {
    println(summon[Name[List[Int]]].text)
    println(summon[Name[List[List[Int]]]].text)
    val cells: List[Cell[Cell[? <: Int]]] = List(Cell(Cell(1)))
    println(nested(cells))
    println(nested(List(Cell(Cell(1)))))
    val open: Cell[Cell[? <: Int]] => Int = _.a.a
    println(function(open))
    val cell: Cell[? <: Int] = Cell(1)
    println(direct(cell))
    println((new Overriding: Lists).lists)
  }
}
