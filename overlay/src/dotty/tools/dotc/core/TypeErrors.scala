// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); changed:
//   compiler/src/dotty/tools/dotc/core/TypeErrors.scala
package dotty.tools.dotc.core

import scala.quoted.runtime.impl.Unsupported

/** dotty's type error as a macro catches it: an `Exception` without a stack trace. */
abstract class TypeError extends Exception("") {
  override def fillInStackTrace(): Throwable = this
}

/** dotty's cyclic reference, thrown when a macro reads a definition whose type is being
 *  inferred (refusal `what`): reading its message refuses the expansion, as does the frontend
 *  when it leaves the macro.
 */
class CyclicReference(what: String) extends TypeError {
  override def getMessage(): String = throw new Unsupported(what)
}
