package macrolib

import scala.quoted.*

/** A class `ClassDef.apply` makes, extending class `P` given as a type tree and `Svc`. */
@scala.annotation.experimental
object Extending:
  inline def make[P](): Svc = ${ makeImpl[P] }
  def makeImpl[P: Type](using Quotes): Expr[Svc] =
    import quotes.reflect.*
    val parents = List(TypeTree.of[P], TypeTree.of[Svc])
    def decls(cls: Symbol): List[Symbol] =
      List(Symbol.newMethod(cls, "run", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[Int])))
    val cls = Symbol.newClass(Symbol.spliceOwner, "Impl", parents.map(_.tpe), decls, selfType = None)
    val run = cls.declaredMethod("run").head
    val body = '{ 42 }.asTerm
    val clsDef = ClassDef(cls, parents, List(DefDef(run, _ => Some(body))))
    val made = Typed(Apply(Select(New(TypeIdent(cls)), cls.primaryConstructor), Nil), TypeTree.of[Svc])
    Block(List(clsDef), made).asExprOf[Svc]

class Cell[T] { def size: Int = 3 }
