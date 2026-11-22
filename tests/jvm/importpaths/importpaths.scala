package top.dotc

package ast:
  object Trees:
    case class TypeDef[T](name: String, rhs: T)
    class Instance[T]:
      type TypeDef = Trees.TypeDef[T]

  object untpd extends Trees.Instance[Int]:
    def TypeDef(name: String, rhs: Int): TypeDef =
      println("untpd.TypeDef")
      new Trees.TypeDef(name, rhs)

package printing:
  import ast.{Trees, untpd}
  import Trees.*
  import top.dotc.ast.untpd.TypeDef

  object Printer:
    def make: Any =
      import untpd.*
      TypeDef("a", 1)

@main def importpaths =
  println(printing.Printer.make)
