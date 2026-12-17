using System.Reflection;
using System.Runtime.InteropServices;

[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("2.5")]
[assembly: AssemblyInformationalVersion("1.0.0-beta+build")]
[assembly: AssemblyTitle("not a version")]

[Guid("6f1f0c2e-3b0a-4d5e-9c11-0a1b2c3d4e5f")]
public interface IService
{
}

[Guid("{6F1F0C2E-3B0A-4D5E-9C11-0A1B2C3D4E5F}")]
public sealed class Braced
{
}

[Guid("6f1f0c2e3b0a4d5e9c110a1b2c3d4e5f")]
public sealed class Compact
{
}

// A wildcard is allowed by the compiler for the assembly version.
[assembly: AssemblyVersion("1.0.*")]

// An attribute of another namespace with the same name is not the one this reads.
namespace Other
{
    [Guid("whatever")]
    public sealed class NotInterop
    {
    }

    public sealed class GuidAttribute : System.Attribute
    {
        public GuidAttribute(string value) { }
    }
}
