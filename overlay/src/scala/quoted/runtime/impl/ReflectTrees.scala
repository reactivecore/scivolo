// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
package scala.quoted.runtime.impl

import scala.quoted.Type
import scala.reflect.TypeTest

/** The type tests and extractors of the trees of `quotes.reflect`, over the frontend's tree
 *  kinds (`ReflectOps.kind`).
 */
trait ReflectTreeSupport { this: QuotesImpl =>

trait ReflectTrees extends reflectModule { self: reflect.type =>

  given TermTypeTest: TypeTest[Tree, Term] = test(TreeKinds.terms*)
  given StatementTypeTest: TypeTest[Tree, Statement] = test(TreeKinds.statements*)
  given ThisTypeTest: TypeTest[Tree, This] = test(18)

  object This extends ThisModule {
    def apply(cls: Symbol): This = ReflectOps.term(ReflectOps.one("this", ReflectOps.id(cls))).asInstanceOf[This]
    def copy(original: Tree)(qual: Option[String]): This = ReflectOps.copyAs(18, original, qual.orNull).asInstanceOf[This]
    def unapply(x: This): Some[Option[String]] = Some(Option(ReflectOps.shape(x).name))
  }
  given DefinitionTypeTest: TypeTest[Tree, Definition] = test(TreeKinds.definitions*)
  given IdentTypeTest: TypeTest[Tree, Ident] = test(1)
  given RefTypeTest: TypeTest[Tree, Ref] = test(1, 2)
  given SelectTypeTest: TypeTest[Tree, Select] = test(2)
  given LiteralTypeTest: TypeTest[Tree, Literal] = test(3)
  given TypedTypeTest: TypeTest[Tree, Typed] = test(4)
  given ApplyTypeTest: TypeTest[Tree, Apply] = test(5)
  given TypeApplyTypeTest: TypeTest[Tree, TypeApply] = test(6)
  given BlockTypeTest: TypeTest[Tree, Block] = test(7)
  given InlinedTypeTest: TypeTest[Tree, Inlined] = test(8)
  given RepeatedTypeTest: TypeTest[Tree, Repeated] = test(9)
  given TypeTreeTypeTest: TypeTest[Tree, TypeTree] = test(TreeKinds.typeTrees*)
  given InferredTypeTest: TypeTest[Tree, Inferred] = test(11)
  given ValDefTypeTest: TypeTest[Tree, ValDef] = test(12)
  given NamedArgTypeTest: TypeTest[Tree, NamedArg] = test(13)

  object Ident extends IdentModule {
    def apply(tmref: TermRef): Term = ReflectOps.term(ReflectOps.one("identRef", ReflectOps.id(tmref))).asInstanceOf[Term]
    def copy(original: Tree)(name: String): Ident = ReflectOps.copyAs(1, original, name).asInstanceOf[Ident]
    def unapply(tree: Ident): Some[String] = Some(ReflectOps.shape(tree).name)
  }

  object Select extends SelectModule {
    def apply(qualifier: Term, symbol: Symbol): Select = qualifier.select(symbol)
    def unique(qualifier: Term, name: String): Select = {
      assert(ReflectOps.run("selectUnique", Array(ReflectOps.id(qualifier)), name) != 0, s"The symbol `$name` is overloaded. The method Select.unique can only be used for non-overloaded symbols.")
      ReflectOps.term(QuoteHost.result(0)).asInstanceOf[Select]
    }
    def overloaded(qualifier: Term, name: String, targs: List[TypeRepr], args: List[Term]): Term = {
      val ids = new Array[Int](2 + targs.length + args.length)
      ids(0) = ReflectOps.id(qualifier)
      ids(1) = targs.length
      var i = 2
      val it = (targs ++ args).iterator
      while (it.hasNext) { ids(i) = ReflectOps.id(it.next()); i += 1 }
      ReflectOps.run("selectOverloaded", ids, name)
      ReflectOps.term(QuoteHost.result(0)).asInstanceOf[Term]
    }
    def overloaded(qualifier: Term, name: String, targs: List[TypeRepr], args: List[Term], returnType: TypeRepr): Term = {
      val ids = new Array[Int](3 + targs.length + args.length)
      ids(0) = ReflectOps.id(qualifier)
      ids(1) = targs.length
      ids(2) = ReflectOps.id(returnType)
      var i = 3
      val it = (targs ++ args).iterator
      while (it.hasNext) { ids(i) = ReflectOps.id(it.next()); i += 1 }
      ReflectOps.run("selectOverloadedReturning", ids, name)
      ReflectOps.term(QuoteHost.result(0)).asInstanceOf[Term]
    }
    def copy(original: Tree)(qualifier: Term, name: String): Select =
      ReflectOps.copyAs(2, original, name, qualifier).asInstanceOf[Select]
    def unapply(x: Select): (Term, String) = {
      val s = ReflectOps.shape(x)
      (s.child(0).asInstanceOf[Term], s.name)
    }
  }

