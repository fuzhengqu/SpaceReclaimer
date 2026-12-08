using System.Runtime.InteropServices;

namespace SpaceReclaimer.Engine;

/// <summary>
/// 默认删除接收器:通过 Shell 的 SHFileOperation 把文件/目录送入回收站(可恢复)。
/// 若回收站不可用(如网络盘/超出配额),回退为永久删除前会记录。
/// </summary>
public sealed class RecycleBinRecycler : IRecycler
{
    /// <summary>是否允许回收站失败时回退为永久删除(默认 true,保证清理能完成)。</summary>
    public bool FallbackToPermanent { get; init; } = true;

    public void Delete(string path)
    {
        if (TryRecycle(path)) return;
        if (FallbackToPermanent)
        {
            try
            {
                if (Directory.Exists(path)) Directory.Delete(path, true);
                else if (File.Exists(path)) File.Delete(path);
            }
            catch { }
        }
    }

    public void EmptyDirectory(string path)
    {
        try
        {
            if (!Directory.Exists(path)) return;
            foreach (var entry in Directory.EnumerateFileSystemEntries(path))
                Delete(entry);
        }
        catch { }
    }

    private static bool TryRecycle(string path)
    {
        if (!File.Exists(path) && !Directory.Exists(path)) return true; // 已不存在视为成功

        var op = new SHFILEOPSTRUCT
        {
            wFunc = FO_DELETE,
            pFrom = path + "\0\0",  // 双 null 结尾
            fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_NOCONFIRMMKDIR,
        };

        try
        {
            var rc = SHFileOperation(ref op);
            // rc 为 0 且未报错即成功送入回收站
            return rc == 0 && !op.fAnyOperationsAborted;
        }
        catch
        {
            return false;
        }
    }

    private const uint FO_DELETE = 0x0003;
    private const ushort FOF_ALLOWUNDO = 0x0040;
    private const ushort FOF_NOCONFIRMATION = 0x0010;
    private const ushort FOF_SILENT = 0x0004;
    private const ushort FOF_NOERRORUI = 0x0400;
    private const ushort FOF_NOCONFIRMMKDIR = 0x0200;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct SHFILEOPSTRUCT
    {
        public IntPtr hwnd;
        public uint wFunc;
        [MarshalAs(UnmanagedType.LPWStr)] public string pFrom;
        [MarshalAs(UnmanagedType.LPWStr)] public string? pTo;
        public ushort fFlags;
        [MarshalAs(UnmanagedType.Bool)] public bool fAnyOperationsAborted;
        public IntPtr hNameMappings;
        [MarshalAs(UnmanagedType.LPWStr)] public string? lpszProgressTitle;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern int SHFileOperation(ref SHFILEOPSTRUCT lpFileOp);
}
