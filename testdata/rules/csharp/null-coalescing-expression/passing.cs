public class Names
{
    public string Pick(string name, string fallback)
    {
        var a = name ?? fallback;
        var b = name != null ? fallback : "none";
        var c = fallback == null ? name : fallback.Trim();
        return a + b + c;
    }

    // var a = name == null ? fallback : name;
    private string text = "name == null ? fallback : name";
}
