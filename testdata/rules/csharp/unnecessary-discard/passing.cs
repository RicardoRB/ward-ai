public class Shapes
{
    public string Name(object value)
    {
        switch (value)
        {
            case int:
                return "number";
            case string text:
                return text;
            case null:
                return "none";
            default:
                return "other";
        }
    }

    public bool IsText(object value) => value is string;

    public bool Parse(string input) => int.TryParse(input, out _);

    public int Weight(object value) => value switch
    {
        long => 8,
        int count => count,
        _ => 0,
    };
}
