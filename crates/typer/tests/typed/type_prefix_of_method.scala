class B { type a = Int }
def foo: B = ???
def bar(x: Int): B = ???
type T <: foo.a
type U <: bar.a
type V <: bar.zz
