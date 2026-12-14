using System;

public class Calendar
{
    public int this[DateTime day] => 1;

    public int this[int row, Guid column] => 1;
}
