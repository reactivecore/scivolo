// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); changed:
//   compiler/src/scala/quoted/runtime/impl/ExprImpl.scala
package scala.quoted.runtime.impl

import scala.quoted.{Expr, Type}

/** An operation of `Quotes` the frontend does not implement; it refuses the expansion running
 *  also when the macro catches it.
 */
final class Unsupported(what: String) extends RuntimeException(what) {
  QuoteHost.refuse(what)
}

/** An `Expr` of splice scope `scope`, or a `Tree` if `tree`; equal to another of the same
 *  expansion, kind and tree, an `Expr` also of the same scope.
 */
final class ExprImpl(val id: Int, val expansion: Int, val tree: Boolean, val scope: Int = QuoteHost.scope)
    extends Expr[Any] {
  private var hash = 0
  private var hashed = false
  override def toString: String = if (tree) throw new Unsupported("Tree.toString") else super.toString
  override def equals(that: Any): Boolean = that match {
    case e: ExprImpl =>
      (this eq e) || tree == e.tree && (tree || scope == e.scope) && running && e.running &&
        (id == e.id || identity == e.identity)
    case _ => false
  }
  override def hashCode: Int = {
    if (!hashed) {
      hash = if (running) identity else System.identityHashCode(this)
      hashed = true
    }
    hash
  }
  private def running: Boolean = expansion == QuoteHost.expansion()
  private def identity: Int = ReflectOps.one("treeIdentity", id)
}

/** A `Type`, or a `TypeRepr` if `repr`. */
final class TypeImpl(val id: Int, val expansion: Int, val repr: Boolean) extends Type[Nothing] {
  override def toString: String =
    if (repr) ReflectOps.text("typeString", QuoteHost.typeId(this)) else super.toString
  override def equals(that: Any): Boolean = that match {
    case t: TypeImpl if repr && t.repr => (this eq t) || identity == t.identity
    case _                             => this eq that.asInstanceOf[AnyRef]
  }
  override def hashCode: Int = if (repr) identity else System.identityHashCode(this)
  private def identity: Int = ReflectOps.one("typeIdentity", QuoteHost.typeId(this))
}
