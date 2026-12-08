using System.Text;
using System.Web;
using SpaceReclaimer.Rules;

namespace SpaceReclaimer.Engine;

/// <summary>
/// 详细操作日志导出:逐文件 CSV + 人类可读 HTML 报告。
/// 供用户核对「究竟删了什么」,并作为回收站恢复的索引。
/// </summary>
public static class SessionReporter
{
    public static void WriteCsv(SessionResult session, string path)
    {
        var sb = new StringBuilder();
        sb.AppendLine("时间,规则ID,规则名,动作,路径,字节,备注");
        foreach (var r in session.Log)
        {
            sb.Append(Escape(r.Timestamp.ToString("yyyy-MM-dd HH:mm:ss"))).Append(',')
              .Append(Escape(r.RuleId)).Append(',')
              .Append(Escape(r.RuleName)).Append(',')
              .Append(Escape(r.Action)).Append(',')
              .Append(Escape(r.Path)).Append(',')
              .Append(r.SizeBytes).Append(',')
              .Append(Escape(r.Detail ?? string.Empty)).AppendLine();
        }
        File.WriteAllText(path, sb.ToString(), new UTF8Encoding(true));
    }

    public static void WriteHtml(SessionResult session, string path, ScanScope scope, bool cleaned)
    {
        var sb = new StringBuilder();
        sb.AppendLine("<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\">");
        sb.AppendLine("<title>SpaceReclaimer 清理报告</title>");
        sb.AppendLine("<style>body{font-family:'Segoe UI',system-ui,sans-serif;margin:24px;color:#1b1b1f}");
        sb.AppendLine("h1{font-size:20px}table{border-collapse:collapse;width:100%;font-size:13px}");
        sb.AppendLine("th,td{border:1px solid #ddd;padding:6px 8px;text-align:left}");
        sb.AppendLine("th{background:#f3f3f5}.skip{color:#a15c00}.err{color:#c00}.sum{font-size:14px;margin:12px 0}</style></head><body>");
        sb.AppendLine($"<h1>SpaceReclaimer 清理报告</h1>");
        sb.AppendLine($"<div class=\"sum\">范围: {(scope == ScanScope.Machine ? "整机" : "仅当前用户")} · " +
                      $"模式: {(cleaned ? "清理" : "扫描")} · 生成时间: {DateTimeOffset.Now:yyyy-MM-dd HH:mm:ss}</div>");
        sb.AppendLine($"<div class=\"sum\">总发现: {Human(session.TotalFoundBytes)} · " +
                      $"总清理: {Human(session.TotalCleanedBytes)} · 规则数: {session.Rules.Count}</div>");

        sb.AppendLine("<table><thead><tr><th>规则</th><th>发现</th><th>清理</th><th>条数</th><th>跳过(护栏)</th><th>状态</th></tr></thead><tbody>");
        foreach (var r in session.Rules.OrderByDescending(x => x.FoundBytes))
        {
            sb.AppendLine("<tr>");
            sb.AppendLine($"<td>{HttpUtility.HtmlEncode(r.RuleName)}<br><span style=\"color:#888;font-size:11px\">{HttpUtility.HtmlEncode(r.RuleId)}</span></td>");
            sb.AppendLine($"<td>{Human(r.FoundBytes)}</td><td>{Human(r.CleanedBytes)}</td>");
            sb.AppendLine($"<td>{r.FoundItems}</td><td>{r.SkippedItems}</td>");
            sb.AppendLine($"<td class=\"{(r.Succeeded ? "" : "err")}\">{(r.Succeeded ? "成功" : "出错")}{(r.Error is null ? "" : "<br>" + HttpUtility.HtmlEncode(r.Error))}</td>");
            sb.AppendLine("</tr>");
        }
        sb.AppendLine("</tbody></table>");

        sb.AppendLine("<h1>逐条明细</h1><table><thead><tr><th>时间</th><th>动作</th><th>路径</th><th>字节</th><th>备注</th></tr></thead><tbody>");
        foreach (var r in session.Log.Take(20000))
        {
            var cls = r.Action switch { "Skip" => "skip", "Error" => "err", _ => "" };
            sb.AppendLine($"<tr class=\"{cls}\"><td>{r.Timestamp:HH:mm:ss}</td><td>{HttpUtility.HtmlEncode(r.Action)}</td>" +
                          $"<td>{HttpUtility.HtmlEncode(r.Path)}</td><td>{r.SizeBytes}</td>" +
                          $"<td>{HttpUtility.HtmlEncode(r.Detail ?? string.Empty)}</td></tr>");
        }
        sb.AppendLine("</tbody></table></body></html>");

        File.WriteAllText(path, sb.ToString(), new UTF8Encoding(false));
    }

    public static string Human(long bytes)
    {
        string[] u = { "B", "KB", "MB", "GB", "TB" };
        double v = bytes; int i = 0;
        while (v >= 1024 && i < u.Length - 1) { v /= 1024; i++; }
        return $"{v:0.##} {u[i]}";
    }

    /// <summary>生成 Markdown 摘要（供界面「导出报告」用）。</summary>
    public static string ToMarkdown(SessionResult session)
    {
        var sb = new StringBuilder();
        sb.AppendLine("# SpaceReclaimer 清理报告");
        sb.AppendLine();
        sb.AppendLine($"- 生成时间：{DateTimeOffset.Now:yyyy-MM-dd HH:mm:ss}");
        sb.AppendLine($"- 总发现：{Human(session.TotalFoundBytes)}");
        sb.AppendLine($"- 总清理：{Human(session.TotalCleanedBytes)}");
        sb.AppendLine($"- 规则数：{session.Rules.Count}");
        sb.AppendLine($"- 是否取消：{(session.Cancelled ? "是" : "否")}");
        sb.AppendLine();
        sb.AppendLine("| 规则 | 发现 | 清理 | 条数 | 跳过(护栏) | 状态 |");
        sb.AppendLine("| --- | ---: | ---: | ---: | ---: | --- |");
        foreach (var r in session.Rules.OrderByDescending(x => x.FoundBytes))
        {
            var status = r.Succeeded ? "成功" : "出错";
            var err = r.Error is null ? string.Empty : " " + r.Error.Replace("|", "\\|").Replace("\n", " ");
            sb.AppendLine($"| {r.RuleName.Replace("|", "\\|")} (`{r.RuleId}`) | {Human(r.FoundBytes)} | " +
                          $"{Human(r.CleanedBytes)} | {r.FoundItems} | {r.SkippedItems} | {status}{err} |");
        }
        return sb.ToString();
    }

    private static string Escape(string s) =>
        s.Contains(',') || s.Contains('"') || s.Contains('\n')
            ? "\"" + s.Replace("\"", "\"\"") + "\"" : s;
}
