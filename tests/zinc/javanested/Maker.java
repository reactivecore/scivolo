package jn;

import jn.Outer.Item;

public class Maker extends Mid implements Outer.Named<Item> {
  public Item item() { return new Item(); }
  public In in() { return new In(); }
}
