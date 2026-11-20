import usql.dao.*
import usql.profiles.BasicProfile.*

@TableName("people")
case class Person(id: Int, @ColumnName("full_name") name: String, age: Option[Int]) derives SqlTabular

@main def usqlMain(): Unit = {
  val t = summon[SqlTabular[Person]]
  println(t.table)
  println(t.columns.map(_.id).mkString(","))
}
