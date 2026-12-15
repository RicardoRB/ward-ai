using System;

public class Full : IComparable<Full>
{
    public int CompareTo(Full other) => 0;

    public static bool operator <(Full a, Full b) => true;
    public static bool operator >(Full a, Full b) => false;
    public static bool operator <=(Full a, Full b) => true;
    public static bool operator >=(Full a, Full b) => false;
}

public abstract class Template : IComparable
{
    public abstract int CompareTo(object other);
}

internal class Hidden : IComparable
{
    public int CompareTo(object other) => 0;
}

public class Plain { }

public class Child : Full { }

public class Derived : Exception, IComparable
{
    public int CompareTo(object other) => 0;
}
