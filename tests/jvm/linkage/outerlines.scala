package outerlines

trait S { self =>
  def name: String
  class Foo:
    inline def show: String = self.name
}

class Other extends S:
  def name = "other"

class Shown extends S:
  def name = "shown"
  val s = new Other
  def shown = (new s.Foo).show

class Fn(val f: () => Int)

object Crash extends Fn(() => {
  val n = 3
  n * 2
})

object Wide:
  val f: (Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int, Int,
    Int, Int, Int, Int, Int) => Int = (a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13,
    a14, a15, a16, a17, a18, a19, a20, a21, a22, a23) => a1 + a23
