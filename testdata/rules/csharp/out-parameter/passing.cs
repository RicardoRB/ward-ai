public class Parser
{
    private bool TryHidden(string text, out int value)
    {
        value = 0;
        return true;
    }

    public int Read(string text)
    {
        bool Local(out int number)
        {
            number = 1;
            return true;
        }

        return Local(out var result) ? result : 0;
    }

    public int Ref(ref int value) => value;

    // public bool Commented(out int value)
    private string note = "public bool Quoted(out int value)";
}

internal class Closed
{
    public bool TryRead(out int value)
    {
        value = 0;
        return true;
    }
}

public class Outer
{
    private class Hidden
    {
        public bool TryRead(out int value)
        {
            value = 0;
            return true;
        }
    }
}

public class TryPattern
{
    public bool TryRead(string text, out int value)
    {
        value = 0;
        return true;
    }
}

public class Derived : Base
{
    public override void Fill(out int value)
    {
        value = 0;
    }

    public void Bind(out string name)
    {
        name = "";
    }
}
