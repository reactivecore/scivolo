class Outer[Y]:
  class Inner[X]
class Two[A, B](val a: A)

object Wild:
  type Both[X, Y] = Y & List[X]
  type Fun[X, Y] = Map[X, Y => Y]
  type In[X, Y] = Outer[Y]#Inner[X]
  type First[X] = Two[X, Int]
  trait Holder:
    type H
    def first: First[H]
  def both(x: Both[?, Product]): Int = x.length
  def fun(x: Fun[?, Int]): Int = x.values.head(1)
  def in(x: In[?, Int]): Int = 4
  def main(h: Holder): Any =
    val a = { val x = h; x.first }
    a.a
