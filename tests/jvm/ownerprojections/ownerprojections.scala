trait HeapBackend:
  type Database = DatabaseDef
  type Alias = Plain
  type Plain = Int
  class DatabaseDef { def name = "db" }

class Interpreter(db: HeapBackend#Database):
  def run: String = if db == null then "no db" else "db"

object Test:
  val up = summon[HeapBackend#Database <:< HeapBackend#DatabaseDef]
  def plain(x: HeapBackend#Alias): Int = x + 1

  def main(args: Array[String]): Unit =
    println(new Interpreter(null.asInstanceOf[HeapBackend#Database]).run)
    println(up(null.asInstanceOf[HeapBackend#Database]) == null)
    println(plain(41))
