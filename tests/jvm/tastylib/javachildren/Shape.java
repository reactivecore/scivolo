package jsrc;

public sealed interface Shape permits Shape.Circle, Shape.Square, Shape.Tri {
    final class Circle implements Shape {}
    final class Square implements Shape {}
    final class Tri implements Shape {}
}
