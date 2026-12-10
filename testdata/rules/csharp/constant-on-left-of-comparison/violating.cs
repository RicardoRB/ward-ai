public class Names
{
    public bool Check(int value, string name)
    {
        return 5 < value && "a" == name;
    }

    public bool Zero(int value)
    {
        if (0 == value)
        {
            return true;
        }
        return 1 < value;
    }
}
