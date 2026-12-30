using System.Collections.Generic;

public abstract class Envelope
{
    public abstract List<string> Lines { get; set; }

    public virtual IList<string> Authors { get; set; }
}
