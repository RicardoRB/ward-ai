public class Check
{
    public bool Run(object o)
    {
        if (o is { Name: { Length: 5 } })
        {
            return true;
        }

        return o is { Inner: { Deep: { Value: 1 } } };
    }
}
