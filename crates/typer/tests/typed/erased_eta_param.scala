//> using options -language:experimental.erasedDefinitions
def bar(erased x: Int, y: Int): Int = y
def consume(f: (erased x: Int, y: Int) => Int) = f(1, 2)
val a = consume(bar)
val b: (erased x: Int, y: Int) => Int = bar
val c = consume((erased x, y) => y)
