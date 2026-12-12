using System;

public class Hex
{
    public string Show(byte[] data)
    {
        return BitConverter.ToString(data).Replace("-", "");
    }
}
