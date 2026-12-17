import scala.quoted.*

class QuotesBoundCtx[C <: Quotes & Singleton](val qctx: C) {
  given C = qctx
  def unit: Expr[Unit] = '{ () }
  def int: Type[Int] = Type.of[Int]
}

object quotesbound {
  def main(args: Array[String]): Unit = println("quotes of a bounded type")
}
