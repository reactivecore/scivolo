package mir

import scala.deriving.Mirror

class Uses:
  def product: Mirror.ProductOf[Dog] = summon[Mirror.ProductOf[Dog]]
  def sum: Mirror.SumOf[Animal] = summon[Mirror.SumOf[Animal]]
