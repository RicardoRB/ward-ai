using System.IO;
using System.IO.Compression;

public class Unpacker
{
    public void Direct(ZipArchiveEntry entry)
    {
        entry.ExtractToFile(entry.FullName);
    }

    public void Joined(ZipArchiveEntry entry, string target)
    {
        string path = Path.Combine(target, entry.FullName);
        using var stream = File.Create(path);
    }

    public void Described(ZipArchiveEntry entry)
    {
        var info = new FileInfo(entry.FullName);
    }

    public void Opened(ZipArchiveEntry entry, string target)
    {
        using var stream = new FileStream(Path.Combine(target, entry.FullName), FileMode.Create);
    }

    public void Each(ZipArchive archive, string target)
    {
        foreach (ZipArchiveEntry item in archive.Entries)
        {
            var destination = target + "/" + item.FullName;
            item.ExtractToFile(destination, true);
        }
    }

    public void Rebuilt(ZipArchiveEntry entry, string target)
    {
        string first = Path.Combine(target, entry.FullName);
        string second = first;
        File.OpenWrite(second).Dispose();
    }
}
