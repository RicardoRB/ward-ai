public class Names
{
    public string Of(int value)
    {
        switch (value)
        {
            case 1:
                return "one";
            case 2:
            case 3:
                return "few";
            default:
                return "many";
        }
    }

    public string Assign(int value)
    {
        string result;
        switch (value)
        {
            case 1:
                result = "one";
                break;
            case 2:
                result = "two";
                break;
            default:
                throw new System.ArgumentException();
        }

        return result;
    }
}
