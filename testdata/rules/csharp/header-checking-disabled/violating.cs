using System.Web.Configuration;

public class Setup
{
    public void Run(HttpRuntimeSection section)
    {
        section.EnableHeaderChecking = false;
        new HttpRuntimeSection().EnableHeaderChecking = false;
    }
}
