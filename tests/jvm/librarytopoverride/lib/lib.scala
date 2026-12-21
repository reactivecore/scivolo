trait Top { def z: Int = 100 }

object Lib {
  inline def outer(inline b: Int): Int = {
    trait B extends Top { override def z: Int = b + 1 }
    class K extends B
    new K().z + (new K(): Top).z
  }
}
