class Fine
{
    private int size;

    public int Auto { get; set; }
    public int Checked
    {
        get { return field > 0 ? field : 1; }
        set { field = value > 0 ? value : 1; }
    }
    public int Backing
    {
        get { return size; }
        set { size = value; }
    }
    public string Trimmed
    {
        get => field ?? "";
        set => field = value?.Trim();
    }
    public int Logged
    {
        get { return field + 1; }
        set { field = value; Notify(); }
    }
    public int Copy
    {
        get { return Value(field); }
        set { field = Value(value); }
    }
    public int Calc => size * 2;
    void Notify() { }
    int Value(int v) => v;
}
