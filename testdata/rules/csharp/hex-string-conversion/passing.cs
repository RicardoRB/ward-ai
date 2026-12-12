using System;

public class Hex
{
    public string Show(byte[] data)
    {
        var a = Convert.ToHexString(data);
        var b = BitConverter.ToString(data);
        return a + b.Replace("-", ":");
    }

    // return BitConverter.ToString(data).Replace("-", "");
    private string text = "BitConverter.ToString(data).Replace(\"-\", \"\")";
}
