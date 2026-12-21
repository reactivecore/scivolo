object Lib {
  inline def mk(inline b: Int): Int = {
    trait A { def z: Int = 1; def s: Int = z }
    trait B extends A { override def z: Int = super.z + b }
    class K extends B
    new K().s
  }
}
