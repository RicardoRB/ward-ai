public class Account
{
    public string Owner { get; set; }

    public string Fetch() => Owner;

    private string Secret { get; }

    private string GetSecret() => Secret;

    public string Type { get; }

    public string Name { get; }

    private string GetName() => Name;
}

internal class Hidden
{
    public string Owner { get; }

    public string GetOwner() => Owner;
}

public class Strange : Vendor.Base
{
    public string Owner { get; }
}

public class Migrated
{
    public string Title { get; }

    [System.Obsolete("Use Title")]
    public string GetTitle() => Title;
}
