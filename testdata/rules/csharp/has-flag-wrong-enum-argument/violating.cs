using System;

[Flags]
public enum Color { Red = 1, Green = 2 }

[Flags]
public enum Shape { Round = 1, Square = 2 }

public class Worker
{
    public void Run(Color color, Shape shape, Color other)
    {
        var a = color.HasFlag(shape);
        var b = shape.HasFlag(other);
    }
}
