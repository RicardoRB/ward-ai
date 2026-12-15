using System;

public struct Point
{
    public int X;
}

public enum Color
{
    Red
}

public class Checks
{
    public bool Run(int number, Point point, Color color, object boxed)
    {
        var a = object.ReferenceEquals(number, 5);
        var b = Object.ReferenceEquals(point, point);
        var c = object.ReferenceEquals(boxed, color);
        return a || b || c;
    }
}
