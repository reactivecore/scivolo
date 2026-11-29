object ParentAliasOfOverridingTrait {
  trait M[A] { def value: A = ??? }
  trait One {
    type Op[A]
    type Alias = Op[Int]
    type Alias1[A] = Op[A]
  }
  trait Two extends One {
    trait Op[A] extends M[A]
    class View extends Alias { value.toChar }
    class View1 extends Alias1[Int] { value.toChar }
  }
}
