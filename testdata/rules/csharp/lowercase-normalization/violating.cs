using System.Globalization;

public class Keys
{
    public string Normalize(string value)
    {
        var a = value.ToLowerInvariant();
        return value.ToLower(CultureInfo.InvariantCulture) + a;
    }
}
