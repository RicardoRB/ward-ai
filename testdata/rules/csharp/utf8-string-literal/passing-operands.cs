using System;
using System.Linq.Expressions;
using System.Text;

public class Trees
{
    public Expression<Func<byte[]>> Make() => () => Encoding.UTF8.GetBytes("abc");

    public byte[] Half() => Encoding.UTF8.GetBytes("\uD800");
}
