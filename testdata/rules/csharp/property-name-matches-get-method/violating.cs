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
