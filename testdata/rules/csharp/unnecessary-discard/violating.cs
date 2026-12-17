public class Shapes
{
    public string Name(object value)
    {
        switch (value)
        {
            case int _:
                return "number";
            case string _:
                return "text";
            default:
                return "other";
        }
    }

    public bool IsText(object value) => value is string _;

    public int Weight(object value) => value switch
    {
        long _ => 8,
        _ => 0,
    };
}
