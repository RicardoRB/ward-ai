using System.Reflection;
using System.Runtime.InteropServices;

[assembly: AssemblyVersion("1.0.x")]
[assembly: AssemblyFileVersion("1.2.3.4.5")]
[assembly: System.Reflection.AssemblyVersionAttribute("one.two")]

[Guid("not-a-guid")]
public interface IService
{
}

[GuidAttribute("6f1f0c2e-3b0a-4d5e-9c11-0a1b2c3d4e5")]
public sealed class Component
{
}
