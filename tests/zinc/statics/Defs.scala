package p

class Dep
class Made
class Given

object Inl:
  inline def make: Made = new Made
  inline given Given = new Given
  @inline def old: Dep = new Dep
