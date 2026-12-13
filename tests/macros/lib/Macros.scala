package macrolib

import scala.quoted.*

object Macros:
  inline def answer: Int = ${ answerImpl }
  def answerImpl(using Quotes): Expr[Int] = '{ 42 }

  inline def twice(inline x: Int): Int = ${ twiceImpl('x) }
  def twiceImpl(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x + $x }

  inline def greet(name: String): String = ${ greetImpl('name) }
  def greetImpl(name: Expr[String])(using Quotes): Expr[String] = '{ "Hello, " + $name + "!" }

  inline def pair[T](x: T): (T, T) = ${ pairImpl('x) }
  def pairImpl[T: Type](x: Expr[T])(using Quotes): Expr[(T, T)] = '{ ($x, $x) }

  inline def listOf[T](x: T, y: T): List[T] = ${ listOfImpl('x, 'y) }
  def listOfImpl[T: Type](x: Expr[T], y: Expr[T])(using Quotes): Expr[List[T]] = '{ List[T]($x, $y) }

  inline def incremented(x: Int): Int = ${ incrementedImpl('x) }
  def incrementedImpl(x: Expr[Int])(using Quotes): Expr[Int] = '{ Helpers.inc($x) }

  inline def logged[T](x: T): T = ${ loggedImpl('x) }
  def loggedImpl[T: Type](x: Expr[T])(using Quotes): Expr[T] = '{ val v = $x; println(v); v }

  inline def plusOneTwice(inline x: Int): Int = ${ twiceImpl('{ x + 1 }) }

  inline def orNull(x: String): String = ${ orNullImpl('x, null, true, 2, "?") }
  def orNullImpl(x: Expr[String], fallback: String, on: Boolean, n: Int, suffix: String)(using
      Quotes
  ): Expr[String] =
    if fallback == null && on && n == 2 && suffix == "?" then '{ $x + "?" } else '{ "unexpected" }

  inline def boxed(x: String): String = ${ boxedImpl('x, 2, 'c', 3L, 1.5, ()) }
  def boxedImpl[T](x: Expr[String], n: Any, c: T, l: AnyVal, d: Matchable, u: Unit)(using
      Quotes
  ): Expr[String] =
    if n == 2 && c == 'c' && l == 3L && d == 1.5 && u == () then '{ $x + "!" } else '{ "unexpected" }

  inline def wrapped[T](x: T): List[T] = ${ wrappedImpl('x) }
  def wrappedImpl[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] = typed('{ List($x) })(using Type.of[List[T]])
  def typed[U: Type](e: Expr[U])(using Quotes): Expr[U] = '{ identity[U]($e) }

  inline def fail: Int = ${ failImpl }
  def failImpl(using Quotes): Expr[Int] = throw new RuntimeException("the macro failed")

  inline def describe[T](x: T): String = ${ describeImpl('x) }
  def describeImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = x match
    case '{ $i: Int }    => '{ "an Int: " + $i }
    case '{ $s: String } => '{ "a String: " + $s }
    case _               => Expr("something else")

  inline def elemOf[T](x: T): String = ${ elemOfImpl('x) }
  def elemOfImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = x match
    case '{ $l: List[e] } => '{ $l.headOption.toString }
    case _                => '{ "no list" }

  inline def plusOne(inline n: Int): Int = ${ plusOneImpl('n) }
  def plusOneImpl(n: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    Expr(n.asTerm.underlying.asInstanceOf[Literal].constant.value.asInstanceOf[Int] + 1)

  inline def firstDefault[T]: Option[Any] = ${ firstDefaultImpl[T] }
  def firstDefaultImpl[T: Type](using Quotes): Expr[Option[Any]] =
    import quotes.reflect.*
    val companion = TypeRepr.of[T].typeSymbol.companionModule
    companion.declaredMethod("$lessinit$greater$default$1").headOption match
      case Some(s) => '{ Some(${ Ref(companion).select(s).asExpr }) }
      case None    => Expr(None)

  inline def typeArgCount[T]: Int = ${ typeArgCountImpl[T] }
  def typeArgCountImpl[T: Type](using Quotes): Expr[Int] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeArgs.size)

  inline def tupled(a: Any, b: Any): Tuple = ${ tupledImpl('a, 'b) }
  def tupledImpl(a: Expr[Any], b: Expr[Any])(using Quotes): Expr[Tuple] = Expr.ofTupleFromSeq(Seq(a, b))

  inline def nested(a: Any): Any = ${ nestedImpl('a) }
  def nestedImpl(a: Expr[Any])(using Quotes): Expr[Any] =
    import quotes.reflect.*
    a.asTerm.tpe.widen.asType match
      case '[t] =>
        '{ List.empty[t] }.asTerm.tpe.asType match
          case '[u] => '{ Option.empty[u] }

  inline def shownInQuote: String = ${ shownInQuoteImpl }
  def shownInQuoteImpl(using Quotes): Expr[String] =
    '{
      def f[T](x: T): String = ${ Expr(Type.show[List[T]]) } + x
      f[Int](1)
    }

  inline def loneSurrogates: String = ${ loneSurrogatesImpl }
  def loneSurrogatesImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = Literal(StringConstant("a" + 0xd800.toChar + "\n"))
    val c = Literal(CharConstant(0xdc00.toChar))
    val shown = Seq(s.show, c.show(using Printer.TreeAnsiCode), s.show(using Printer.TreeStructure),
      c.show(using Printer.TreeStructure), ConstantType(CharConstant(0xdc00.toChar)).show(using Printer.TypeReprStructure))
    Expr(shown.mkString(" ").map(ch => if ch >= 0xd800 && ch < 0xe000 then f"<${ch.toInt}%x>" else ch.toString).mkString)

object Source:
  inline def line: Int = ${ lineImpl }
  def lineImpl(using Quotes): Expr[Int] = Expr(quotes.reflect.Position.ofMacroExpansion.startLine + 1)

  inline def location: String = ${ locationImpl }
  def locationImpl(using Quotes): Expr[String] =
    val pos = quotes.reflect.Position.ofMacroExpansion
    Expr(s"${pos.sourceFile.name}:${pos.startLine + 1}:${pos.startColumn}-${pos.endLine + 1}:${pos.endColumn}")

  inline def name: String = ${ nameImpl }
  def nameImpl(using Quotes): Expr[String] = Expr(simple(owner.name))

  inline def fullName: String = ${ fullNameImpl }
  def fullNameImpl(using Quotes): Expr[String] =
    Expr(owner.fullName.split("\\.").map(n => simple(n).stripPrefix("_$")).filterNot(synthetic).mkString("."))

  inline def enclosing: String = ${ enclosingImpl }
  def enclosingImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val names = Iterator.iterate(owner)(_.owner).takeWhile(!_.isNoSymbol).map(s => simple(s.name)).toList
    Expr(names.reverse.filterNot(n => synthetic(n) || n == "<root>" || n == "<empty>").mkString("."))

  inline def text[T](inline x: T): String = ${ textImpl('x) }
  def textImpl[T](x: Expr[T])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(x.asTerm.pos.sourceCode.getOrElse("<no source>"))

  private def owner(using Quotes): quotes.reflect.Symbol =
    var s = quotes.reflect.Symbol.spliceOwner
    while synthetic(simple(s.name)) do s = s.owner
    s

  private def simple(name: String): String = name.trim.stripSuffix("$")

  private def synthetic(name: String): Boolean =
    name == "<init>" || name.startsWith("<local ") && name.endsWith(">") || name == "$anonfun" || name == "macro"

object Symbols:
  inline def flagsOf[T]: String = ${ flagsOfImpl[T] }
  def flagsOfImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(describe(TypeRepr.of[T].typeSymbol))

  inline def owners: String = ${ ownersImpl }
  def ownersImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val root = Set(defn.RootPackage, defn.RootClass)
    val chain = Iterator.iterate(Symbol.spliceOwner)(_.owner).takeWhile(s => !root(s))
    Expr(chain.map(describe).mkString(" < "))

  private def describe(using Quotes)(s: quotes.reflect.Symbol): String =
    import quotes.reflect.*
    val flags = List(
      "Abstract" -> Flags.Abstract, "Case" -> Flags.Case, "Enum" -> Flags.Enum, "Final" -> Flags.Final,
      "Given" -> Flags.Given, "Implicit" -> Flags.Implicit, "Inline" -> Flags.Inline, "Lazy" -> Flags.Lazy,
      "Macro" -> Flags.Macro, "Method" -> Flags.Method, "Module" -> Flags.Module, "Mutable" -> Flags.Mutable,
      "Package" -> Flags.Package, "Param" -> Flags.Param, "Private" -> Flags.Private, "Sealed" -> Flags.Sealed,
      "Synthetic" -> Flags.Synthetic, "Trait" -> Flags.Trait, "Scala2x" -> Flags.Scala2x, "JavaDefined" -> Flags.JavaDefined
    ).collect { case (n, f) if s.flags.is(f) => n }
    val kinds = List(
      "package" -> s.isPackageDef, "class" -> s.isClassDef, "type" -> s.isTypeDef, "val" -> s.isValDef,
      "def" -> s.isDefDef, "term" -> s.isTerm, "constructor" -> s.isClassConstructor,
      "dummy" -> s.isLocalDummy, "moduleClass" -> (s.moduleClass != Symbol.noSymbol)
    ).collect { case (n, true) => n }
    s"${s.name}: ${kinds.mkString(" ")}; ${flags.mkString(" ")}"

  /** Applies operation `which` to each class member among the owners of the splice. */
  inline def membersOf(inline which: String): String = ${ membersOfImpl('which) }
  def membersOfImpl(which: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val root = Set(defn.RootPackage, defn.RootClass)
    val chain = Iterator.iterate(Symbol.spliceOwner)(_.owner).takeWhile(s => !root(s))
    val members = chain.filter(s => s.isTerm && s.owner.isClassDef).toList
    Expr(members.map(s => s"${s.name}: ${member(which.valueOrAbort, s)}").mkString(" < "))

  private def member(using Quotes)(which: String, s: quotes.reflect.Symbol): String =
    import quotes.reflect.*
    which match
      case "declaredFields" => s.declaredFields.size.toString
      case "declaredMethod" => s.declaredMethod("x").size.toString
      case "fieldMembers" => s.fieldMembers.size.toString
      case "methodMembers" => s.methodMembers.size.toString
      case "typeMember" => s.typeMember("X").exists.toString
      case "fieldMember" => s.fieldMember("x").exists.toString
      case "children" => s.children.size.toString
      case "overridingSymbol" => s.overridingSymbol(s.owner).exists.toString
      case "allOverriddenSymbols" => s.allOverriddenSymbols.size.toString
      case "valDef" => ValDef(s, None).name
      case "widen" => s.termRef.widen.typeSymbol.name
      case "isSubtype" => (s.termRef <:< TypeRepr.of[Any]).toString
      case "typeSymbol" => s.termRef.typeSymbol.name
      case "classSymbol" => s.termRef.classSymbol.isDefined.toString
      case "baseClasses" => s.termRef.baseClasses.size.toString
      case "memberType" => s.owner.typeRef.memberType(s).typeSymbol.name
      case "widenTermRefByName" => s.termRef.widenTermRefByName.typeSymbol.name

object Terms:
  inline def shape(inline x: Any): String = ${ shapeImpl('x) }
  def shapeImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(show(x.asTerm))

  inline def code(inline x: Any): String = ${ codeImpl('x) }
  def codeImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(x.show + " / " + x.asTerm.show(using Printer.TreeStructure))

  inline def typeStructure[T]: String = ${ typeStructureImpl[T] }
  def typeStructureImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].show(using Printer.TypeReprStructure))

  inline def termTypeStructure[T](inline x: T): String = ${ termTypeStructureImpl('x) }
  def termTypeStructureImpl[T](x: Expr[T])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(x.asTerm.tpe.show(using Printer.TypeReprStructure))

  inline def exprMatch[A, B](inline a: A, inline b: B): String = ${ exprMatchImpl('a, 'b) }
  def exprMatchImpl[A, B](a: Expr[A], b: Expr[B])(using Quotes): Expr[String] =
    val matching = quotes.asInstanceOf[scala.quoted.runtime.QuoteMatching]
    val res = matching.ExprMatch.unapply[Tuple, Tuple](a)(using b).map(_.toList.map {
      case e: Expr[?] => s"Expr(${e.show})"
      case t: Type[?] => s"Type(${Type.show(using t)})"
    })
    Expr(res.toString)

  inline def quotedStructures: String = ${ quotedStructuresImpl }
  def quotedStructuresImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val types = List(TypeRepr.of[Any], TypeRepr.of[Object], TypeRepr.of[Option[Nothing]])
    Expr((defn.RootPackage.name :: types.map(_.show(using Printer.TypeReprStructure))).mkString("; "))

  inline def open(inline x: Int): String = ${ openImpl('x) }
  def openImpl(x: Expr[Int])(using Quotes): Expr[String] = x match
    case '{ val y: Int = 1; $body(y): Int }         => Expr(body.show)
    case '{ def g(y: Int): Int = $body(g, y); g(2) } => Expr(body.show)
    case _                                           => Expr("no")

  inline def shapeUnderlying(inline x: Any): String = ${ shapeUnderlyingImpl('x) }
  def shapeUnderlyingImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(show(x.asTerm.underlyingArgument))

  inline def known(inline x: Int): String = ${ knownImpl('x) }
  def knownImpl(x: Expr[Int])(using Quotes): Expr[String] = Expr(x.value.fold("unknown")(v => s"known $v"))

  inline def knownText(inline x: String): String = ${ knownTextImpl('x) }
  def knownTextImpl(x: Expr[String])(using Quotes): Expr[String] = Expr(x.valueOrAbort.reverse)

  inline def count(inline xs: Int*): Int = ${ countImpl('xs) }
  def countImpl(xs: Expr[Seq[Int]])(using Quotes): Expr[Int] = xs match
    case Varargs(es) => Expr(es.size)
    case _           => Expr(-1)

  inline def segments(s: String): Array[String] = ${ segmentsImpl('s) }
  def segmentsImpl(s: Expr[String])(using Quotes): Expr[Array[String]] =
    import quotes.reflect.*
    s.asTerm match
      case Inlined(_, _, Literal(StringConstant(l))) => Expr(l.split('/'))
      case _                                         => '{ $s.split('/') }

  inline def words(inline s: String): List[String] = ${ wordsImpl('s) }
  def wordsImpl(s: Expr[String])(using Quotes): Expr[List[String]] = Expr(s.valueOrAbort.split(' ').toList)

  private def show(using Quotes)(t: quotes.reflect.Tree): String =
    import quotes.reflect.*
    def all(ts: List[Tree]) = ts.map(show).mkString(", ")
    t match
      case Inlined(call, bindings, e) => s"Inlined(${call.isDefined}, [${all(bindings)}], ${show(e)})"
      case Literal(c)                 => s"Literal(${c.value})"
      case Typed(e, tpt)              => s"Typed(${show(e)}, ${show(tpt)})"
      case Block(stats, e)            => s"Block([${all(stats)}], ${show(e)})"
      case Apply(f, args)             => s"Apply(${show(f)}, [${all(args)}])"
      case TypeApply(f, args)         => s"TypeApply(${show(f)}, [${all(args)}])"
      case Select(q, n)               => s"Select(${show(q)}, $n)"
      case Ident(n)                   => s"Ident($n)"
      case Repeated(es, tpt)          => s"Repeated([${all(es)}], ${show(tpt)})"
      case NamedArg(n, a)             => s"NamedArg($n, ${show(a)})"
      case ValDef(n, tpt, rhs)        => s"ValDef($n, ${show(tpt)}, ${rhs.map(show)})"
      case This(q)                    => s"This($q)"
      case Inferred()                 => "Inferred"
      case tpt: TypeTree              => s"TypeTree(${tpt.tpe.typeSymbol.name})"
      case t: Term                    => "Term"
      case _                          => "Tree"

object Checks:
  inline def positive(inline x: Int): Int = ${ positiveImpl('x) }
  def positiveImpl(x: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    x.value match
      case Some(v) if v < 0 => report.errorAndAbort(s"negative: $v", x)
      case Some(v)          => Expr(v)
      case None             => report.errorAndAbort("not a constant")

  inline def flagged(inline x: Int): Int = ${ flaggedImpl('x) }
  def flaggedImpl(x: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    report.error("flagged", x.asTerm.pos)
    x

  inline def aborted(inline x: Int): Int = ${ abortedImpl('x) }
  def abortedImpl(x: Expr[Int])(using Quotes): Expr[Int] =
    throw new scala.quoted.runtime.StopMacroExpansion

  inline def sameType[A, B]: Boolean = ${ sameTypeImpl[A, B] }
  def sameTypeImpl[A: Type, B: Type](using Quotes): Expr[Boolean] =
    import quotes.reflect.*
    Expr(TypeRepr.of[A] =:= TypeRepr.of[B])

  inline def subType[A, B]: Boolean = ${ subTypeImpl[A, B] }
  def subTypeImpl[A: Type, B: Type](using Quotes): Expr[Boolean] =
    import quotes.reflect.*
    Expr(TypeRepr.of[A] <:< TypeRepr.of[B])

  inline def isInt(inline x: Any): Boolean = ${ isIntImpl('x) }
  def isIntImpl(x: Expr[Any])(using Quotes): Expr[Boolean] = Expr(x.isExprOf[Int])

  inline def asInt(inline x: Any): Int = ${ asIntImpl('x) }
  def asIntImpl(x: Expr[Any])(using Quotes): Expr[Int] = '{ ${ x.asExprOf[Int] } + 1 }

  inline def widened(inline x: Any): Boolean = ${ widenedImpl('x) }
  def widenedImpl(x: Expr[Any])(using Quotes): Expr[Boolean] =
    import quotes.reflect.*
    Expr(x.asTerm.tpe.widen =:= TypeRepr.of[Int])

object TypePatterns:
  inline def kind[T]: String = ${ kindImpl[T] }
  def kindImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    def isInt[X: Type] = TypeRepr.of[X] =:= TypeRepr.of[Int]
    Type.of[T] match
      case '[List[t]]   => Expr(s"list of ${if isInt[t] then "Int" else "other"}")
      case '[Map[k, v]] => Expr(s"map ${isInt[k]} ${isInt[v]}")
      case '[Int]       => Expr("int")
      case _            => Expr("other")

  inline def emptyOf[T]: Any = ${ emptyOfImpl[T] }
  def emptyOfImpl[T: Type](using Quotes): Expr[Any] =
    import quotes.reflect.*
    TypeRepr.of[T].asType match
      case '[Option[t]] => '{ List.empty[t] }
      case '[t]         => '{ Option.empty[t] }

object TypeShapes:
  inline def describe[T]: String = ${ describeImpl[T] }
  def describeImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    def show(t: TypeRepr): String = t match
      case AppliedType(tycon, args) => s"Applied(${show(tycon)}, ${args.map(show).mkString(",")})"
      case t: TermRef               => s"TermRef(${t.name})"
      case TypeRef(_, n)            => s"TypeRef($n)"
      case _: AnnotatedType         => "Annotated"
      case _                        => "Other"
    val t = TypeRepr.of[T]
    val bases = t.baseClasses.map(_.name).filterNot(Set("Any", "Object", "Matchable", "Product", "Serializable", "Equals"))
    Expr(s"${show(t)}; ${show(t.dealias)}; ${t.isSingleton}; ${bases.mkString(",")}")

  inline def facts: String = ${ factsImpl }
  def factsImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val listOfInt = TypeRepr.of[List].appliedTo(TypeRepr.of[Int]) =:= TypeRepr.of[List[Int]]
    val applied = TypeRepr.of[Option[String]] match
      case AppliedType(tycon, _) => tycon.appliedTo(TypeRepr.of[Int]) =:= TypeRepr.of[Option[Int]]
      case _                     => false
    val some = TypeRepr.of[Some[Int]]
    val value = some.memberType(some.typeSymbol.caseFields.head) =:= TypeRepr.of[Int]
    val ref = some.typeSymbol.typeRef.typeSymbol == some.typeSymbol
    val tuple = defn.isTupleClass(TypeRepr.of[(Int, String)].typeSymbol) && !defn.isTupleClass(some.typeSymbol)
    Expr(List(listOfInt, applied, value, ref, tuple, defn.ScalaPackage.name, defn.RepeatedParamClass.name).mkString(" "))

  inline def dealiasedAndSimplified[T]: String = ${ dealiasedAndSimplifiedImpl[T] }
  def dealiasedAndSimplifiedImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeRepr.of[T]
    Expr(s"${t.dealias.show}; ${t.simplified.show}")

  inline def dealiasSteps[T]: String = ${ dealiasStepsImpl[T] }
  def dealiasStepsImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    def same(a: TypeRepr, b: TypeRepr) = a.asInstanceOf[AnyRef] eq b.asInstanceOf[AnyRef]
    def steps(r: TypeRepr, n: Int): Int =
      val d = r.dealias
      if same(d, r) || n == 10 then n else steps(d, n + 1)
    val t = TypeRepr.of[T]
    Expr(s"${steps(t, 0)} ${same(t.dealias.dealias, t.dealias)}")

object Members:
  inline def structure[T]: String = ${ structureImpl[T] }
  def structureImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    def names(l: List[Symbol]) = l.map(_.name).mkString(",")
    val ctor = s.primaryConstructor
    val parts = List(
      s"ctor=${ctor.name}${ctor.paramSymss.map(names).mkString("(", ")(", ")")}",
      s"case=${names(s.caseFields)}",
      s"companion=${s.companionClass.name}",
      s"children=${if s.flags.is(Flags.Sealed) then names(s.children) else "-"}",
      s"class=${TypeRepr.of[T].classSymbol.map(_.name)}"
    )
    Expr(parts.mkString("; "))

  inline def methods[T]: String = ${ methodsImpl[T] }
  def methodsImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    val own = s.memberMethods.filter(_.owner == s).sortBy(_.pos.map(_.start))
    val described = own.map { m =>
      val p = m.pos.get
      s"${m.name}${m.paramSymss.map(_.map(_.name).mkString(",")).mkString("[", "][", "]")}@${p.startLine}:${p.startColumn}"
    }
    Expr(described.mkString(" "))

  inline def inherited[T](inline name: String): Int = ${ inheritedImpl[T]('name) }
  def inheritedImpl[T: Type](name: Expr[String])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.methodMember(name.valueOrAbort).size)

  inline def declarations[T]: String = ${ declarationsImpl[T] }
  def declarationsImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    def names(c: Symbol) = c.declarations.filterNot(_.isClassConstructor).map(_.name).mkString(",")
    Expr(s"${names(s)}; ${names(s.companionModule.moduleClass)}")

  inline def required: String = ${ requiredImpl }
  def requiredImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(Symbol.requiredClass("scala.collection.immutable.List").fullName)

class Chunk(val parts: List[String])

trait ChunkMacros:
  inline implicit def validated(s: String): Chunk = ${ Chunk.validatedImpl('s) }

object Chunk extends ChunkMacros:
  private[macrolib] implicit def internal(s: String): Chunk = Chunk(List(s))
  def validatedImpl(s: Expr[String])(using Quotes): Expr[Chunk] =
    import quotes.reflect.*
    s.asTerm match
      case Inlined(_, _, Literal(StringConstant(l))) => '{ Chunk(${ Expr(l.split('/').toList) }) }
      case _                                         => '{ Chunk(List($s)) }

object Tuples:
  import scala.compiletime.{constValue, erasedValue}

  inline def size[T <: Tuple]: Int = inline erasedValue[T] match
    case _: EmptyTuple => 0
    case _: (t *: ts)  => 1 + size[ts]

  inline def labels[T <: Tuple]: List[String] = inline erasedValue[T] match
    case _: EmptyTuple => Nil
    case _: (t *: ts)  => constValue[t].asInstanceOf[String] :: labels[ts]

  inline def sizeOf[T]: Int = constValue[Tuple.Size[T & Tuple]]

  inline def elemKind[L]: String = inline erasedValue[L] match
    case _: List[t] => kind[t]
    case _          => "no list"

  inline def kind[T]: String = inline erasedValue[T] match
    case _: Int => "Int or Nothing"
    case _      => "other"

object Helpers:
  inline def inc(x: Int): Int = x + 1

object LhReflect:
  inline def isOne(inline x: Int): String = ${ isOneImpl('x) }
  def isOneImpl(x: Expr[Int])(using Quotes): Expr[String] = x match
    case '{ 1 } => Expr("one")
    case _      => Expr("other")

  inline def size(s: String): Int = ${ sizeImpl('s) }
  def sizeImpl(s: Expr[String])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    Select.unique(s.asTerm, "length").appliedToNone.asExprOf[Int]

  inline def found[T]: Boolean = ${ foundImpl[T] }
  def foundImpl[T: Type](using Quotes): Expr[Boolean] = Expr(Expr.summon[T].isDefined)

  inline def isA(c: Char): Boolean = ${ isAImpl('c) }
  def isAImpl(c: Expr[Char])(using Quotes): Expr[Boolean] =
    import quotes.reflect.*
    val cases = List(CaseDef(Literal(CharConstant('a')), None, Expr(true).asTerm), CaseDef(Wildcard(), None, Expr(false).asTerm))
    Match(c.asTerm, cases).asExprOf[Boolean]

/** Prints `msg` before a method runs; moves a value's right-hand side into a private value. */
@scala.annotation.experimental
class traced(msg: String) extends scala.annotation.MacroAnnotation:
  def transform(using Quotes)(definition: quotes.reflect.Definition, companion: Option[quotes.reflect.Definition]): List[quotes.reflect.Definition] =
    import quotes.reflect.*
    definition match
      case DefDef(name, params, tpt, Some(rhs)) =>
        given Quotes = definition.symbol.asQuotes
        rhs.asExpr match
          case '{ $r: t } =>
            val traced = '{ println(${ Expr(msg) }); $r }.asTerm
            List(DefDef.copy(definition)(name, params, tpt, Some(traced)))
      case ValDef(name, tpt, Some(rhs)) =>
        val moved = Symbol.newVal(Symbol.spliceOwner, Symbol.freshName(name), tpt.tpe, Flags.Private, Symbol.noSymbol)
        List(ValDef(moved, Some(rhs)), ValDef.copy(definition)(name, tpt, Some(Ref(moved))))
      case _ =>
        report.error("traced only on a method or a value")
        List(definition)

/** Adds `def label: String`, the class's name in upper case, to a class. */
@scala.annotation.experimental
class labelled extends scala.annotation.MacroAnnotation:
  def transform(using Quotes)(definition: quotes.reflect.Definition, companion: Option[quotes.reflect.Definition]): List[quotes.reflect.Definition] =
    import quotes.reflect.*
    definition match
      case ClassDef(name, ctr, parents, self, body) =>
        val cls = definition.symbol
        val label = Symbol.newMethod(cls, "label", ByNameType(TypeRepr.of[String]), Flags.EmptyFlags, Symbol.noSymbol)
        val rhs = '{ ${ Expr(name.toUpperCase) } }.asTerm
        List(ClassDef.copy(definition)(name, ctr, parents, self, DefDef(label, _ => Some(rhs)) :: body))
      case _ =>
        report.error("labelled only on a class")
        List(definition)

object Warnings:
  inline def warned(inline x: Int): Int = ${ warnedImpl('x) }
  def warnedImpl(x: Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    report.warning("warned", x.asTerm.pos)
    report.warning("warned here")
    x

class Holder { type X; val xs: List[Any] = Nil }

@scala.annotation.experimental
object Slices:
  inline def refinedXs: List[Int] = ${ refinedXsImpl }
  def refinedXsImpl(using Quotes): Expr[List[Int]] =
    import quotes.reflect.*
    val alias = Symbol.newTypeAlias(Symbol.spliceOwner, "X", Flags.EmptyFlags, TypeRepr.of[Int], Symbol.noSymbol)
    val xs = Symbol.newVal(Symbol.spliceOwner, "xs", TypeRepr.of[List[Int]], Flags.EmptyFlags, Symbol.noSymbol)
    val refined = Refined(TypeTree.of[Holder], List(TypeDef(alias), ValDef(xs, None)), TypeRepr.of[Holder].typeSymbol)
    '{ new Holder { type X = Int; override val xs: List[Int] = List(1) } }.asTerm match
      case Inlined(_, _, Block(List(cls: ClassDef), Typed(made, _))) =>
        Select.unique(Block(List(cls), Typed(made, refined)), "xs").asExprOf[List[Int]]

  inline def typeArgPos[T]: String = ${ typeArgPosImpl(using Type.of[T]) }
  def typeArgPosImpl[T](using Type[T])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val pos = TypeTree.of[T].pos
    Expr(s"${pos.start}..${pos.end} ${TypeTree.of[T].show}")

trait Shown[T]:
  def shown: String

object Shown:
  implicit def auto[T]: Shown[T] = new Shown[T] { def shown = "auto" }

object Fields:
  inline def count[T]: Int = ${ countImpl[T] }
  def countImpl[T: Type](using Quotes): Expr[Int] = FieldCounter().count[T]

class FieldCounter:
  private case class Field[A](name: String, default: Option[A])
  def count[T: Type](using q: Quotes): Expr[Int] =
    val names = q.reflect.TypeRepr.of[T].typeSymbol.caseFields.map(_.name)
    val fields = names.map(n => Field[Int](n, None))
    Expr(fields.size)

object Searches:
  inline def foundIgnoringAuto[T]: Boolean = ${ foundIgnoringAutoImpl[T] }
  def foundIgnoringAutoImpl[T: Type](using Quotes): Expr[Boolean] =
    import quotes.reflect.*
    val auto = Symbol.classSymbol("macrolib.Shown").companionModule.methodMember("auto")
    Expr(Expr.summonIgnoring[T](auto*).isDefined)

  def summonInt(using Quotes): Expr[Int] = Expr.summon[Int].getOrElse('{ 0 })

  inline def inBlock: Int = ${ inBlockImpl }
  def inBlockImpl(using Quotes): Expr[Int] = '{
    def foo =
      given Int = 42
      ${ summonInt }
    foo
  }

  inline def inObject: Int = ${ inObjectImpl }
  def inObjectImpl(using Quotes): Expr[Int] = '{
    object Foo:
      given Int = 43
      val x = ${ summonInt }
    Foo.x
  }

  inline def usingClass: Int = ${ usingClassImpl }
  def usingClassImpl(using Quotes): Expr[Int] = '{
    class Foo(using Int):
      val x = ${ summonInt }
    new Foo(using 44).x
  }

  inline def companionName[T]: String = ${ companionNameImpl[T] }
  def companionNameImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val module = TypeRepr.of[T].typeSymbol.companionModule
    val companion = module.companionClass
    val one = module == TypeRepr.of[T].typeSymbol.companionModule
    Expr((if companion.isNoSymbol then "" else companion.fullName) + (if one then "" else " twice"))

  inline def outerQuotes: Int = ${ outerQuotesImpl }
  def outerQuotesImpl(using outer: Quotes): Expr[Int] = '{
    given Int = 45
    ${ summonInt(using outer) }
  }

  inline def sibling: Int = ${ siblingImpl }
  def siblingImpl(using Quotes): Expr[Int] = '{
    def a =
      given Int = 46
      0
    def b = ${ summonInt }
    a + b
  }

  def pick(a: Int)(f: Int => Int): Int = f(a)
  def pick(a: Int)(f: PartialFunction[Int, Int]): Option[Int] = f.lift(a)

  inline def picked(inline f: PartialFunction[Int, Int]): Option[Int] = ${ pickedImpl('f) }
  def pickedImpl(f: Expr[PartialFunction[Int, Int]])(using Quotes): Expr[Option[Int]] =
    import quotes.reflect.*
    val to = TypeRepr.of[PartialFunction[Int, Int] => Option[Int]]
    val sel = Select.overloaded('{ Searches }.asTerm, "pick", Nil, List(Literal(IntConstant(1))), to)
    Apply(sel, List(f.asTerm)).asExprOf[Option[Int]]

  inline def annotationsOf[T]: String = ${ annotationsOfImpl[T] }
  def annotationsOfImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.annotations.map(_.show).mkString(", "))

  /** The types of the annotations of the primary constructor's parameters and of the case fields
    * of `T`, as Magnolia collects them.
    */
  inline def fieldAnnotationsOf[T]: String = ${ fieldAnnotationsOfImpl[T] }
  def fieldAnnotationsOfImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val cls = TypeRepr.of[T].typeSymbol
    def shown(s: Symbol) = s.name + ": " + s.annotations.map(_.tpe.show).mkString(" ")
    val params = cls.primaryConstructor.paramSymss.flatten.map(shown)
    Expr((params ++ cls.caseFields.map(shown)).mkString(", "))

  /** The annotations of the primary constructor's parameters of `T`, as Magnolia splices them,
    * expanded while typing.
    */
  transparent inline def paramAnnotationValues[T]: List[Any] = ${ paramAnnotationValuesImpl[T] }
  def paramAnnotationValuesImpl[T: Type](using Quotes): Expr[List[Any]] =
    import quotes.reflect.*
    val params = TypeRepr.of[T].typeSymbol.primaryConstructor.paramSymss.flatten
    Expr.ofList(params.flatMap(_.annotations).map(_.asExpr))

  inline def paramsOf[T](inline name: String): String = ${ paramsOfImpl[T]('name) }
  def paramsOfImpl[T: Type](name: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val m = TypeRepr.of[T].typeSymbol.methodMember(name.valueOrAbort).head
    val (first, again) = (m.paramSymss.flatten, m.paramSymss.flatten)
    val decls = TypeRepr.of[T].typeSymbol.declarations.count(d => first.contains(d))
    Expr(s"${first.map(_.name).mkString(",")} same=${first == again} declared=$decls")

object TypeHoles:
  inline def applied[F[_]]: String = ${ appliedImpl[F] }
  def appliedImpl[F[_]](using Quotes, Type[F]): Expr[String] = Expr(Type.show[F[Int]])

  inline def localType[A](a: A): String = ${ localTypeImpl[A]('a) }
  def localTypeImpl[A](a: Expr[A])(using Quotes, Type[A]): Expr[String] =
    type X
    given Type[X] = Type.of[A].asInstanceOf[Type[X]]
    val x = a.asExprOf[X]
    '{ $x.toString }

  class Field(using Quotes)(val tpe: Type[?]):
    type FieldType
    def typed: Type[FieldType] = tpe.asInstanceOf[Type[FieldType]]

  inline def pathType[A](a: A): String = ${ pathTypeImpl[A]('a) }
  def pathTypeImpl[A](a: Expr[A])(using Quotes, Type[A]): Expr[String] =
    val shown = Option(Field(Type.of[A])).map { field =>
      given Type[field.FieldType] = field.typed
      val x = a.asExprOf[field.FieldType]
      '{ $x.toString }
    }
    shown.get

  class Aliased[F](val tpe: Type[F]):
    type FieldType = F

  inline def aliasedPathType[A](a: A): String = ${ aliasedPathTypeImpl[A]('a) }
  def aliasedPathTypeImpl[A](a: Expr[A])(using Quotes, Type[A]): Expr[String] =
    val shown = Option[Aliased[?]](new Aliased(Type.of[A])).map { field =>
      given Type[field.FieldType] = field.tpe
      val x = a.asExprOf[field.FieldType]
      '{ $x.toString }
    }
    shown.get
@JavaAnnot(c = 1, a = 2) class Retired
@JavaAnnot(a = 2) class Retiring

trait Svc:
  def run(): Int

trait Box[T]:
  def get: T

/** Values let in methods `Symbol.newMethod` made, local and of a new class; a selection on a
 *  spliced `Expr[Box[T]]`. */
@scala.annotation.experimental
object Rpc:
  inline def letIn(): Int = ${ letInImpl }
  def letInImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val run = Symbol.newMethod(Symbol.spliceOwner, "run", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[Int]))
    val body = ValDef.let(run, "x", '{ 41 }.asTerm) { v => '{ ${ v.asExprOf[Int] } + 1 }.asTerm }
    Block(List(DefDef(run, _ => Some(body))), Apply(Ref(run), Nil)).asExprOf[Int]

  inline def make(): Svc = ${ makeImpl }
  def makeImpl(using Quotes): Expr[Svc] =
    import quotes.reflect.*
    val parents = List(TypeTree.of[Object], TypeTree.of[Svc])
    def decls(cls: Symbol): List[Symbol] =
      List(Symbol.newMethod(cls, "run", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[Int])))
    val cls = Symbol.newClass(Symbol.spliceOwner, "Impl", parents.map(_.tpe), decls, selfType = None)
    val run = cls.declaredMethod("run").head
    val body = ValDef.let(run, "x", '{ 41 }.asTerm) { v => '{ ${ v.asExprOf[Int] } + 1 }.asTerm }
    val clsDef = ClassDef(cls, parents, List(DefDef(run, _ => Some(body))))
    val made = Typed(Apply(Select(New(TypeIdent(cls)), cls.primaryConstructor), Nil), TypeTree.of[Svc])
    Block(List(clsDef), made).asExprOf[Svc]

  inline def lambdas(): Int = ${ lambdasImpl }
  def lambdasImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val tpe = MethodType(List("x"))(_ => List(TypeRepr.of[Int]), _ => TypeRepr.of[Int])
    val lam = Lambda(Symbol.spliceOwner, tpe, (_, ps) => ps.head.asInstanceOf[Term])
    val eta = Select.unique(Literal(StringConstant("abc")), "charAt").etaExpand(Symbol.spliceOwner)
    '{ ${ lam.asExprOf[Int => Int] }(1) + ${ eta.asExprOf[Int => Char] }(0).toInt }

  inline def unbox(b: Box[String]): String = ${ unboxImpl[String]('b) }
  def unboxImpl[T](b: Expr[Box[T]])(using Quotes, Type[T]): Expr[T] =
    import quotes.reflect.*
    '{ $b.get }.asTerm.asExprOf[T]

class Tally:
  var shown = 0
  private var hidden = 0
  def bump(): Int =
    shown = shown + 1
    hidden = hidden + 2
    shown + hidden

object Returns:
  def firstEven(xs: List[Int]): Int =
    var rest = xs
    while rest.nonEmpty do
      if rest.head % 2 == 0 then return rest.head
      rest = rest.tail
    -1

  def skipped(n: Int): Unit =
    if n > 0 then return
    println(n)

class Greeter:
  def greet(n: Int): String = s"hello $n"

trait Loud extends Greeter:
  override def greet(n: Int): String = super.greet(n).toUpperCase

object Supers:
  def excited: Greeter = new Greeter:
    override def greet(n: Int): String = super.greet(n) + "!"

  def loud: Greeter = new Greeter with Loud:
    override def greet(n: Int): String = super[Loud].greet(n) + "?"

  def leaves(e: Expr[Int])(using Quotes): Int =
    import quotes.reflect.*
    var n = 0
    val counter = new TreeTraverser:
      override def traverseTree(t: Tree)(owner: Symbol): Unit =
        n += 1
        super.traverseTree(t)(owner)
    counter.traverseTree(e.asTerm)(Symbol.spliceOwner)
    n

object TypeTrees:
  def element(using Quotes): String = Type.show[List[Int] match { case List[t] => t }]

  def sized(xs: Seq[Int]): Int =
    val s: Seq[Int] { def size: Int } = xs
    s.size

object LocalAliases:
  def distinct(xs: List[Int]): Int =
    type Counts = Map[Int, Int]
    object Counter:
      def add(counts: Counts, x: Int): Counts = counts.updated(x, counts.getOrElse(x, 0) + 1)
    xs.foldLeft(Map.empty: Counts)(Counter.add).size

object Parameterless:
  def described(e: Throwable): String = e.getClass.toString() + ": " + e.getMessage

object CapturedRefs:
  inline def matched[A](a: A): Unit = ${ matchedImpl('a) }
  def matchedImpl[A: Type](a: Expr[A])(using Quotes): Expr[Unit] = '{ $a match { case _ => () } }

  inline def refined(inline e: Any): Any = ${ refinedImpl('e) }
  def refinedImpl(e: Expr[Any])(using Quotes): Expr[Any] = e match
    case '{ type t; def r(a: `t`): String = $x(a): String; $y(r): String } => '{ ${ Expr(x.show) } }
    case '{ type t; type u; ($ls: List[`t`]).map[`u`]($f) } => '{ ${ Expr(ls.show + f.show) } }
    case _ => e

@scala.annotation.experimental
object ErasedQuotes:
  import scala.language.experimental.erasedDefinitions
  inline def zero(i: Int): Int = ${ zeroImpl('{ i }) }
  def zeroImpl(erased i: Expr[Int])(using Quotes): Expr[Int] = '{ 0 }

trait ContextLift[T]:
  def lifted(x: T): Int ?=> T

class IntContextLift extends ContextLift[Int]:
  def lifted(x: Int): Int ?=> Int = x + summon[Int]

trait Lifts[T]:
  type Underlying
  def toExpr(x: T): Expr[Underlying]

object MemberTypeTags:
  given [U]: Lifts[Expr[U]] = new Lifts[Expr[U]]:
    type Underlying = U
    def toExpr(x: Expr[U]): Expr[U] = x
  def shown(x: Any): String = x.toString
  def lifted[T](x: T)(using e: Lifts[T])(using underlyingTag: Type[e.Underlying])(using Quotes): Expr[String] =
    val underlying: Expr[e.Underlying] = e.toExpr(x)
    '{ shown($underlying) }

object WideTuples:
  inline def ends(inline x: Any): Any = ${ endsImpl('x) }
  def endsImpl(x: Expr[Any])(using Quotes): Expr[Any] = x match
    case '{
          (
              $a1: Int, $a2: Int, $a3: Int, $a4: Int, $a5: Int, $a6: Int, $a7: Int, $a8: Int, $a9: Int,
              $a10: Int, $a11: Int, $a12: Int, $a13: Int, $a14: Int, $a15: Int, $a16: Int, $a17: Int,
              $a18: Int, $a19: Int, $a20: Int, $a21: Int, $a22: Int, $a23: Int
          )
        } =>
      '{ ($a1, $a23) }
    case _ => x

trait Reprs:
  type Repr[X]
  def int(x: Int): Repr[Int]

object ReprQuotes:
  def lifted[R[_]: Type](sym: Expr[Reprs { type Repr[X] = R[X] }], x: Expr[Int])(using Quotes): Expr[R[Int]] =
    '{ $sym.int($x).asInstanceOf[R[Int]] }

@scala.annotation.experimental
object PolyHoles:
  import scala.language.experimental.quotedPatternsWithPolymorphicFunctions
  inline def firstOf(inline f: Any): String = ${ firstOfImpl('f) }
  def firstOfImpl(f: Expr[Any])(using Quotes): Expr[String] = f match
    case '{ [A] => (x: A, y: A) => $b[A](x, y): A } => '{ $b[String]("first", "second") }
    case _ => Expr("not matched")

object Inherited:
  def firstPlusOne: Int = List(1, 2).map(_ + 1).head
  def firstOf(using Quotes)(owner: quotes.reflect.Symbol): quotes.reflect.Term =
    import quotes.reflect.*
    ValDef.let(owner, List('{ 1 }.asTerm, '{ 2 }.asTerm)) { vs => vs.head }
  case class Pair(x: Int)
  trait Shows[A]:
    def show(a: A): String
  given Shows[Pair] with
    def show(a: Pair): String = a.x.toString

trait HasInner:
  object Inner:
    def v: Int = 1
  val plain: Int = 2
trait AbstractFirst:
  def first: Int
  def first(i: Int): Int
trait ConcreteFirst:
  def first: Int = 1
  def first(i: Int): Int = i

object InheritsInner extends HasInner, ConcreteFirst, AbstractFirst:
  object Own
  def viaObject: Int = InheritsInner.first + InheritsInner.first(2) + Inner.v
  def viaBound[T <: Seq[Int]](t: T): Int = t.head
  def viaBoth(x: ConcreteFirst & AbstractFirst): Int = x.first + x.first(3)

sealed trait AnonymousChild
object AnonymousChild:
  val instance: AnonymousChild = new AnonymousChild {}
  def create(s: String): String = s + "!"
  inline def make: String = ${ makeImpl }
  def makeImpl(using Quotes): Expr[String] = Expr(create("traced"))

object TypeIdentity:
  inline def probe[T]: String = ${ probeImpl[T] }
  def probeImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    def identical(a: TypeRepr, b: TypeRepr) = a.asInstanceOf[AnyRef] eq b.asInstanceOf[AnyRef]
    val t = TypeRepr.of[T]
    val i = TypeRepr.of[Int]
    val l = TypeRepr.of[List[Int]]
    val back = i.asType match { case '[x] => identical(TypeRepr.of[x], i) }
    val ofInt = identical(i, TypeRepr.of[Int])
    val ofList = identical(l, TypeRepr.of[List[Int]])
    Expr(s"$ofInt ${identical(i.dealias, i)} $ofList $back ${identical(t, i)}")

object TermRefs:
  inline def ofType[T]: String = ${ ofTypeImpl[T] }
  def ofTypeImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    val r = s.termRef
    val kind = r match { case _: TypeRef => "TypeRef"; case TermRef(q, n) => s"TermRef ${q.show} $n" }
    Expr(s"${r.qualifier.show} ${r.termSymbol.name} ${r.termSymbol.isClassDef} $kind ${r.show} " +
      s"${r.show(using Printer.TypeReprStructure)} $r ${r.typeSymbol == s} ${r.isSingleton} ${r == s.typeRef}")

/** A method-local enum with cases of parameters, matched with a sequence wildcard, as the macro
  * implementation of Tapir's `modify` has one.
  */
object LocalEnums:
  def sizes(): Int =
    enum Element:
      case Term(name: String, args: String*)
      case Functor(name: String, method: String)
    def size(path: List[Element]): Int = path match
      case Element.Term(name, args @ _*) :: rest => name.length + args.size + rest.size
      case Element.Functor(name, _) :: _         => name.length
      case _                                     => 0
    size(List(Element.Term("abc", "x"), Element.Functor("d", "e")))

/** The objects `Symbol.requiredModule` finds by path. */
object Modules:
  inline def required(inline path: String): String = ${ requiredImpl('path) }

  def requiredImpl(path: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val module = Symbol.requiredModule(path.valueOrAbort)
    Expr(module.fullName)

/** An annotation a macro asks for by its base class. */
class baseMark(val tag: String = "") extends scala.annotation.StaticAnnotation

/** An annotation of a subclass of `baseMark`. */
class subMark(tag: String = "") extends baseMark(tag)

object SubAnnotations:
  /** The parameters of the constructor of `T` with an annotation of class `baseMark` or a subclass,
    * each with the string argument of the one `getAnnotation` finds.
    */
  inline def marked[T]: List[String] = ${ markedImpl[T] }

  def markedImpl[T: Type](using Quotes): Expr[List[String]] =
    import quotes.reflect.*
    val base = TypeRepr.of[baseMark].typeSymbol
    val params = TypeRepr.of[T].typeSymbol.primaryConstructor.paramSymss.flatten
    val tag: Term => String = {
      case Apply(_, List(Literal(StringConstant(s)))) => s
      case _                                          => "-"
    }
    val marked = params.filter(_.hasAnnotation(base))
    Expr(marked.map(p => p.name + "=" + p.getAnnotation(base).map(tag).getOrElse("none")))

object Cyclic:
  /** Reads whether each owner of the splice is a method, catching what it throws as `form` says;
   *  as each form that does not read the exception's text for `all`; for `nested` and `same`,
   *  reads a type referring to each term owner, which dotty answers without completing it.
   */
  transparent inline def caught(inline form: String): String = ${ caughtImpl('form) }
  def caughtImpl(form: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val chain = Iterator.iterate(Symbol.spliceOwner)(_.owner).takeWhile(!_.isPackageDef).toList
    val forms = form.valueOrAbort match
      case "all" => List("Throwable", "Exception", "NonFatal", "Try", "class", "superclass", "trace", "cause")
      case one => List(one)
    def read(s: Symbol): String = s.flags.is(Flags.Method).toString
    def caught(s: Symbol)(form: String): String = form match
      case "Throwable" => try read(s) catch case _: Throwable => "caught"
      case "Exception" => try read(s) catch case _: Exception => "caught"
      case "NonFatal" => try read(s) catch case scala.util.control.NonFatal(_) => "caught"
      case "RuntimeException" => try read(s) catch case _: RuntimeException => "caught"
      case "Try" => scala.util.Try(read(s)).getOrElse("caught")
      case "class" => try read(s) catch case e: Throwable => e.getClass.getName
      case "superclass" => try read(s) catch case e: Throwable => e.getClass.getSuperclass.getName
      case "trace" => try read(s) catch case e: Throwable => e.getStackTrace.length.toString
      case "cause" => try read(s) catch case e: Throwable => String.valueOf(e.getCause)
      case "message" => try read(s) catch case e: Throwable => e.getMessage
      case "string" => try read(s) catch case e: Throwable => e.toString
      case "wrapped" => try read(s) catch case e: Throwable => throw new RuntimeException("wrapped", e)
      case _ if !s.isTerm => "-"
      case "nested" =>
        try TypeRepr.of[List].appliedTo(s.termRef).typeSymbol.name catch case _: Throwable => "caught"
      case "same" => try (s.termRef =:= s.termRef).toString catch case _: Throwable => "caught"
    Expr(chain.map(s => forms.map(caught(s)).mkString("/")).mkString(" < "))

object OwnedFills:
  /** A function `p => (p + 1) * 2 + 1` whose method is made with `Symbol.newMethod`; its body, a
    * quote whose hole is filled with a quote defining a value, is moved there by `changeOwner`.
    */
  inline def plusOne: Int => Int = ${ plusOneImpl }

  def inner(x: Expr[Int])(using Quotes): Expr[Int] = '{
    val v = $x + 1
    v * 2
  }

  def plusOneImpl(using Quotes): Expr[Int => Int] =
    import quotes.reflect.*
    val sym = Symbol.newMethod(
      Symbol.spliceOwner,
      "f",
      MethodType(List("p"))(_ => List(TypeRepr.of[Int]), _ => TypeRepr.of[Int])
    )
    val dd = DefDef(
      sym,
      { case List(List(p: Term)) => Some('{ ${ inner(p.asExprOf[Int]) } + 1 }.asTerm.changeOwner(sym)) }
    )
    Block(List(dd), Closure(Ref(sym), None)).asExprOf[Int => Int]

  /** `x() + f()`, 63, where the quote `x` defining values is spliced both into the body of a
    * method `f` made with `Symbol.newMethod` and moved there by `changeOwner`, and beside it.
    */
  inline def shared: Int = ${ sharedImpl }

  def sharedImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val x = '{ val a = 10; var b = a; b = b + 1; () => b + a }
    val sym = Symbol.newMethod(Symbol.spliceOwner, "f", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[Int]))
    val dd = DefDef(sym, _ => Some('{ $x() * 2 }.asTerm.changeOwner(sym)))
    val call = Apply(Ref(sym), Nil).asExprOf[Int]
    Block(List(dd), '{ $x() + $call }.asTerm).asExprOf[Int]

  /** `x() + f()`, 42, the body of `f` the quote `x` itself, moved there by `changeOwner`. */
  inline def sharedTree: Int = ${ sharedTreeImpl }

  def sharedTreeImpl(using Quotes): Expr[Int] =
    val x = '{ val a = 10; var b = a; b = b + 1; () => b + a }
    besideMethod(x)((e, f) => '{ $e() + $f() })

  /** `q + f()`, 84, the body of `f` the quote `q`, whose hole defines values. */
  inline def sharedQuote: Int = ${ sharedQuoteImpl }

  def sharedQuoteImpl(using Quotes): Expr[Int] =
    val x = '{ val a = 10; var b = a; b = b + 1; () => b + a }
    besideMethod('{ $x() * 2 })((e, f) => '{ $e + $f })

  /** `i + f()`, the body of `f` the argument `i`. */
  inline def sharedArg(inline i: Int): Int = ${ sharedArgImpl('i) }

  def sharedArgImpl(i: Expr[Int])(using Quotes): Expr[Int] = besideMethod(i)((e, f) => '{ $e + $f })

  /** `{ def f(): T = body; result(body, f()) }`, `body` in `f` by `changeOwner`. */
  def besideMethod[T: Type](body: Expr[T])(result: (Expr[T], Expr[T]) => Expr[Int])(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val sym = Symbol.newMethod(Symbol.spliceOwner, "f", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[T]))
    val dd = DefDef(sym, _ => Some(body.asTerm.changeOwner(sym)))
    Block(List(dd), result(body, Apply(Ref(sym), Nil).asExprOf[T]).asTerm).asExprOf[Int]

  /** The names and owners of the definitions in a tree before and after `changeOwner` on it, and
    * whether the copy has the tree's symbols.
    */
  inline def changedSymbols: String = ${ changedSymbolsImpl }

  def changedSymbolsImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    def definitions(t: Tree): List[Symbol] =
      val all = new TreeAccumulator[List[Symbol]]:
        def foldTree(found: List[Symbol], t: Tree)(owner: Symbol): List[Symbol] = t match
          case d: Definition => foldOverTree(found :+ d.symbol, t)(owner)
          case _ => foldOverTree(found, t)(owner)
      all.foldTree(Nil, t)(Symbol.spliceOwner)
    val f = Symbol.newMethod(Symbol.spliceOwner, "f", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[Int]))
    val x = '{ def g(p: Int) = { val q = p; q }; g(1) }.asTerm.changeOwner(f)
    val (before, after) = (definitions(x), definitions(x.changeOwner(Symbol.spliceOwner)))
    def show(symbols: List[Symbol]) = symbols.map(s => s"${s.name} of ${s.owner.name}").mkString(", ")
    Expr(s"${show(before)}; ${show(after)}; ${before.exists(after.contains)}; ${show(definitions(x))}")

  /** The names and owners of the definitions a `TreeAccumulator` finds in quotes: one without
    * holes, then ones whose holes are filled with a quote, twice, with a quote with a filled hole,
    * with the argument `x` and with a quote over a parameter; then in what patterns match of them.
    */
  inline def filledDefinitions(inline x: Int): String = ${ filledDefinitionsImpl('x) }

  def filledDefinitionsImpl(x: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    def definitions(e: Expr[Any]): String =
      val all = new TreeAccumulator[List[String]]:
        def foldTree(found: List[String], t: Tree)(owner: Symbol): List[String] = t match
          case d: Definition => foldOverTree(found :+ s"${d.symbol.name} of ${d.symbol.owner.name}", t)(owner)
          case _ => foldOverTree(found, t)(owner)
      all.foldTree(Nil, e.asTerm)(Symbol.spliceOwner).mkString(", ")
    val c = '{ val c = 1; c }
    val twice = '{ val b = $c; val d = $c; b + d }
    val nested = '{ def m(p: Int) = { val q = $c; q + p }; m(3) }
    def doubled(p: Expr[Int]) = '{ val z = $p; z * 2 }
    val matched = '{ val b = $c; b + 1 } match
      case '{ val y: Int = $rhs; y + 1 } => definitions(rhs)
    val all = List('{ val a = 2; a }, twice, '{ val e = $nested; e }, '{ val b = $x; b }, '{ (p: Int) => ${ doubled('p) } }, c)
    Expr((all.map(definitions) :+ matched).mkString("\n"))

  /** `f()`, 68, whose value and method are definitions `changeOwner` is called on: they keep the
    * symbols the body of `f` refers to.
    */
  inline def changedDefinitions: Int = ${ changedDefinitionsImpl }

  def changedDefinitionsImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    val int = TypeRepr.of[Int]
    val f = Symbol.newMethod(Symbol.spliceOwner, "f", MethodType(Nil)(_ => Nil, _ => int))
    val v = Symbol.newVal(f, "v", int, Flags.EmptyFlags, Symbol.noSymbol)
    val g = Symbol.newMethod(f, "g", MethodType(List("p"))(_ => List(int), _ => int))
    val value = ValDef(v, Some('{ val x = 20; x + 1 }.asTerm.changeOwner(v))).changeOwner(f)
    val method = DefDef(g, ps => Some('{ ${ ps.head.head.asInstanceOf[Term].asExprOf[Int] } + 5 }.asTerm)).changeOwner(f)
    val result = '{ ${ Ref(v).asExprOf[Int] } * 2 + ${ Apply(Ref(g), List(Ref(v))).asExprOf[Int] } }
    val fd = DefDef(f, _ => Some(Block(List(value, method), result.asTerm)))
    Block(List(fd), Apply(Ref(f), Nil)).asExprOf[Int]
