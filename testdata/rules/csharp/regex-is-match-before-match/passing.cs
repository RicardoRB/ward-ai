using System;
using System.Text.RegularExpressions;

public class Parser
{
    private static readonly Regex Number = new Regex("[0-9]+");
    private static readonly Regex Word = new Regex("[a-z]+");

    private string Next() => "x";

    public string First(string input, string other)
    {
        var match = Number.Match(input);
        if (match.Success)
        {
            return match.Value;
        }
        if (Number.IsMatch(input))
        {
            return Number.Match(other).Value;
        }
        if (Number.IsMatch(input))
        {
            return Word.Match(input).Value;
        }
        if (Number.IsMatch(Next()))
        {
            return Number.Match(Next()).Value;
        }
        if (Regex.IsMatch(input, "[a-z]+"))
        {
            return Regex.Match(input, "[0-9]+").Value;
        }
        if (Number.IsMatch(input))
        {
            Func<string> later = () => Number.Match(input).Value;
            return later();
        }
        if (Number.IsMatch(input)) { return "yes"; } else { return Number.Match(input).Value; }
    }
}
