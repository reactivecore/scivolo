import scala.language.implicitConversions

/** Members of an opaque type named by its path (`Ids.Id`) or its simple name inside its object, given
  * by conversions and by extension methods of givens.
  */
class Any1(a: Any) { def me: String = "any"; def plus(i: Int): String = "any plus"; def apply(i: Int): String = "any apply" }
class Int1(a: Int) { def me: String = "int"; def plus(i: Int): String = "int plus"; def apply(i: Int): String = "int apply" }
class Str1(a: Int) { def me: String = "str"; def plus(i: String): String = "str plus" }

trait Ext[A] { extension (a: A) def ext: String; extension (a: A) def exts(i: Int): String }
class ExtOf[A](n: String) extends Ext[A] {
  extension (a: A) def ext: String = n
  extension (a: A) def exts(i: Int): String = n + i
}

object Outer {
  object Low1 { implicit def any1[A](a: A): Any1 = Any1(a) }
  import Low1.*

  object Methods {
    implicit def int1(x: Int): Int1 = Int1(x)
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${y.me}, ${y.plus(1)}, name ${z.me}, ${z.plus(1)}, literal ${2.me}"
    }
  }

  object Classes {
    implicit class Int2(x: Int) { def me: String = "int"; def plus(i: Int): String = "int plus" }
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${y.me}, ${y.plus(1)}, name ${z.me}, ${z.plus(1)}"
    }
  }

  object Overloaded {
    implicit def int1(x: Int): Int1 = Int1(x)
    implicit def str1(x: Int): Str1 = Str1(x)
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${y.plus(1)}, name ${z.plus(1)}, ${z.plus("a")}"
    }
  }

  object Extensions {
    given lowExt: [A] => Ext[A] = ExtOf("low ext")
    object High {
      given intExt: Ext[Int] = ExtOf("int ext")
      object Ids {
        opaque type Id = Int
        val y: Ids.Id = 2
        val z: Id = 2
        val s = s"path ${y.ext}, ${y.exts(1)}, name ${z.ext}, ${z.exts(1)}, literal ${2.ext}"
      }
    }
  }

  object Prefix {
    given intExt: Ext[Int] = ExtOf("int ext")
    given listExt: Ext[List[Int]] = ExtOf("ints ext")
    object Ids {
      opaque type Id = Int
      opaque type Ids = List[Int]
      given lowExt: [A] => Ext[A] = ExtOf("low ext")
      val y: Ids.Id = 2
      val z: Id = 2
      val ys: List[Ids.Id] = List(2)
      val s = s"path ${y.ext}, name ${z.ext}, list ${ys.ext}"
    }
  }

  object Direct {
    extension (x: Int) def dir: String = "direct"
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${y.dir}, name ${z.dir}"
    }
  }

  object Applying {
    implicit def int1(x: Int): Int1 = Int1(x)
    object Ids {
      opaque type Id = Int
      val y: Ids.Id = 2
      val z: Id = 2
      val s = s"path ${y(1)}, name ${z(1)}"
    }
  }
}

@main def opaquepathmembers(): Unit = {
  println(s"Methods: ${Outer.Methods.Ids.s}")
  println(s"Classes: ${Outer.Classes.Ids.s}")
  println(s"Overloaded: ${Outer.Overloaded.Ids.s}")
  println(s"Extensions: ${Outer.Extensions.High.Ids.s}")
  println(s"Prefix: ${Outer.Prefix.Ids.s}")
  println(s"Direct: ${Outer.Direct.Ids.s}")
  println(s"Applying: ${Outer.Applying.Ids.s}")
}
