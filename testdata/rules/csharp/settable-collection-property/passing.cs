using System.Collections.Generic;

public class Order
{
    public List<string> Lines { get; }

    public List<string> Other { get; private set; }

    private List<string> hidden { get; set; }

    public IEnumerable<string> Items { get; set; }

    public string Name { get; set; }

    // public List<string> Lines { get; set; }
    private string text = "public List<string> Lines { get; set; }";
}
