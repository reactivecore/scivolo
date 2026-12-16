package lib

trait Compressor[-R]:
  def apply[R2 <: R](body: List[R2]): String

class GZip[R] extends Compressor[R]:
  def apply[R2 <: R](body: List[R2]): String = "gzip of " + body.size
