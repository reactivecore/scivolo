package subset

import scala.quoted.*

inline def shout(inline s: String): String = ${ shoutImpl('s) }

def shoutImpl(s: Expr[String])(using Quotes): Expr[String] = s.value match
  case Some(v) => Expr(v.toUpperCase + "!")
  case None => '{ $s.toUpperCase + "!" }
