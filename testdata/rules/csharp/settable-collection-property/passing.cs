using System.Collections.Generic;

public interface ITagged
{
    List<string> Tags { get; set; }
}

public interface INamed : ITagged
{
    ICollection<string> Names { get; set; }
}

public class Order : Envelope, INamed
{
    // An override keeps the setter of its base.
    public override List<string> Lines { get; set; }

    public sealed override IList<string> Authors { get; set; }

    // The interfaces declare these setters.
    public List<string> Tags { get; set; }

    public ICollection<string> Names { get; set; }

    public List<string> Other { get; private set; }

    public List<string> Frozen { get; init; }

    public List<string> Read { get; }

    private List<string> hidden { get; set; }

    public IEnumerable<string> Items { get; set; }

    public string Name { get; set; }

    // public List<string> Lines { get; set; }
    private string text = "public List<string> Lines { get; set; }";
}

// The base is not shown: it may be an interface that declares the setter.
public class External : Outside.IEnvelope
{
    public List<string> Headers { get; set; }
}

public class Ring
{
    public Stack<int> Frames { get; set; }

    public Collection<string> Bag { get; set; }
}

public class Stack<T>
{
}

public class Collection<T>
{
}

internal class Hidden
{
    public List<string> Lines { get; set; }
}
