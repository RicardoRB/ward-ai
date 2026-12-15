using System;

public struct Point { public int X; }

public enum Mode { On, Off }

public class Checker
{
    public bool Same(int left, int right, Point p, Mode mode, object boxed)
    {
        var a = object.ReferenceEquals(left, right);
        var b = ReferenceEquals(p, boxed);
        var c = Object.ReferenceEquals(boxed, mode);
        var d = ReferenceEquals(3, boxed);
        return a && b && c && d;
    }
}
