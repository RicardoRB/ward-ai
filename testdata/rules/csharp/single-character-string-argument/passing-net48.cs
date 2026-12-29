public class Legacy
{
    // .NET Framework has no char overload of these three.
    public bool Check(string text) => text.Contains("a") || text.StartsWith("b") || text.EndsWith("c");
}
