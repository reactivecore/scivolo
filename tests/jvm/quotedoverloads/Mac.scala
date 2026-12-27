import scala.quoted.*

object M:
  inline def p: String = ${ pI }
  def pI(using Quotes): Expr[String] = '{
    class Item
    class Other
    class Box { def add(i: Item): String = "item"; def add(i: Other): String = "other"; def add(i: Array[Item]): String = "items" }
    new Box().add(new Item) + new Box().add(new Other) + new Box().add(Array(new Item))
  }
