public class Checks
{
    public bool Run(string value)
    {
        return value is object;
    }
}
