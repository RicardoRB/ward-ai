using System.Globalization;

public class Names
{
    public string Fold(string value)
    {
        var a = value.ToUpperInvariant();
        var b = value.ToLower(CultureInfo.InvariantCulture);
        return a + b;
    }

    // value.ToLower();
    private string text = "value.ToLower();";
}
