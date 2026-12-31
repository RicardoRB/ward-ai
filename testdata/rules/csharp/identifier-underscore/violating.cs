public class Bad_Class
{
    public void do_work()
    {
    }

    public int Total_Count { get; set; }
}

public enum Stage
{
    Stage0_Draft,
    Stage0_Published,
}

public class Holder
{
    protected class Guarded_Part
    {
        public void inner_work()
        {
        }
    }
}

public interface IWorker
{
    void Do_It();
}

public class Host
{
    public interface INested
    {
        int Total_Count { get; }
    }
}

public class NotTests
{
    [Fact]
    public void Unknown_Framework() // stays
    {
    }

    [Obsolete]
    public void Old_Name() // stays
    {
    }
}
