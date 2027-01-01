using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using Path = System.Windows.Shapes.Path;
using System.Windows.Threading;
using System.Xml.Linq;
using IOPath = System.IO.Path;

public class Short
{
    public string Id { get; set; }
    public string Title { get; set; }
    public DateTime Published { get; set; }
    public long Views { get; set; }
    public long? Likes { get; set; }
    public long? Comments { get; set; }   // null = not known
}

// Shorts and full-length videos are kept as two separate sets, each with its own totals and skyline.
public class VideoSet
{
    public string Unit, Prefix, File, Link, Light, Glow, Empty;
    public List<Short> Items = new List<Short>();
    public bool Loaded, Lit;     // Loaded = YouTube has answered for this channel
    public string Lead = "";     // what most titles start with
}

public class ApiException : Exception { public readonly int Code; public ApiException(string m, int code = 0) : base(m) { Code = code; } }

public static partial class Data
{
    // YouTube keeps hidden playlists per kind: "UUSH" (Shorts) or "UULF" (full-length videos) + the channel id without "UC".
    static string Playlist(VideoSet v) { return v.Prefix + ChannelId.Substring(2); }
    public static string FeedUrl = "https://www.youtube.com/feeds/videos.xml?playlist_id=";
    public const int FeedLimit = 15;
    public static string Dir = IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ShortsCounter");
    static string KeyFile { get { return IOPath.Combine(Dir, "key.bin"); } }
    static string CacheFile(VideoSet v) { return IOPath.Combine(Dir, v.File); }
    public static string ApiUrl = "https://www.googleapis.com/youtube/v3/";
    static readonly HttpClient Http = new HttpClient { Timeout = TimeSpan.FromSeconds(20) };

    public static string LoadKey()
    {
        try { return Encoding.UTF8.GetString(ProtectedData.Unprotect(File.ReadAllBytes(KeyFile), null, DataProtectionScope.CurrentUser)); }
        catch (Exception) { return null; }
    }
    public static void SaveKey(string key)
    {
        Directory.CreateDirectory(Dir);
        if (key == null) File.Delete(KeyFile);
        else File.WriteAllBytes(KeyFile, ProtectedData.Protect(Encoding.UTF8.GetBytes(key), null, DataProtectionScope.CurrentUser));
    }
    public static List<Short> LoadCache(VideoSet v)
    {
        try { return new JavaScriptSerializer().Deserialize<List<Short>>(File.ReadAllText(CacheFile(v))) ?? new List<Short>(); }
        catch (Exception) { return new List<Short>(); }
    }
    public static void SaveCache(VideoSet v)
    {
        try { Directory.CreateDirectory(Dir); File.WriteAllText(CacheFile(v), new JavaScriptSerializer().Serialize(v.Items)); }
        catch (IOException) { }
    }

    public static void ClearCache(VideoSet v) { try { File.Delete(CacheFile(v)); } catch (IOException) { } }

    public static async Task<List<Short>> FromFeed(VideoSet v)
    {
        using (var res = await Http.GetAsync(FeedUrl + Playlist(v)))
        {
            if (res.StatusCode == HttpStatusCode.NotFound) return new List<Short>();   // the channel has none of these
            res.EnsureSuccessStatusCode();
            return ParseFeed(await res.Content.ReadAsStringAsync());
        }
    }
    public static List<Short> ParseFeed(string xml)
    {
        XNamespace a = "http://www.w3.org/2005/Atom", yt = "http://www.youtube.com/xml/schemas/2015", m = "http://search.yahoo.com/mrss/";
        return XDocument.Parse(xml).Root.Elements(a + "entry").Select(e =>
        {
            var stats = e.Descendants(m + "statistics").FirstOrDefault();
            var stars = e.Descendants(m + "starRating").FirstOrDefault();
            return new Short
            {
                Id = (string)e.Element(yt + "videoId"),
                Title = (string)e.Element(a + "title"),
                Published = ((DateTimeOffset)e.Element(a + "published")).UtcDateTime,
                Views = stats == null ? 0 : (long)stats.Attribute("views"),
                Likes = stars == null ? (long?)null : (long)stars.Attribute("count")
            };
        }).ToList();
    }
    // The feed lists only the newest 15 and has no comments, so keep what was already known.
    public static List<Short> Merge(List<Short> feed, List<Short> old)
    {
        foreach (var s in feed)
        {
            var o = old.FirstOrDefault(x => x.Id == s.Id);
            if (o != null) { s.Comments = o.Comments; s.Views = Math.Max(s.Views, o.Views); if (s.Likes == null) s.Likes = o.Likes; }
        }
        if (feed.Count < FeedLimit) return feed;
        return feed.Concat(old.Where(o => feed.All(s => s.Id != o.Id))).ToList();
    }