  object Typed extends TypedModule {
    def apply(expr: Term, tpt: TypeTree): Typed = built("typed", List(expr, tpt)).asInstanceOf[Typed]
    def copy(original: Tree)(expr: Term, tpt: TypeTree): Typed = ReflectOps.copyAs(4, original, null, expr, tpt).asInstanceOf[Typed]
    def unapply(x: Typed): (Term, TypeTree) = {
      val s = ReflectOps.shape(x)
      (s.child(0).asInstanceOf[Term], s.child(1).asInstanceOf[TypeTree])
    }
  }

  object Apply extends ApplyModule {
    def apply(fun: Term, args: List[Term]): Apply = built("apply", fun :: args).asInstanceOf[Apply]
    def copy(original: Tree)(fun: Term, args: List[Term]): Apply = ReflectOps.copyAs(5, original, null, fun, args).asInstanceOf[Apply]
    def unapply(x: Apply): (Term, List[Term]) = {
      val s = ReflectOps.shape(x)
      (s.child(0).asInstanceOf[Term], s.from(1).asInstanceOf[List[Term]])
    }
  }

  object TypeApply extends TypeApplyModule {
    def apply(fun: Term, args: List[TypeTree]): TypeApply = fun.appliedToTypes(args.map(_.tpe)).asInstanceOf[TypeApply]
    def copy(original: Tree)(fun: Term, args: List[TypeTree]): TypeApply =
      ReflectOps.copyAs(6, original, null, fun, args).asInstanceOf[TypeApply]
    def unapply(x: TypeApply): (Term, List[TypeTree]) = {
      val s = ReflectOps.shape(x)
      (s.child(0).asInstanceOf[Term], s.from(1).asInstanceOf[List[TypeTree]])
    }
  }

  object Block extends BlockModule {
    def apply(stats: List[Statement], expr: Term): Block = built("block", expr :: stats).asInstanceOf[Block]
    def copy(original: Tree)(stats: List[Statement], expr: Term): Block = ReflectOps.copyAs(7, original, null, expr, stats).asInstanceOf[Block]
    def unapply(x: Block): (List[Statement], Term) = {
      val s = ReflectOps.shape(x)
      (s.from(1).asInstanceOf[List[Statement]], s.child(0).asInstanceOf[Term])
    }
  }

  object Inlined extends InlinedModule {
    def apply(call: Option[Tree], bindings: List[Definition], expansion: Term): Inlined = {
      val ids = call.fold(-1)(ReflectOps.id) :: (expansion :: bindings).map(ReflectOps.id)
      ReflectOps.term(ReflectOps.one("inlined", ids*)).asInstanceOf[Inlined]
    }
    def copy(original: Tree)(call: Option[Tree], bindings: List[Definition], expansion: Term): Inlined =
      ReflectOps.copyAs(8, original, null, call, expansion, bindings).asInstanceOf[Inlined]
    def unapply(x: Inlined): (Option[Tree], List[Definition], Term) = {
      val s = ReflectOps.shape(x)
      (ReflectOps.opt(s.children(0)).asInstanceOf[Option[Tree]], s.from(2).asInstanceOf[List[Definition]],
        s.child(1).asInstanceOf[Term])
    }
  }

