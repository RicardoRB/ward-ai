using System.Text.RegularExpressions;

public class Matches
{
    private static readonly Regex Pattern = new Regex("a+");

    public bool Check(string input)
    {
        var a = Regex.IsMatch(input, "a+");
        return Pattern.IsMatch(input) || a;
    }

    // new Regex("a+").IsMatch(input);
    private string text = "new Regex(\"a+\").IsMatch(input);";
}
