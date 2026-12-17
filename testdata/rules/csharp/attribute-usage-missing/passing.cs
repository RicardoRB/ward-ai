using System;

[AttributeUsage(AttributeTargets.Class)]
public class ClassOnlyAttribute : Attribute
{
}

public abstract class BaseAttribute : Attribute
{
}

public class Plain
{
}

// public class MarkerAttribute : Attribute { }
public class Holder
{
    private string text = "public class MarkerAttribute : Attribute { }";
}
