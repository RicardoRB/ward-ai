public interface IShape
{
    void Select(int Option);
    int Next { get; }
}

public class Event { }

public abstract class Walker
{
    public virtual void Stop() { }
    public abstract int Error();
}
