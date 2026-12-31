using System.Collections.Generic;

public class Config
{
    public IReadOnlyList<string> Names { get; set; }

    private int[] hidden { get; }

    public string[] Method() { return null; }

    // public string[] Names { get; set; }
    private string text = "public string[] Names { get; set; }";
}

internal class Closed
{
    public int[] Values { get; }
}

public class TagsAttribute : System.Attribute
{
    public string[] Tags { get; set; }
}

public sealed class MoreTagsAttribute : TagsAttribute
{
    public int[] Numbers { get; set; }
}
