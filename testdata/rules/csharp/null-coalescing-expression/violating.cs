public class Names
{
    public string Pick(string name, string fallback)
    {
        var a = name == null ? fallback : name;
        var b = name != null ? name : "none";
        return a + b;
    }
}
