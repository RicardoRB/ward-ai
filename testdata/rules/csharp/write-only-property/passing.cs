public class Settings
{
    private int level;

    public int Level
    {
        get { return level; }
        set { level = value; }
    }

    private int Hidden
    {
        set { level = value; }
    }

    public int Auto { get; set; }

    // public int Level { set { level = value; } }
    private string text = "public int Level { set { level = value; } }";
}
