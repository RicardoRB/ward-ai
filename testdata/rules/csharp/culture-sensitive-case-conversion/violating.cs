public class Names
{
    public string Fold(string value)
    {
        var upper = value.ToUpper();
        return value.ToLower() + upper;
    }
}