    static async Task<Dictionary<string, object>> Api(string path, string key)
    {
        var req = new HttpRequestMessage(HttpMethod.Get, ApiUrl + path);
        req.Headers.Add("X-Goog-Api-Key", key);
        using (var res = await Http.SendAsync(req))
        {
            var body = await res.Content.ReadAsStringAsync();
            if (!res.IsSuccessStatusCode) throw new ApiException(ErrorText(body, (int)res.StatusCode), (int)res.StatusCode);
            return (Dictionary<string, object>)new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(body);
        }
    }
    static string ErrorText(string body, int code)
    {
        try
        {
            var d = (Dictionary<string, object>)new JavaScriptSerializer().DeserializeObject(body);
            return System.Text.RegularExpressions.Regex.Replace((string)((Dictionary<string, object>)d["error"])["message"], "<[^>]+>", "");
        }
        catch (Exception) { return "YouTube returned error " + code + "."; }
    }
    public static async Task<List<Short>> FromApi(VideoSet v, string key)
    {
        var ids = new List<string>(); string page = null;
        do
        {
            Dictionary<string, object> d;
            try { d = await Api("playlistItems?part=contentDetails&maxResults=50&playlistId=" + Playlist(v) + (page == null ? "" : "&pageToken=" + page), key); }
            catch (ApiException x) { if (x.Code == 404) return new List<Short>(); throw; }   // the channel has no Shorts
            foreach (Dictionary<string, object> i in (IEnumerable)d["items"])
                ids.Add((string)((Dictionary<string, object>)i["contentDetails"])["videoId"]);
            page = d.ContainsKey("nextPageToken") ? (string)d["nextPageToken"] : null;
        } while (page != null);
        var all = new List<Short>();
        for (int n = 0; n < ids.Count; n += 50)
            all.AddRange(ParseVideos(await Api("videos?part=snippet,statistics&id=" + string.Join(",", ids.Skip(n).Take(50)), key)));
        return all;
    }
    public static List<Short> ParseVideosJson(string json)
    {
        return ParseVideos((Dictionary<string, object>)new JavaScriptSerializer().DeserializeObject(json));
    }
    static List<Short> ParseVideos(Dictionary<string, object> d)
    {
        var list = new List<Short>();
        foreach (Dictionary<string, object> v in (IEnumerable)d["items"])
        {
            var sn = (Dictionary<string, object>)v["snippet"];
            var st = (Dictionary<string, object>)v["statistics"];
            list.Add(new Short
            {
                Id = (string)v["id"], Title = (string)sn["title"],
                Published = DateTimeOffset.Parse((string)sn["publishedAt"], CultureInfo.InvariantCulture).UtcDateTime,
                Views = Num(st, "viewCount") ?? 0, Likes = Num(st, "likeCount"), Comments = Num(st, "commentCount")
            });
        }
        return list;
    }
    static long? Num(Dictionary<string, object> d, string k)
    {
        return d.ContainsKey(k) ? long.Parse((string)d[k], CultureInfo.InvariantCulture) : (long?)null;
    }
}

public partial class App
{
    readonly Window w = (Window)Load("Window.xaml");
    readonly DispatcherTimer timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
    readonly VideoSet shorts = new VideoSet { Unit = "Short", Prefix = "UUSH", File = "shorts.json", Link = "https://www.youtube.com/shorts/", Light = "#6FF3FF", Glow = "#25D8F5",
        Empty = "No public Shorts on this channel yet. Your first one will build the first tower." };
    readonly VideoSet videos = new VideoSet { Unit = "video", Prefix = "UULF", File = "videos.json", Link = "https://www.youtube.com/watch?v=", Light = "#FFD27A", Glow = "#FFAE2B",
        Empty = "No full-length videos on this channel yet. Shorts and live streams aren't counted here." };
    VideoSet view;   // the skyline on screen
    IEnumerable<VideoSet> Sets { get { yield return shorts; yield return videos; } }
    bool OnComments { get { return Get<RadioButton>("CommentsTab").IsChecked == true; } }
    string key = Data.Start();   // null = public numbers only, without comments
    bool choosing, keying;   // on the channel page or the key page
    string message = "Getting your numbers";
    DateTime next = DateTime.MinValue, nextApi = DateTime.MinValue, lastApi = DateTime.MinValue;
    DateTime last = DateTime.Now;
    bool busy, again;
    readonly bool motion = SystemParameters.ClientAreaAnimation;   // off when Windows animations are off
    readonly Dictionary<string, long> shown = new Dictionary<string, long>();

