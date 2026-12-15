public class Base
{
    public void Write(string text)
    {
    }

    public void Copy(int count, string text)
    {
    }
}

public class Derived : Base
{
    public void Write(object value)
    {
    }

    public void Copy(int count, object text)
    {
    }
}
