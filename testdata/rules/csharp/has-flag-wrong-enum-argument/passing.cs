using System;

[Flags]
public enum Color { Red = 1, Green = 2 }

[Flags]
public enum Shape { Round = 1, Square = 2 }

public class Worker
{
    public void Run(Color color, Shape shape, Other other)
    {
        var a = color.HasFlag(Color.Red);
        var b = shape.HasFlag(Shape.Square);
        var c = other.HasFlag(shape);
    }
}

public class Other
{
    public bool HasFlag(Shape shape) => true;
}
