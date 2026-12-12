public class Row
{
    private int[] cells;

    public int this[int i] => cells[i];

    public int this[string key]
    {
        get { return cells[0]; }
        set { cells[0] = value; }
    }

    public int Plain
    {
        get { return cells[0]; }
    }

    // public int this[int i] { get { return cells[i]; } }
    private string text = "public int this[int i] { get { return cells[i]; } }";
}
