public struct Complete
{
    public override bool Equals(object obj) => true;

    public override int GetHashCode() => 1;

    public static bool operator ==(Complete left, Complete right) => true;

    public static bool operator !=(Complete left, Complete right) => false;
}

public struct NoEquals
{
    public int Value;
}

public class Reference
{
    public override bool Equals(object obj) => true;

    public override int GetHashCode() => 1;
}

internal struct Hidden
{
    public override bool Equals(object obj) => true;
}

public partial struct Split
{
    public override bool Equals(object obj) => true;
}

public struct Typed
{
    public bool Equals(Typed other) => true;
}
