public class Check
{
    public bool Run(object o)
    {
        if (o is { Name.Length: 5 })
        {
            return true;
        }

        if (o is { Name: { Length: 5, Empty: false } })
        {
            return true;
        }

        if (o is { Name: string { Length: 5 } })
        {
            return true;
        }

        if (o is { Name: { Length: 5 } named })
        {
            return true;
        }

        return o is { Name: "a" };
    }
}