    static object Load(string name)
    {
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream(name)) return XamlReader.Load(s);
    }
    T Get<T>(string n) { return (T)w.FindName(n); }
    void Text(string n, string t) { Get<TextBlock>(n).Text = t; }
    static Brush Hex(string h) { return (Brush)new BrushConverter().ConvertFromString(h); }
    static string N(long? n, string unit) { return n == null ? "" : n.Value.ToString("N0") + " " + unit + (n == 1 ? "" : "s"); }

    [STAThread]
    public static void Main(string[] args)
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
        new App().Run(args);
    }

    void Run(string[] args)
    {
        Updater.CleanUp();
        Get<Button>("Update").Click += async (s, e) => await UpdateClicked();
        Get<Button>("Min").Click += (s, e) => w.WindowState = WindowState.Minimized;
        Get<Button>("Max").Click += (s, e) => w.WindowState = w.WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
        Get<Button>("Close").Click += (s, e) => w.Close();
        // A maximized frameless window hangs over the screen edge by its border, so pad it back.
        w.StateChanged += (s, e) => Get<Grid>("Root").Margin = new Thickness(w.WindowState == WindowState.Maximized ? 7 : 0);
        Get<ScrollViewer>("StreetView").PreviewMouseWheel += (s, e) => { var v = (ScrollViewer)s; v.ScrollToHorizontalOffset(v.HorizontalOffset - e.Delta); e.Handled = true; };
        Get<Canvas>("Floor").SizeChanged += (s, e) => DrawFloor();
        Get<RadioButton>("CommentsTab").Checked += (s, e) => { Get<Grid>("CommentsPage").Visibility = Visibility.Visible; ShowPage(); ShowTotals(); ShowComments(); if (comments == null && key != null && Sets.Any(v => v.Items.Count > 0)) { var ignore = LoadComments(); } };
        Get<RadioButton>("CommentsTab").Unchecked += (s, e) => { Get<Grid>("CommentsPage").Visibility = Visibility.Collapsed; ShowPage(); };
        view = shorts;
        SetUpSettings();
        if (args.Contains("--settings")) Get<RadioButton>("SettingsTab").IsChecked = true;
        if (args.Contains("--startup") && settings.StartMinimized) w.WindowState = WindowState.Minimized;
        Get<RadioButton>("SkylineTab").Checked += (s, e) => { view = shorts; Show(); };
        Get<RadioButton>("VideosTab").Checked += (s, e) => { view = videos; Show(); };
        foreach (var v in Sets) v.Items = Data.LoadCache(v);
        if (args.Contains("--videos")) Get<RadioButton>("VideosTab").IsChecked = true;
        if (args.Contains("--comments")) Get<RadioButton>("CommentsTab").IsChecked = true;
        ShowPage();
        Show();
        Get<Button>("Refresh").Click += async (s, e) => await Update(true);
        Get<Button>("UseChannel").Click += async (s, e) => await UseChannel();
        Get<Button>("Back").Click += (s, e) => { choosing = false; ShowPage(); };
        Get<Button>("OpenKeyPage").Click += (s, e) => { keying = true; Get<TextBlock>("KeyError").Text = ""; Get<PasswordBox>("KeyBox").Clear(); ShowPage(); };
        Get<Button>("KeyBack").Click += (s, e) => { keying = false; Get<PasswordBox>("KeyBox").Clear(); ShowPage(); };
        Get<Button>("SaveKey").Click += async (s, e) => await UseKey();
        Get<Button>("RemoveKey").Click += async (s, e) => { Data.SaveKey(null); await KeyChanged(null); };
        Get<Button>("KeyStep1").Click += (s, e) => Process.Start("https://console.cloud.google.com/projectcreate");
        Get<Button>("KeyStep2").Click += (s, e) => Process.Start("https://console.cloud.google.com/apis/library/youtube.googleapis.com");
        Get<Button>("KeyStep3").Click += (s, e) => Process.Start("https://console.cloud.google.com/apis/credentials");
        Get<Button>("OurPrivacy").Click += (s, e) => Process.Start("https://github.com/" + Updater.Repo + "/blob/main/PRIVACY.md");
        Get<Button>("Terms").Click += (s, e) => Process.Start("https://www.youtube.com/t/terms");
        Get<Button>("Privacy").Click += (s, e) => Process.Start("https://policies.google.com/privacy");
        Get<Button>("ChangeChannel").Click += (s, e) => { choosing = true; Get<TextBox>("ChannelBox").Text = ""; Get<TextBlock>("ChannelError").Text = ""; ShowPage(); };
        timer.Tick += async (s, e) => { if (DateTime.Now >= nextUpdateCheck) { var ignore = CheckForUpdate(false); } if (Data.ChannelId == null) return; if (DateTime.Now >= next) await Update(); else ShowStatus(); };
        w.Loaded += async (s, e) =>
        {
            await Update();
            timer.Start();
            // --snapshot file.png: save a picture of the window and quit (used for testing).
            if (args.Length >= 2 && args[0] == "--snapshot")
            {
                await Task.Delay(3000);
                var root = (FrameworkElement)w.Content;
                var v = new DrawingVisual();
                using (var dc = v.RenderOpen())
                {
                    var r = new Rect(0, 0, root.ActualWidth, root.ActualHeight);
                    dc.DrawRectangle(w.Background, null, r); dc.DrawRectangle(new VisualBrush(root) { ViewboxUnits = BrushMappingMode.Absolute, Viewbox = r }, null, r);
                }
                var bmp = new RenderTargetBitmap((int)root.ActualWidth, (int)root.ActualHeight, 96, 96, PixelFormats.Pbgra32);
                bmp.Render(v);
                var png = new PngBitmapEncoder(); png.Frames.Add(BitmapFrame.Create(bmp));
                using (var f = File.Create(args[1])) png.Save(f);
                w.Close();
            }
        };
        new Application().Run(w);
    }

    // With no channel yet, only the welcome screen shows.
    void ShowPage()
    {
        bool on = Data.ChannelId != null && !choosing && !keying, own = key != null && !Data.Shared;
        Get<Button>("OpenKeyPage").Content = own ? "YouTube key" : "Add a key";
        Get<Button>("RemoveKey").Visibility = own ? Visibility.Visible : Visibility.Collapsed;
        Get<TextBlock>("KeyIntro").Text = own ? "You're using your own key. Paste a new one to replace it." : "A free key from Google keeps your numbers coming when YouTube's free feed is down. It also adds comments and counts everything you've posted, not just your newest 15.";
        Get<FrameworkElement>("KeyPage").Visibility = keying ? Visibility.Visible : Visibility.Collapsed;
        Get<Button>("Back").Visibility = Data.ChannelId != null ? Visibility.Visible : Visibility.Collapsed;
        foreach (var n in new[] { "CommentsTab", "CommentsPart" }) Get<FrameworkElement>(n).Visibility = key != null ? Visibility.Visible : Visibility.Collapsed;
        foreach (var n in new[] { "Bar", "TabsPill" }) Get<FrameworkElement>(n).Visibility = on ? Visibility.Visible : Visibility.Collapsed;
        Get<FrameworkElement>("Totals").Visibility = on && !OnSettings ? Visibility.Visible : Visibility.Collapsed;
        foreach (var n in new[] { "StreetView", "Countdown", "CountdownTrack" }) Get<FrameworkElement>(n).Visibility = on && !OnSettings && !OnComments ? Visibility.Visible : Visibility.Collapsed;
        Get<FrameworkElement>("SettingsPage").Visibility = on && OnSettings ? Visibility.Visible : Visibility.Collapsed;
        Get<Canvas>("SkyArt").Opacity = on ? 1 : 0.3;   // keep the scenery quiet behind instructions
        Get<FrameworkElement>("WelcomePage").Visibility = on || keying ? Visibility.Collapsed : Visibility.Visible;
        if (!on) { if (OnComments || OnSettings) Get<RadioButton>("SkylineTab").IsChecked = true; if (keying) Get<PasswordBox>("KeyBox").Focus(); else Get<TextBox>("ChannelBox").Focus(); }
    }

    // Everyone with the public version shares one daily YouTube allowance, so it asks the API
    // every 15 minutes (less for huge channels) and uses the free public feed in between.
    bool ApiDue(bool asked)
    {
        if (key == null) return false;
        if (!Data.Shared) return true;
        return DateTime.Now >= nextApi || (asked && DateTime.Now >= lastApi.AddMinutes(1));
    }

    async Task Update(bool asked = false)
    {
        if (Data.ChannelId == null) return;
        if (busy) { again |= asked; return; }   // run once more when this check ends
        busy = true;
        string channel = Data.ChannelId;
        Get<Button>("Refresh").IsEnabled = false;
        bool useApi = ApiDue(asked), live = false, failed = false; string problem = null;
        if (useApi)
        {
            lastApi = DateTime.Now;
            nextApi = lastApi.AddMinutes(15 * Math.Max(1, Sets.Sum(v => v.Items.Count) / 200));
        }
        foreach (var v in Sets)
        {
            List<Short> got = null;
            try
            {
                if (useApi && problem == null)
                {
                    try { got = await Data.FromApi(v, key); live = true; }
                    catch (ApiException x) { problem = "Some numbers may be out of date. " + (x.Message.IndexOf("quota", StringComparison.OrdinalIgnoreCase) >= 0 ? "This app has used up its YouTube allowance for today. It resets at midnight Pacific time." : x.Message); }
                }
                if (got == null) got = key != null && problem == null && v.Loaded && v.Items.Count == 0 ? new List<Short>() : Data.Merge(await Data.FromFeed(v), v.Items);
            }
            catch (Exception) { failed = true; }   // one list failing must not hide the other
            if (channel != Data.ChannelId) { busy = false; Get<Button>("Refresh").IsEnabled = true; nextApi = DateTime.MinValue; await Update(true); return; }
            if (got == null) continue;
            v.Items = got.OrderByDescending(s => s.Published).ToList();
            v.Loaded = true;
            Data.SaveCache(v);
        }
        Show();
        if (live && (!Data.Shared || OnComments)) await LoadComments(); else { if (problem != null) commentProblem = problem; ShowComments(); }
        message = problem ?? (failed ? (key == null ? "YouTube's free feed is down right now. Add a key to get your numbers anyway. " : "YouTube isn't answering right now. ") + (Sets.Any(v => v.Items.Count > 0) ? "Showing the last saved numbers." : "The app keeps trying.") : "Updated at " + DateTime.Now.ToString("t") + ".");
        last = DateTime.Now;
        next = last.AddSeconds(live && !Data.Shared ? 60 : 300);
        busy = false;
        Get<Button>("Refresh").IsEnabled = true;
        ShowStatus();
        if (again) { again = false; await Update(true); }
    }

    void ShowStatus()
    {
        int s = Math.Max(0, (int)Math.Ceiling((next - DateTime.Now).TotalSeconds));
        Text("Status", message + " Next check in " + (s >= 60 ? (s + 59) / 60 + " min." : s + " sec."));
        double part = Math.Max(0, Math.Min(1, (next - DateTime.Now).TotalSeconds / (next - last).TotalSeconds));
        ((ScaleTransform)Get<Rectangle>("Countdown").RenderTransform).ScaleX = part;
    }

    void Show() { ShowTotals(); ShowStreet(); }

    // The Comments tab covers both kinds, so its totals do too, and the label says so.
    void ShowTotals()
    {
        var sets = OnComments ? Sets.Where(v => v.Items.Count > 0).ToList() : new List<VideoSet> { view };
        var items = sets.SelectMany(v => v.Items).ToList();
        if (items.Count == 0 && !(OnComments ? Sets.All(v => v.Loaded) : view.Loaded))   // unknown is not the same as zero
        {
            shown.Clear();
            foreach (var n in new[] { "Views", "Likes", "Comments" }) Text(n, "…");
            Text("ViewsLabel", "views");
            return;
        }
        Count("Views", items.Sum(s => s.Views));
        Text("ViewsLabel", "views on " + (sets.Count == 0 ? "0 Shorts" : string.Join(" and ", sets.Select(v => N(v.Items.Count, v.Unit)))));
        Count("Likes", items.Sum(s => s.Likes ?? 0));
        if (items.Count == 0 || items.Any(s => s.Comments != null)) Count("Comments", items.Sum(s => s.Comments ?? 0)); else { shown.Remove("Comments"); Text("Comments", "–"); }
    }

    void ShowStreet()
    {
        var items = view.Items; var street = Get<StackPanel>("Street");
        street.Children.Clear();
        if (items.Count == 0) { Text("Scale", view.Loaded ? view.Empty : ""); return; }
        int towers = Math.Min(items.Count, 60);   // totals still count every one
        long max = items.Take(towers).Max(s => s.Views), per = 1;
        int[] steps = { 1, 2, 5 };
        for (int i = 0; max > per * 40; i++) per = steps[(i + 1) % 3] * (long)Math.Pow(10, (i + 1) / 3);
        Text("Scale", ((ChartKind != "buildings" ? "" : "Each lit window is " + N(per, "view") + ".") + (key == null ? " YouTube refreshes these numbers about every 15 minutes." + (items.Count >= Data.FeedLimit ? " It only lists your newest 15 " + view.Unit + "s." : "") : "") + (towers < items.Count ? " Showing your newest 60." : "")).Trim());
        foreach (var v in Sets) FindLead(v);
        bool graph = ChartKind == "graph"; long step = GridStep(max); int lines = (int)Math.Max(1, (max + step - 1) / step);
        if (graph) street.Children.Add(GraphAxis(step, lines));
        for (int i = 0; i < towers; i++) street.Children.Add(House(view, items[i], per, i, graph ? GraphBar(view, items[i], i, step, lines) : null));
        view.Lit = true;
    }

    // Roll a total from the number on screen to the new one.
    void Count(string name, long to)
    {
        long from = shown.ContainsKey(name) ? shown[name] : 0;
        shown[name] = to;
        if (!motion || from == to) { Text(name, to.ToString("N0")); return; }
        var clock = Stopwatch.StartNew();
        var t = new DispatcherTimer(DispatcherPriority.Render) { Interval = TimeSpan.FromMilliseconds(16) };
        t.Tick += (s, e) =>
        {
            double p = Math.Min(1, clock.Elapsed.TotalSeconds / 1.4);
            if (!shown.ContainsKey(name) || shown[name] != to) { t.Stop(); return; }
            Text(name, (from + (long)Math.Round((to - from) * (1 - Math.Pow(1 - p, 4)))).ToString("N0"));
            if (p >= 1) t.Stop();
        };
        t.Start();
    }

    void DrawFloor()
    {
        var c = Get<Canvas>("Floor"); double wd = c.ActualWidth, h = c.ActualHeight;
        c.Children.Clear();
        Action<double, double, double, double> line = (x1, y1, x2, y2) =>
            c.Children.Add(new Line { X1 = x1, Y1 = y1, X2 = x2, Y2 = y2, Stroke = Hex(scene.Floor), StrokeThickness = 1 });
        for (int i = -24; i <= 24; i++) line(wd / 2 + i * 48, 0, wd / 2 + i * 190, h);
        for (double y = 7, step = 7; y < h; step *= 1.45, y += step) line(0, y, wd, y);
    }

    // The bar graph. Bars touch, and every column carries its piece of the grid, so it scrolls as one.
    static readonly string[] Bars = { "#FF5C6C", "#3FA9FF", "#7CDB8A", "#FFD86B", "#FF8BEF", "#A98BFF" };
    const double PlotHeight = 190, BarWidth = 136;

    // A round step that gives about five lines, like 0, 500, 1,000, 1,500, 2,000.
    static long GridStep(long max)
    {
        long step = 1; int[] m = { 1, 2, 5 };
        for (int i = 0; step * 5 < max; i++) step = m[(i + 1) % 3] * (long)Math.Pow(10, (i + 1) / 3);
        return step;
    }
    static string Short_(long n)
    {
        return n >= 1000000 ? (n / 1000000.0).ToString("0.#") + "M" : n >= 10000 ? (n / 1000.0).ToString("0.#") + "K" : n.ToString("N0");
    }

    UIElement GraphAxis(long step, int lines)
    {
        var c = new Canvas { Width = 58, Height = PlotHeight + 22 + 230 };
        for (int i = 0; i <= lines; i++)
        {
            var t = new TextBlock { Text = Short_(step * i), Width = 48, TextAlignment = TextAlignment.Right, FontSize = 13, Foreground = Hex("#F4F2FF"), Effect = TextShadow() };
            Canvas.SetTop(t, 22 + PlotHeight - PlotHeight * i / lines - (i == 0 ? 17 : 8)); c.Children.Add(t);
        }
        c.Children.Add(new Line { X1 = 57, X2 = 57, Y1 = 16, Y2 = 22 + PlotHeight, Stroke = Hex("#F4F2FF"), StrokeThickness = 1.5 });
        return c;
    }

    FrameworkElement GraphBar(VideoSet v, Short s, int index, long step, int lines)
    {
        var c = new Canvas { Width = BarWidth, Height = PlotHeight + 22 };
        for (int i = 1; i <= lines; i++) c.Children.Add(new Line { X1 = 0, X2 = BarWidth, Y1 = 22 + PlotHeight - PlotHeight * i / lines, Y2 = 22 + PlotHeight - PlotHeight * i / lines, Stroke = Hex("#55FFFFFF"), StrokeThickness = 1 });
        string light = LightOf(v); Color color = light == "rainbow" ? Rgb(Bars[index % Bars.Length]) : Rgb(light), low = color;
        double dark = light != "rainbow" && index % 2 == 1 ? 0.62 : 0.8;   // one color still needs to show where each bar ends
        if (light != "rainbow" && index % 2 == 1) color = Color.FromRgb((byte)(color.R * 0.8), (byte)(color.G * 0.8), (byte)(color.B * 0.8));
        low = Color.FromRgb((byte)(low.R * dark), (byte)(low.G * dark), (byte)(low.B * dark));
        double tall = s.Views == 0 ? 0 : Math.Max(3, PlotHeight * s.Views / (step * (double)lines));
        var bar = new Rectangle { Width = BarWidth, Height = tall, Fill = new LinearGradientBrush(color, low, 90), RenderTransformOrigin = new Point(0, 1), RenderTransform = new ScaleTransform(1, 1) };
        Canvas.SetTop(bar, 22 + PlotHeight - tall); c.Children.Add(bar);
        if (motion && !v.Lit)
            bar.RenderTransform.BeginAnimation(ScaleTransform.ScaleYProperty, new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(650)) { BeginTime = TimeSpan.FromMilliseconds(Math.Min(index, 10) * 70), EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } });
        return c;
    }

    // The two looks differ here, in the totals, and in the comments.
    static FrameworkElement ClassicTower(UIElement grid)
    {
        var building = new StackPanel { HorizontalAlignment = HorizontalAlignment.Left, Width = 96 };
        building.Children.Add(new Rectangle { Width = 2, Height = 22, Fill = Hex("#FF7FD6"), Margin = new Thickness(0, 0, 24, 0), HorizontalAlignment = HorizontalAlignment.Right });
        building.Children.Add(new Polygon
        {
            Points = new PointCollection { new Point(0.5, 18), new Point(0.5, 12), new Point(58, 0.5), new Point(95.5, 0.5), new Point(95.5, 18) },
            Fill = Hex("#150A3C"), Stroke = Hex("#FF7FD6"), StrokeThickness = 1
        });
        building.Children.Add(new Border { Background = Hex("#150A3C"), BorderBrush = Hex("#FF7FD6"), BorderThickness = new Thickness(1, 0, 1, 0), Child = grid });
        return building;
    }

    static FrameworkElement CityTower(VideoSet v, Short s, FrameworkElement grid, int rows)
    {
        double tall = rows * 16 + 14, top = 46;
        var building = new Canvas { HorizontalAlignment = HorizontalAlignment.Left, Width = 102, Height = tall + top };
        Brush wall = new LinearGradientBrush(Rgb("#2A1670"), Rgb("#10072F"), 90), edge = Hex("#FF7FD6");
        Action<string, Brush> shape = (pts, fill) => building.Children.Add(new Polygon { Points = PointCollection.Parse(pts), Fill = fill, Stroke = edge, StrokeThickness = 1, StrokeLineJoin = PenLineJoin.Round });
        Func<double, string> f = z => z.ToString(System.Globalization.CultureInfo.InvariantCulture);
        string y = f(top), ys = f(top - 9), bottom = f(tall + top);
        int kind = (int)(s.Id.Aggregate(7u, (h, ch) => h * 31 + ch) % 4);
        if (kind == 0) { shape("20,34 62,34 62," + y + " 20," + y, wall); shape("62,34 72,28 72,40 62," + y, Hex("#3B1F8A")); shape("20,34 30,28 72,28 62,34", Hex("#4A2AA6")); }
        if (kind == 1) { shape("41,6 46," + f(top - 5) + " 36," + f(top - 5), wall); }
        if (kind == 2) { building.Children.Add(new Path { Data = Geometry.Parse("M 14," + f(top - 3) + " A 30,26 0 0 1 74," + f(top - 3) + " Z"), Fill = wall, Stroke = edge, StrokeThickness = 1 }); }
        if (kind == 3) { building.Children.Add(new Line { X1 = 24, X2 = 24, Y1 = 14, Y2 = top - 3, Stroke = edge, StrokeThickness = 2 }); building.Children.Add(new Line { X1 = 34, X2 = 34, Y1 = 24, Y2 = top - 3, Stroke = edge, StrokeThickness = 2 }); var lamp = new Ellipse { Width = 6, Height = 6, Fill = Hex("#FF5C7A"), Effect = new DropShadowEffect { Color = Rgb("#FF5C7A"), BlurRadius = 12, ShadowDepth = 0 } }; Canvas.SetLeft(lamp, 21); Canvas.SetTop(lamp, 9); building.Children.Add(lamp); }
        shape("0," + y + " 14," + ys + " 98," + ys + " 84," + y, Hex("#4A2AA6"));
        shape("84," + y + " 98," + ys + " 98," + bottom + " 84," + bottom, new LinearGradientBrush(Rgb("#3B1F8A"), Rgb("#1A0B48"), 90));
        shape("0," + y + " 84," + y + " 84," + bottom + " 0," + bottom, wall);
        grid.Margin = new Thickness(8, 8, 8, 6); Canvas.SetTop(grid, top); building.Children.Add(grid);
        return building;
    }

    static void ClassicWords(StackPanel words, Short s)
    {
        words.Children.Add(new TextBlock { Text = N(s.Views, "view"), Foreground = Hex("#B9F9FF"), FontSize = 18, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 12, 0, 0) });
        words.Children.Add(new TextBlock { Text = N(s.Likes, "like"), Foreground = Hex("#FF9ADB"), Margin = new Thickness(0, 3, 0, 0) });
        if (s.Comments != null) words.Children.Add(new TextBlock { Text = N(s.Comments, "comment"), Foreground = Hex("#FFD98A"), Margin = new Thickness(0, 3, 0, 0) });
    }

    static void CityWords(StackPanel words, Short s)
    {
        words.Children.Add(new TextBlock { Text = s.Views.ToString("N0"), Foreground = Hex("#B9F9FF"), FontSize = 26, FontWeight = FontWeights.Light, Margin = new Thickness(0, 6, 0, 0) });
        words.Children.Add(new TextBlock { Text = s.Views == 1 ? "view" : "views", FontSize = 13, Margin = new Thickness(0, -2, 0, 0) });
        var stats = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 7, 0, 0) };
        Action<string, long?, string> stat = (glyph, n, color) => { if (n == null) return;
            stats.Children.Add(new TextBlock { Text = glyph, FontFamily = new FontFamily("Segoe MDL2 Assets"), FontSize = 12, Foreground = Hex(color), Margin = new Thickness(0, 3, 5, 0) });
            stats.Children.Add(new TextBlock { Text = n.Value.ToString("N0"), FontSize = 15, Foreground = Hex(color), Margin = new Thickness(0, 0, 14, 0) }); };
        stat("\uEB52", s.Likes, "#FF9ADB"); stat("\uE8BD", s.Comments, "#FFD98A");
        words.Children.Add(stats);
    }

    Button House(VideoSet v, Short s, long per, int index, FrameworkElement bar)
    {
        string lightColor = LightOf(v);
        int on = (int)((s.Views + per - 1) / per), rows = Math.Max(1, (on + 3) / 4);
        var grid = new System.Windows.Controls.Primitives.UniformGrid { Columns = 4, Margin = new Thickness(7, 8, 7, 6) };
        for (int i = 0; i < rows * 4; i++)   // lit from the ground floor up
        {
            int fromGround = (rows - 1 - i / 4) * 4 + i % 4;
            var cell = new Grid { Width = 12, Height = 10, Margin = new Thickness(3) };
            cell.Children.Add(new Rectangle { Fill = Hex("#307F6FE0") });
            if (fromGround < on)
            {
                var light = new Rectangle { Fill = new SolidColorBrush(LightColor(lightColor, fromGround / 4)) };
                cell.Children.Add(light);
                if (motion && !v.Lit)
                    light.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(180))
                    { BeginTime = TimeSpan.FromMilliseconds(Math.Min(index, 10) * 70 + fromGround * 28), FillBehavior = FillBehavior.HoldEnd });
                if (motion && !v.Lit) light.Opacity = 0;
            }
            grid.Children.Add(cell);
        }
        // Blur is costly, so only the newest towers glow.
        if (index < 30) grid.Effect = new DropShadowEffect { Color = lightColor == v.Light ? Rgb(v.Glow) : lightColor == "rainbow" ? Rgb("#B48CFF") : Rgb(lightColor), BlurRadius = 12, ShadowDepth = 0 };

        FrameworkElement building = bar != null ? bar : CityLook ? CityTower(v, s, grid, rows) : ClassicTower(grid);

        // Wet-street reflection: the bottom of the tower, flipped and faded out.
        var mirror = new Rectangle
        {
            Width = CityLook ? 102 : 96, Height = 34, HorizontalAlignment = HorizontalAlignment.Left, IsHitTestVisible = false,
            Fill = new VisualBrush(building) { Stretch = Stretch.None, AlignmentX = AlignmentX.Left, AlignmentY = AlignmentY.Bottom },
            RenderTransformOrigin = new Point(0.5, 0.5), RenderTransform = new ScaleTransform(1, -1),
            OpacityMask = new LinearGradientBrush(Color.FromArgb(0, 0, 0, 0), Color.FromArgb(130, 0, 0, 0), 90)
        };

        string title = ShortTitle(s.Title, v.Lead);
        var info = new StackPanel { Height = 230 };
        if (ChartKind == "buildings") info.Children.Add(mirror); else info.Children.Add(new Border { Height = bar != null ? 6 : 34 });
        var words = new StackPanel { Effect = index < 30 ? TextShadow() : null };
        info.Children.Add(words);
        if (CityLook) CityWords(words, s); else ClassicWords(words, s);
        words.Children.Add(new TextBlock { Text = title, TextWrapping = TextWrapping.Wrap, TextTrimming = TextTrimming.CharacterEllipsis, MaxHeight = 70, FontSize = 13, Margin = new Thickness(0, 8, 0, 0) });

        var col = new StackPanel { Width = 122, Margin = new Thickness(12, 0, 12, 0), VerticalAlignment = VerticalAlignment.Bottom };
        if (bar != null) { col.Width = BarWidth; col.Margin = new Thickness(0); words.Margin = new Thickness(8, 0, 6, 0); }
        if (ChartKind != "none") col.Children.Add(building);
        col.Children.Add(info);
        var b = new Button { Style = (Style)w.FindResource("House"), Content = col, ToolTip = "Watch: " + s.Title, VerticalAlignment = VerticalAlignment.Bottom };
        AutomationProperties.SetName(b, s.Title + ", " + N(s.Views, "view") + ", " + N(s.Likes, "like"));
        b.Click += (o, e) => Process.Start(v.Link + Uri.EscapeDataString(s.Id));
        return b;
    }

    // A series often starts every title the same way ("In this town, ..."), which wastes the small space under a tower.
    static void FindLead(VideoSet v)
    {
        v.Lead = "";
        var g = v.Items.Where(s => s.Title.Contains(", ")).GroupBy(s => s.Title.Substring(0, s.Title.IndexOf(", ") + 2)).OrderByDescending(x => x.Count()).FirstOrDefault();
        if (g != null && g.Count() >= 3 && g.Count() * 2 > v.Items.Count) v.Lead = g.Key;
    }
    static string ShortTitle(string title, string lead)
    {
        if (lead != "" && title.StartsWith(lead, StringComparison.Ordinal) && title.Length > lead.Length) title = title.Substring(lead.Length);
        int c = title.TakeWhile(ch => !char.IsLetter(ch)).Count();
        return c < title.Length ? title.Substring(0, c) + char.ToUpper(title[c]) + title.Substring(c + 1) : title;
    }
}
