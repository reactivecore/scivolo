object Test {
  def id2: Function1[1 | 0, 1 | 0] {
    def apply(x: 1 | 0): x.type
  } = ???
  id2(0): 0
}
