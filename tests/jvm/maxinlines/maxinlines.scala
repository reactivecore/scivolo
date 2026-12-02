//> using options -Xmax-inlines 64

inline def count(inline n: Int): Int = inline if n == 0 then 0 else 1 + count(n - 1)

@main def maxinlines = println(count(40))
