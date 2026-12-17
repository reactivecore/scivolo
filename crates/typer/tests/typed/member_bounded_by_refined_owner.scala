abstract class Stub { outer =>
  type Self <: Stub { type Self <: outer.Self }
  def append(name: String): Self
  def self: Self
  def appendOne(s: Self): Self = s.append("x")
  def appendAll(names: List[String]): Self = names.foldLeft(self)((stub, name) => stub.append(name))
}
