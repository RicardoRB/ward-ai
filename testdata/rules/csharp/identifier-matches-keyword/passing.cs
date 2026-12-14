public interface IShape
{
    void Choose(int level);
    int Following { get; }
}

public class Occurrence { }

internal class Event { }

public abstract class Walker
{
    public virtual void Halt() { }
    public void Stop(int Option) { }
    public override string ToString() => "Walker";
    private virtual int Error() => 1;
}
