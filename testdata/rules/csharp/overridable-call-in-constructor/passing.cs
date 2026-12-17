public class Plain
{
    public Plain()
    {
        Helper();
        Other other = new Other();
        other.Run();
        System.Action later = () => Run();
    }

    private void Helper() { }

    public void Run() { }

    public virtual void Overridable() { }
}

public class Other
{
    public virtual void Run() { }
}

public sealed class Closed
{
    public Closed()
    {
        Go();
    }

    public virtual void Go() { }
}

public class Staged
{
    static Staged()
    {
        Setup();
    }

    public static void Setup() { }
}

public class Finishing : Plain
{
    public Finishing()
    {
        Fixed();
    }

    public sealed override void Overridable() { }

    private void Fixed() { }
}

public class UnknownBase : SomeLibrary.Widget
{
    public UnknownBase()
    {
        Render();
    }
}
