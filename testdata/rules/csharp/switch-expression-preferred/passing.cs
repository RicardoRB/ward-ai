public class Names
{
    public string NoDefault(int value)
    {
        switch (value)
        {
            case 1:
                return "one";
            case 2:
                return "two";
        }

        return "many";
    }

    public string Mixed(int value)
    {
        string result = "";
        switch (value)
        {
            case 1:
                return "one";
            case 2:
                result = "two";
                break;
            default:
                return "many";
        }

        return result;
    }

    public void Statements(int value)
    {
        switch (value)
        {
            case 1:
                Log("one");
                return;
            case 2:
                Log("two");
                return;
            default:
                Log("many");
                return;
        }
    }

    public string Different(int value)
    {
        string a;
        string b;
        switch (value)
        {
            case 1:
                a = "x";
                break;
            case 2:
                b = "y";
                break;
            default:
                a = "z";
                break;
        }

        return "";
    }

    public string Small(int value)
    {
        switch (value)
        {
            case 1:
                return "one";
            default:
                return "many";
        }
    }

    public string Work(int value)
    {
        switch (value)
        {
            case 1:
                Log("one");
                return "one";
            case 2:
                return "two";
            default:
                return "many";
        }
    }

    private void Log(string text)
    {
    }
}
