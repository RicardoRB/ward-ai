using System;

public sealed class LabelAttribute : Attribute
{
    public LabelAttribute(string text, int level)
    {
    }

    public string Text { get; }
}

public sealed class WriteOnlyAttribute : System.Attribute
{
    public WriteOnlyAttribute(string name)
    {
    }

    public string Name { set { } }
}
