public sealed class Closed : Base
{
    private int count;

    protected override void Run() { }

    public void Open() { }
}

public class Open
{
    protected int count;
}

public class Base
{
    protected virtual void Run() { }
}

// protected int count;
public class Text
{
    private string text = "protected int count;";
}
