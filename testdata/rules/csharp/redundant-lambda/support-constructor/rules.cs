using System;

public class Step
{
    public Step(Func<int, int> apply)
    {
    }
}

public class Choice
{
    public Choice(Func<int, int> apply)
    {
    }

    public Choice(Func<string, int> read)
    {
    }
}
