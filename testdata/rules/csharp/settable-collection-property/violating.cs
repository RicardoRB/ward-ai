using System.Collections.Generic;

public class Order
{
    public List<string> Lines { get; set; }

    public Dictionary<string, int> Counts { get; set; }
}
