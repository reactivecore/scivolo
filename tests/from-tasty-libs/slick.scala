import slick.jdbc.H2Profile.api.*
import scala.concurrent.Await
import scala.concurrent.ExecutionContext.Implicits.global
import scala.concurrent.duration.*

final case class Coffee(name: String, price: Double, sales: Int)

class Coffees(tag: Tag) extends Table[Coffee](tag, "COFFEES"):
  def name = column[String]("NAME", O.PrimaryKey)
  def price = column[Double]("PRICE")
  def sales = column[Int]("SALES")
  def * = (name, price, sales).mapTo[Coffee]

object SlickMain:
  val coffees = TableQuery[Coffees]

  def main(args: Array[String]): Unit =
    val db = Database.forURL("jdbc:h2:mem:eco;DB_CLOSE_DELAY=-1", driver = "org.h2.Driver")
    val action =
      for
        _ <- coffees.schema.create
        _ <- coffees ++= Seq(Coffee("Colombian", 7.99, 3), Coffee("French", 8.99, 0))
        cheap <- coffees.filter(_.price < 9.0).sortBy(_.name.desc).map(c => (c.name, c.sales)).result
      yield cheap
    println(Await.result(db.run(action.transactionally), 20.seconds))
    db.close()
