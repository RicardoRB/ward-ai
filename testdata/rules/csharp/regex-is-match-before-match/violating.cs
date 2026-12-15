using System.Text.RegularExpressions;

public class Parser
{
    private static readonly Regex Number = new Regex("[0-9]+");

    public string First(string input)
    {
        if (Regex.IsMatch(input, "[a-z]+"))
        {
            return Regex.Match(input, "[a-z]+").Value;
        }
        if (Number.IsMatch(input))
        {
            var match = Number.Match(input);
            return match.Value;
        }
        return null;
    }
}
