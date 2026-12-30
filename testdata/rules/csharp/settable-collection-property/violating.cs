using System.Collections.Generic;
using System.Collections.ObjectModel;

public interface IReadable
{
    List<string> Tags { get; }
}

public abstract class Document
{
    public virtual List<string> Authors { get; set; }
}

public class Order : Document, IReadable
{
    public List<string> Lines { get; set; }

    public Dictionary<string, int> Counts { get; set; }

    // The interface only reads it, so the class can drop its setter.
    public List<string> Tags { get; set; }

    protected ObservableCollection<int> Totals { get; set; }
}

public interface ICart
{
    public IList<string> Items { get; set; }
}
