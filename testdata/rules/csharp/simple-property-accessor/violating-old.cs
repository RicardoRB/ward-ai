class Box
{
    public int Width
    {
        get { return field; }
        set { field = value; }
    }

    public string Label
    {
        get => field;
        set => field = value;
    }

    public int Height
    {
        get { return field; }
        init => field = value;
    }

    public int Depth
    {
        get;
        set { field = value > 0 ? value : throw new System.ArgumentException(); }
    }

    public int Weight
    {
        get { return field; }
        private set;
    }
}
