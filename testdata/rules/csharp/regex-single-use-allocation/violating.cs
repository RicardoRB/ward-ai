using System.Text.RegularExpressions;

public class Matches
{
    public bool Check(string input)
    {
        var a = new Regex("a+").IsMatch(input);
        return new Regex("b+", RegexOptions.None).Count(input) > 0 || a;
    }
}
