public class Check
{
    public bool Run(object value)
    {
        if (object.ReferenceEquals(value, null)) { return true; }
        return ReferenceEquals(null, value);
    }
}
