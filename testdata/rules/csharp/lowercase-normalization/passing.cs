public class Keys
{
    public string Normalize(string value)
    {
        var a = value.ToUpperInvariant();
        return a + value.ToLower();
    }

    // value.ToLowerInvariant();
    private string text = "value.ToLowerInvariant();";
}
