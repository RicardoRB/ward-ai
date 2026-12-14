using System;

public sealed class NamedAttribute : Attribute
{
    public NamedAttribute(string name, int level)
    {
    }

    public string Name { get; }

    public int Level => 1;
}

public sealed class DerivedAttribute : NamedAttribute
{
    public DerivedAttribute(string name) : base(name, 0)
    {
    }
}

internal sealed class HiddenAttribute : Attribute
{
    public HiddenAttribute(string value)
    {
    }
}

public sealed class OtherAttribute : Attribute
{
    internal OtherAttribute(string value)
    {
    }

    public OtherAttribute()
    {
    }
}

public sealed class Plain
{
    public Plain(string value)
    {
    }
}
