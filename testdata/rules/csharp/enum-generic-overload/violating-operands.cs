using System;

public enum TStatus { On, Off }

public class Statuses
{
    public object All() => Enum.GetValues(typeof(TStatus));
}
