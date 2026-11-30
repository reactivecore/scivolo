class C[X]
class D
type F = [X] =>> C[X]
val a = new ([A] =>> Int)
val b = new ([A] =>> D)
val c = new F
@([A] =>> Int) def i = 1
