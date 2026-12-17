package object streamz {
  type Pipe[F[_], -I, +O] = Stream[F, I] => Stream[F, O]
}

package streamz {
  final class Stream[+F[_], +O](val items: List[O]) {
    def map[O2](f: O => O2): Stream[F, O2] = new Stream(items.map(f))
  }
  object Pipe {
    def id[F[_], O]: Pipe[F, O, O] = s => s
  }
  trait Holder {
    type Pipe[A, B]
    def pipe: Pipe[Int, Int]
  }
}

package streamz.more {
  def twice: streamz.Pipe[List, Int, Int] = _.map(_ * 2)
  type Rate = Int
}

package object streamz2 extends streamz.Holder {
  type Pipe[A, B] = A => B
  def pipe: Pipe[Int, Int] = _ + 1
}

package streamz2 {
  object Pipe { def name = "Pipe object" }
}
