public class Types
{
    public bool Check(object value, bool flag)
    {
        if (value is not string)
        {
            return false;
        }

        if (!flag)
        {
            return false;
        }

        return !(flag && value is null);
    }

    // return !(value is string);
    private string text = "!(value is string)";
}
