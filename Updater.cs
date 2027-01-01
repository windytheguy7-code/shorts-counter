using System;
using System.Collections;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Reflection;
using System.Security.Cryptography;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using Json = System.Collections.Generic.Dictionary<string, object>;

// Finds the newest GitHub release and, when the person asks, swaps this exe for it.
public static class Updater
{
    public const string Repo = "windytheguy7-code/shorts-counter";
    public static string LatestUrl = "https://api.github.com/repos/" + Repo + "/releases/latest";
    public static string DownloadPrefix = "https://github.com/" + Repo + "/releases/download/";
    public static string Exe = Assembly.GetExecutingAssembly().Location;
    public static Action Restart = () => { Process.Start(Exe); Application.Current.Shutdown(); };
    public static Version Current { get { return Assembly.GetExecutingAssembly().GetName().Version; } }
    static readonly HttpClient Http = MakeClient();
    static HttpClient MakeClient()
    {
        var h = new HttpClient { Timeout = TimeSpan.FromMinutes(2) };
        h.DefaultRequestHeaders.Add("User-Agent", "ShortsCounter");   // GitHub refuses requests without one
        return h;
    }

    public class Release { public Version Version; public string Url, Sha256; }

    // Returns null when this is already the newest version.
    public static async Task<Release> Check()
    {
        using (var res = await Http.GetAsync(LatestUrl))
        {
            if (res.StatusCode == System.Net.HttpStatusCode.NotFound) return null;   // nothing released yet
            res.EnsureSuccessStatusCode();
            var d = (Json)new JavaScriptSerializer().DeserializeObject(await res.Content.ReadAsStringAsync());
            Version v;
            if (!Version.TryParse(((string)d["tag_name"]).TrimStart('v') + ".0", out v) || v <= Current) return null;
            foreach (Json a in (IEnumerable)d["assets"])
                if ((string)a["name"] == "ShortsCounter.exe")
                    return new Release { Version = v, Url = (string)a["browser_download_url"], Sha256 = a.ContainsKey("digest") ? a["digest"] as string : null };
            return null;
        }
    }

    public static async Task Install(Release r)
    {
        if (!r.Url.StartsWith(DownloadPrefix, StringComparison.Ordinal) || r.Sha256 == null || !r.Sha256.StartsWith("sha256:"))
            throw new ApiException("The update couldn't be checked, so it wasn't installed.");
        byte[] data = await Http.GetByteArrayAsync(r.Url);
        string hash;
        using (var sha = SHA256.Create()) hash = string.Concat(sha.ComputeHash(data).Select(b => b.ToString("x2")));
        if (!hash.Equals(r.Sha256.Substring(7), StringComparison.OrdinalIgnoreCase))
            throw new ApiException("The update didn't download correctly, so it wasn't installed. Try again.");
        string fresh = Exe + ".new", old = Exe + "." + Guid.NewGuid().ToString("N").Substring(0, 8) + ".old";
        try
        {
            File.WriteAllBytes(fresh, data);
            File.Move(Exe, old);   // Windows lets a running exe be renamed, but not overwritten
            try { File.Move(fresh, Exe); }
            catch (Exception) { File.Move(old, Exe); throw; }
        }
        catch (UnauthorizedAccessException) { throw new ApiException("Windows won't let the app change its own folder. Move it somewhere like Documents and try again."); }
        catch (IOException) { throw new ApiException("The update couldn't be saved. Check your free disk space and try again."); }
        Restart();
    }

    public static void CleanUp()
    {
        try { foreach (var f in Directory.GetFiles(Path.GetDirectoryName(Exe), Path.GetFileName(Exe) + ".*.old")) try { File.Delete(f); } catch (Exception) { } }
        catch (Exception) { }
    }
}

public partial class App
{
    Updater.Release update;
    DateTime nextUpdateCheck = DateTime.MinValue;
    bool updating;

    void SetUpdateText(string text) { Get<Button>("Update").Content = text; }

    async Task CheckForUpdate(bool asked)
    {
        if (updating) return;
        updating = true; nextUpdateCheck = DateTime.Now.AddHours(6);
        if (asked) SetUpdateText("Checking");
        try
        {
            update = await Updater.Check();
            if (update != null) { Get<Button>("Update").Style = (Style)w.FindResource("NeonSmall"); SetUpdateText("Update to " + update.Version.ToString(3)); }
            else if (asked) SetUpdateText("You have the newest version");
        }
        catch (Exception) { if (asked) SetUpdateText("Couldn't check. Try again"); }
        updating = false;
    }

    async Task UpdateClicked()
    {
        if (update == null) { await CheckForUpdate(true); return; }
        if (updating || sending) return;
        if (draft.Trim() != "" && MessageBox.Show(w, "Updating restarts the app and discards your unsent reply. Update now?", "Shorts Counter", MessageBoxButton.OKCancel) != MessageBoxResult.OK) return;
        updating = true; SetUpdateText("Updating");
        string problem;
        try { await Updater.Install(update); return; }
        catch (ApiException x) { problem = x.Message; }
        catch (Exception) { problem = "The update couldn't be downloaded. Check your internet connection and try again."; }
        updating = false; SetUpdateText("Update to " + update.Version.ToString(3));
        MessageBox.Show(w, problem, "Shorts Counter");
    }
}
