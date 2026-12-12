public class Check
{
    public bool Run(object value, object other)
    {
        if (value is null) { return true; }
        // if (object.ReferenceEquals(value, null)) { return true; }
        var text = "object.ReferenceEquals(value, null)";
        return ReferenceEquals(value, other);
    }
}
