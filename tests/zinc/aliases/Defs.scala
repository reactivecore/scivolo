package p

class Target
class Bound
type Alias = Target
type Bounded <: Bound

object Opaques:
  opaque type Op = Target
  object Op:
    def apply(t: Target): Op = t

class Holder:
  type Inner = Target

object Exports:
  def exported: Int = 1
  class ExportedClass
