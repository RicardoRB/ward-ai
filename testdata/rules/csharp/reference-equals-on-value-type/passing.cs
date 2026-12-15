using System;

public struct Point { public int X; }

public class Node { }

public class Checker
{
    public bool Same(string text, Node first, Node second, object boxed, int[] numbers, Point p)
    {
        var a = object.ReferenceEquals(first, second);
        var b = object.ReferenceEquals(text, boxed);
        var c = ReferenceEquals(numbers, boxed);
        var d = first.Equals(second);
        var e = p.Equals(p);
        var f = Other.ReferenceEquals(p, p);
        return a && b && c && d && e && f;
    }
}

public static class Other
{
    public static bool ReferenceEquals(Point a, Point b) => true;
}
