public class Account
{
    public string Owner { get; set; }

    public string GetOwner() => Owner;

    protected int Balance { get; }
}

public class Document
{
    public string GetTitle() => "";
}

public class Report : Document
{
    public string Title { get; }
}

public class Kept
{
    [System.Obsolete]
    public string Title { get; } // stays

    public string GetTitle() => "";
}