  object Repeated extends RepeatedModule {
    def apply(elems: List[Term], tpt: TypeTree): Repeated =
      ReflectOps.term(ReflectOps.one("repeated", (elems :+ tpt).map(ReflectOps.id)*)).asInstanceOf[Repeated]
    def copy(original: Tree)(elems: List[Term], tpt: TypeTree): Repeated = ReflectOps.copyAs(9, original, null, tpt, elems).asInstanceOf[Repeated]
    def unapply(x: Repeated): (List[Term], TypeTree) = {
      val s = ReflectOps.shape(x)
      (s.from(1).asInstanceOf[List[Term]], s.child(0).asInstanceOf[TypeTree])
    }
  }

  object TypeTree extends TypeTreeModule {
    def of[T <: AnyKind](using t: Type[T]): TypeTree =
      ReflectOps.term(ReflectOps.one("typeTreeOf", QuoteHost.typeId(t))).asInstanceOf[TypeTree]
    def ref(typeSymbol: Symbol): TypeTree = {
      assert(typeSymbol.isType, s"Expected a type symbol, but got $typeSymbol")
      Inferred(typeSymbol.typeRef)
    }
  }

  object Inferred extends InferredModule {
    def apply(tpe: TypeRepr): Inferred = ReflectOps.term(ReflectOps.one("typeTree", ReflectOps.id(tpe))).asInstanceOf[Inferred]
    def unapply(x: Inferred): true = true
  }

  object ValDef extends ValDefModule {
    def apply(symbol: Symbol, rhs: Option[Term]): ValDef =
      ReflectOps.term(ReflectOps.one("valDef", ReflectOps.id(symbol), rhs.fold(-1)(ReflectOps.id))).asInstanceOf[ValDef]
    def copy(original: Tree)(name: String, tpt: TypeTree, rhs: Option[Term]): ValDef =
      ReflectOps.copyDef(original, name, Nil, tpt, rhs).asInstanceOf[ValDef]
    def unapply(vdef: ValDef): (String, TypeTree, Option[Term]) = {
      val s = ReflectOps.shape(vdef)
      (s.name, s.child(0).asInstanceOf[TypeTree], ReflectOps.opt(s.children(1)).asInstanceOf[Option[Term]])
    }
    def let(owner: Symbol, name: String, rhs: Term, flags: Flags)(body: Ref => Term): Term = {
      val (vdef, ref) = local(owner, name, rhs, flags.asInstanceOf[FlagsImpl].bits)
      Block(List(vdef), body(ref))
    }
    def let(owner: Symbol, name: String, rhs: Term)(body: Ref => Term): Term = let(owner, name, rhs, Flags.EmptyFlags)(body)
    def let(owner: Symbol, terms: List[Term])(body: List[Ref] => Term): Term = {
      val (vdefs, refs) = terms.map(local(owner, "x", _, 0L)).unzip
      Block(vdefs, body(refs))
    }

    /** A synthetic value of `owner` defined as `rhs` (dotty's `SyntheticValDef`) and a reference to it. */
    private def local(owner: Symbol, name: String, rhs: Term, flags: Long): (ValDef, Ref) = {
      ReflectOps.run("let", Array(ReflectOps.id(owner), ReflectOps.id(rhs), flags.toInt, (flags >>> 32).toInt), name)
      (ReflectOps.term(QuoteHost.result(0)).asInstanceOf[ValDef], ReflectOps.term(QuoteHost.result(1)).asInstanceOf[Ref])
    }
  }

  object NamedArg extends NamedArgModule {
    def apply(name: String, arg: Term): NamedArg = { ReflectOps.run("namedArg", Array(ReflectOps.id(arg)), name); ReflectOps.term(QuoteHost.result(0)).asInstanceOf[NamedArg] }
    def copy(original: Tree)(name: String, arg: Term): NamedArg = ReflectOps.copyAs(13, original, name, arg).asInstanceOf[NamedArg]
    def unapply(x: NamedArg): (String, Term) = {
      val s = ReflectOps.shape(x)
      (s.name, s.child(0).asInstanceOf[Term])
    }
  }

  private def built(op: String, trees: List[Tree]): Any = ReflectOps.term(ReflectOps.one(op, trees.map(ReflectOps.id)*))

  private def test[T](kinds: Int*): T = new KindTest(kinds*).asInstanceOf[T]
}
}
