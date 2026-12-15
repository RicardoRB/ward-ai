public class Base
{
    public virtual void Write(string text)
    {
    }

    public void Read(object value)
    {
    }

    public void Send(string text)
    {
    }

    public void Send(string text, int retries)
    {
    }

    public static void Log(string text)
    {
    }

    private void Hidden(string text)
    {
    }
}

public class Derived : Base
{
    public override void Write(string text)
    {
    }

    public void Read(string value)
    {
    }

    public void Send(object value, int retries, bool urgent)
    {
    }

    public void Log(object value)
    {
    }

    public void Hidden(object value)
    {
    }

    public void Other(object value)
    {
    }
}

public class Extra : Base
{
    public new void Send(string text)
    {
    }
}

public class Sorted : System.IComparable<Sorted>
{
    public int CompareTo(Sorted other) => 0;

    public int CompareTo(object other) => 0;
}

public class Generic<T>
{
    public void Put(T value)
    {
    }
}

public class Boxed : Generic<string>
{
    public void Put(object value)
    {
    }
}
