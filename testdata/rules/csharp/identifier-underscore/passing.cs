using Xunit;
using NUnit.Framework;

public class GoodClass
{
    public void DoWork(int localValue)
    {
    }

    public int TotalCount { get; set; }
}

internal class AddFlows_After
{
    public void Do_Work()
    {
    }
}

internal enum Hidden_Stage
{
    Stage0_Draft,
}

public class Container
{
    private void do_work()
    {
    }

    private class Private_Part
    {
        public void inner_work()
        {
        }

        public enum Deep_Stage
        {
            Stage0_Draft,
        }
    }

    internal int Total_Count { get; set; }
}

internal interface IHidden
{
    void Do_It();
}

public interface IPartial
{
    private void Helper_Work()
    {
    }

    internal void Other_Work()
    {
    }
}

public class Tests
{
    [Fact]
    public void Adds_two_numbers()
    {
    }

    [Theory, InlineData(1)]
    public void Keeps_order(int value)
    {
    }

    [TestCase(1)]
    public void Counts_once(int value)
    {
    }

    [Microsoft.VisualStudio.TestTools.UnitTesting.TestMethod]
    public void Returns_nothing()
    {
    }
}
