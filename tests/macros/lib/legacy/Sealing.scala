package legacy

import scala.quoted.*

trait CipherOps:
  def blockSize(c: javax.crypto.Cipher): Int = c.getBlockSize

final class Sealed(val n: Int) extends CipherOps

object Sealing:
  inline def size: Int = ${ sizeImpl }
  def sizeImpl(using Quotes): Expr[Int] = Expr(Sealed(3).n)

  inline def blockSize: Int = ${ blockSizeImpl }
  def blockSizeImpl(using Quotes): Expr[Int] = Expr(Sealed(3).blockSize(null))
