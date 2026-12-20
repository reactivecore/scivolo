package selectedj;

import selected.Box;
import selected.Outer;

public class Maker {
  public final Outer.Item field = new Outer.Item();

  public Outer.Item item() { return new Outer.Item(); }

  public static Outer.Item made() { return new Outer.Item(); }

  public Box.Part.Piece piece(Box b) { return b.part().piece(); }

  public Outer.Held<String>.Inner inner(Outer.Held<String> h) { return h.inner(); }
}
