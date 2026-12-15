using System;

namespace Shop;

internal sealed class Sealed
{
}

internal abstract class Shape
{
}

internal static class Helpers
{
}

internal partial class Split
{
}

public class Visible
{
}

internal class Parent
{
}

internal sealed class Child : Parent
{
    private sealed class Part
    {
    }
}

internal class Hook
{
    protected virtual void Run()
    {
    }
}

internal class Tagged
{
    [Obsolete]
    public void Old()
    {
    }
}

public class Outer
{
    protected class Inner
    {
    }
}
