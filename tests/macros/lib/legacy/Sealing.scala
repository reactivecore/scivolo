package legacy

import scala.quoted.*

trait CipherOps:
  def blockSize(c: javax.crypto.Cipher): Int = c.getBlockSize

final class Sealed(val n: Int) extends CipherOps

object Made:
  var count = 0

class Plain:
  def make(): Object = "plain"

class Maker extends Plain:
  override def make(): java.security.SecureRandom = null

class Keyed:
  val random: java.security.SecureRandom = { Made.count += 1; null }

class Givens:
  given random(using n: Int): java.security.SecureRandom = null

object Sealing:
  inline def size: Int = ${ sizeImpl }
  def sizeImpl(using Quotes): Expr[Int] = Expr(Sealed(3).n)

  inline def blockSize: Int = ${ blockSizeImpl }
  def blockSizeImpl(using Quotes): Expr[Int] = Expr(Sealed(3).blockSize(null))

  inline def made: String = ${ madeImpl }
  def madeImpl(using Quotes): Expr[String] = Expr(String.valueOf((Maker(): Plain).make()))

  inline def keyed: Int = ${ keyedImpl }
  def keyedImpl(using Quotes): Expr[Int] =
    Keyed()
    Expr(Made.count)
