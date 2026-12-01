object longforcomprehensions {
  def some[A](a: A): Option[A] = Some(a)

  def tuple17[T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17](
      a: (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17)
  ): Option[Tuple17[T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17]] =
    for {
      t1 <- some(a._1)
      t2 <- some(a._2)
      t3 <- some(a._3)
      t4 <- some(a._4)
      t5 <- some(a._5)
      t6 <- some(a._6)
      t7 <- some(a._7)
      t8 <- some(a._8)
      t9 <- some(a._9)
      t10 <- some(a._10)
      t11 <- some(a._11)
      t12 <- some(a._12)
      t13 <- some(a._13)
      t14 <- some(a._14)
      t15 <- some(a._15)
      t16 <- some(a._16)
      t17 <- some(a._17)
    } yield Tuple17(t1, t2, t3, t4, t5, t6, t7, t8, t9, t10, t11, t12, t13, t14, t15, t16, t17)

  def tuple8[T1, T2, T3, T4, T5, T6, T7, T8](a: (T1, T2, T3, T4, T5, T6, T7, T8)) =
    for {
      t1 <- some(a._1)
      t2 <- some(a._2)
      t3 <- some(a._3)
      t4 <- some(a._4)
      t5 <- some(a._5)
      t6 <- some(a._6)
      t7 <- some(a._7)
      t8 <- some(a._8)
    } yield (t1, t2, t3, t4, t5, t6, t7, t8)

  def main(args: Array[String]): Unit = {
    println(tuple17((1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17)))
    println(tuple8(("a", 2, 3.0, 'd', 5L, true, 7, "h")))
  }
}
