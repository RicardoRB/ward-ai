public class Types
{
    public bool Check(object value)
    {
        if (!(value is string))
        {
            return false;
        }

        return !(value is null);
    }
}
