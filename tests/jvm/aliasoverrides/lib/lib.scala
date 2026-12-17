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
}

package caps {
  trait Streams[S] {
    type BinaryStream
    type Pipe[A, B]
  }
  trait Fs2Streams[F[_]] extends Streams[Fs2Streams[F]] {
    override type BinaryStream = streamz.Stream[F, Byte]
    override type Pipe[A, B] = streamz.Pipe[F, A, B]
  }
  object Fs2Streams {
    def apply[F[_]]: Fs2Streams[F] = new Fs2Streams[F] {}
  }
}
