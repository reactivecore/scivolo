trait HeapBackend:
  type Database = DatabaseDef
  type Alias = Plain
  type Plain = Int
  class DatabaseDef { def name = "db" }

trait Base[T]:
  type Elem = T

trait Derived extends Base[Int]:
  class Node
  type Entry = (Elem, Node)

class Interpreter(db: HeapBackend#Database):
  def run: String = if db == null then "no db" else "db"

object Test:
  val up = summon[HeapBackend#Database <:< HeapBackend#DatabaseDef]
  def plain(x: HeapBackend#Alias): Int = x + 1
  def kind(x: Int): String = "Int"
  def kind(x: Any): String = "Any"

  def main(args: Array[String]): Unit =
    println(new Interpreter(null.asInstanceOf[HeapBackend#Database]).run)
    println(up(null.asInstanceOf[HeapBackend#Database]) == null)
    println(plain(41))
    println(kind((41, null).asInstanceOf[Derived#Entry]._1))
