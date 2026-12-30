using System;

public sealed class MarkerAttribute : Attribute
{
}

public abstract class BaseAttribute : Attribute
{
}

internal class HiddenAttribute : Attribute
{
}

public class Plain
{
}

// public class FakeAttribute : Attribute { }
public static class Text
{
    public const string Value = "public class FakeAttribute : Attribute { }";
}

public class FamilyAttribute : Attribute
{
}

public sealed class MemberAttribute : FamilyAttribute
{
}
