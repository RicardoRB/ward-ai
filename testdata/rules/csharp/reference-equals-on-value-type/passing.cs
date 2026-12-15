using System;

public struct Point
{
    public int X;
}

public class Same
{
    public static bool ReferenceEquals(int left, int right)
    {
        return left == right;
    }
}

public class Checks
{
    public bool Run(int number, Point point, object boxed, string text)
    {
        var a = object.ReferenceEquals(boxed, text);
        var b = object.ReferenceEquals(text, null);
        var c = Same.ReferenceEquals(number, 1);
        var d = object.ReferenceEquals(boxed, (object)point);
        return a || b || c || d;
    }
}
