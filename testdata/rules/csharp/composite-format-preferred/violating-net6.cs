// CompositeFormat is new in .NET 8, so a project that targets .NET 6 has nothing to cache with.
public sealed class Messages
{
    private static readonly string Template = "Hello {0}";

    public string Greeting(string name) => string.Format(Template, name);
}
