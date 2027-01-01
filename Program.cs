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

public class ApiException : Exception { public readonly int Code; public ApiException(string m, int code = 0) : base(m) { Code = code; } }

public static partial class Data
{
    // "UUSH" + the channel id without "UC" is YouTube's Shorts-only playlist.
    static string Playlist { get { return "UUSH" + ChannelId.Substring(2); } }
    public static string FeedUrl = "https://www.youtube.com/feeds/videos.xml?playlist_id=";
    public const int FeedLimit = 15;
    public static string Dir = IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ShortsCounter");
    static string KeyFile { get { return IOPath.Combine(Dir, "key.bin"); } }
    static string CacheFile { get { return IOPath.Combine(Dir, "shorts.json"); } }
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
    public static List<Short> LoadCache()
    {
        try { return new JavaScriptSerializer().Deserialize<List<Short>>(File.ReadAllText(CacheFile)) ?? new List<Short>(); }
        catch (Exception) { return new List<Short>(); }
    }
    public static void SaveCache(List<Short> s)
    {
        try { Directory.CreateDirectory(Dir); File.WriteAllText(CacheFile, new JavaScriptSerializer().Serialize(s)); }
        catch (IOException) { }
    }

    public static void ClearCache() { try { File.Delete(CacheFile); } catch (IOException) { } }

    public static async Task<List<Short>> FromFeed()
    {
        using (var res = await Http.GetAsync(FeedUrl + Playlist))
        {
            if (res.StatusCode == HttpStatusCode.NotFound) return new List<Short>();   // the channel has no Shorts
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
    public static async Task<List<Short>> FromApi(string key)
    {
        var ids = new List<string>(); string page = null;
        do
        {
            Dictionary<string, object> d;
            try { d = await Api("playlistItems?part=contentDetails&maxResults=50&playlistId=" + Playlist + (page == null ? "" : "&pageToken=" + page), key); }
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
    List<Short> shorts = Data.LoadCache();
    string key = Data.Start();   // null = public numbers only, without comments
    bool choosing, loaded;   // loaded = YouTube has answered for this channel
    string message = "Getting your numbers";
    DateTime next = DateTime.MinValue, nextApi = DateTime.MinValue, lastApi = DateTime.MinValue;
    DateTime last = DateTime.Now;
    bool busy, lit;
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
        Get<Canvas>("Floor").SizeChanged += (s, e) => DrawFloor();
        Get<RadioButton>("CommentsTab").Checked += (s, e) => { Get<Grid>("CommentsPage").Visibility = Visibility.Visible; ShowComments(); if (comments == null && key != null && shorts.Count > 0) { var ignore = LoadComments(); } };
        Get<RadioButton>("CommentsTab").Unchecked += (s, e) => Get<Grid>("CommentsPage").Visibility = Visibility.Collapsed;
        if (args.Contains("--comments")) Get<RadioButton>("CommentsTab").IsChecked = true;
        ShowPage();
        if (shorts.Count > 0) Show();
        Get<Button>("Refresh").Click += async (s, e) => await Update(true);
        Get<Button>("UseChannel").Click += async (s, e) => await UseChannel();
        Get<Button>("Back").Click += (s, e) => { choosing = false; ShowPage(); };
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
        bool on = Data.ChannelId != null && !choosing;
        Get<Button>("Back").Visibility = Data.ChannelId != null ? Visibility.Visible : Visibility.Collapsed;
        foreach (var n in new[] { "CommentsTab", "CommentsPart" }) Get<FrameworkElement>(n).Visibility = key != null ? Visibility.Visible : Visibility.Collapsed;
        foreach (var n in new[] { "Totals", "StreetView", "Bar", "Tabs", "Countdown" }) Get<FrameworkElement>(n).Visibility = on ? Visibility.Visible : Visibility.Collapsed;
        Get<FrameworkElement>("WelcomePage").Visibility = on ? Visibility.Collapsed : Visibility.Visible;
        if (!on) { Get<RadioButton>("SkylineTab").IsChecked = true; Get<TextBox>("ChannelBox").Focus(); }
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
        if (busy || Data.ChannelId == null) return;
        busy = true;
        string channel = Data.ChannelId;
        Get<Button>("Refresh").IsEnabled = false;
        bool live = false; string problem = null;
        try
        {
            List<Short> got = null;
            if (ApiDue(asked))
            {
                lastApi = DateTime.Now;
                nextApi = lastApi.AddMinutes(15 * Math.Max(1, shorts.Count / 200));
                try { got = await Data.FromApi(key); live = true; }
                catch (ApiException x) { problem = "Some numbers may be out of date. " + (x.Message.IndexOf("quota", StringComparison.OrdinalIgnoreCase) >= 0 ? "This app has used up its YouTube allowance for today. It resets at midnight Pacific time." : x.Message); }
            }
            if (got == null) got = key != null && shorts.Count == 0 && problem == null ? new List<Short>() : Data.Merge(await Data.FromFeed(), shorts);
            if (channel != Data.ChannelId) { busy = false; Get<Button>("Refresh").IsEnabled = true; nextApi = DateTime.MinValue; await Update(true); return; }
            shorts = got.OrderByDescending(s => s.Published).ToList();
            Data.SaveCache(shorts);
            loaded = true;
            Show();
            if (live && (!Data.Shared || Get<RadioButton>("CommentsTab").IsChecked == true)) await LoadComments(); else { if (problem != null) commentProblem = problem; ShowComments(); }
            message = problem ?? "Updated at " + DateTime.Now.ToString("t") + ".";
        }
        catch (Exception)
        {
            message = "YouTube isn't answering right now. " + (shorts.Count > 0 ? "Showing the last saved numbers." : "The app keeps trying.");
        }
        last = DateTime.Now;
        next = last.AddSeconds(live && !Data.Shared ? 60 : 300);
        busy = false;
        Get<Button>("Refresh").IsEnabled = true;
        ShowStatus();
    }

    void ShowStatus()
    {
        int s = Math.Max(0, (int)Math.Ceiling((next - DateTime.Now).TotalSeconds));
        Text("Status", message + " Next check in " + (s >= 60 ? (s + 59) / 60 + " min." : s + " sec."));
        double part = Math.Max(0, Math.Min(1, (next - DateTime.Now).TotalSeconds / (next - last).TotalSeconds));
        ((ScaleTransform)Get<Rectangle>("Countdown").RenderTransform).ScaleX = part;
    }

    void Show()
    {
        if (!loaded && shorts.Count == 0)   // unknown is not the same as zero
        {
            foreach (var n in new[] { "Views", "Likes", "Comments" }) Text(n, "…");
            Text("ViewsLabel", "views"); Text("Scale", ""); Get<StackPanel>("Street").Children.Clear();
            return;
        }
        Count("Views", shorts.Sum(s => s.Views));
        Text("ViewsLabel", "views on " + N(shorts.Count, "Short"));
        Count("Likes", shorts.Sum(s => s.Likes ?? 0));
        bool known = shorts.Any(s => s.Comments != null);
        if (known) Count("Comments", shorts.Sum(s => s.Comments ?? 0)); else { shown.Remove("Comments"); Text("Comments", "–"); }

        long max = shorts.Count == 0 ? 0 : shorts.Max(s => s.Views), per = 1;
        int[] steps = { 1, 2, 5 };
        for (int i = 0; max > per * 40; i++) per = steps[(i + 1) % 3] * (long)Math.Pow(10, (i + 1) / 3);
        int towers = Math.Min(shorts.Count, 60);   // totals still count every Short
        if (shorts.Count == 0) Text("Scale", "No public Shorts on this channel yet. Your first one will build the first tower.");
        else Text("Scale", "Each lit window is " + N(per, "view") + "." + (key == null ? " YouTube refreshes these numbers about every 15 minutes." + (shorts.Count >= Data.FeedLimit ? " It only lists your newest 15 Shorts." : "") : "") + (towers < shorts.Count ? " Showing your newest 60 towers." : ""));
        FindLead();

        var street = Get<StackPanel>("Street");
        street.Children.Clear();
        for (int i = 0; i < towers; i++) street.Children.Add(House(shorts[i], per, i));
        lit = true;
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
            c.Children.Add(new Line { X1 = x1, Y1 = y1, X2 = x2, Y2 = y2, Stroke = Hex("#FF6FD0"), StrokeThickness = 1 });
        for (int i = -24; i <= 24; i++) line(wd / 2 + i * 48, 0, wd / 2 + i * 190, h);
        for (double y = 7, step = 7; y < h; step *= 1.45, y += step) line(0, y, wd, y);
    }

    Button House(Short s, long per, int index)
    {
        int on = (int)((s.Views + per - 1) / per), rows = Math.Max(1, (on + 3) / 4);
        var grid = new System.Windows.Controls.Primitives.UniformGrid { Columns = 4, Margin = new Thickness(7, 8, 7, 6) };
        for (int i = 0; i < rows * 4; i++)   // lit from the ground floor up
        {
            int fromGround = (rows - 1 - i / 4) * 4 + i % 4;
            var cell = new Grid { Width = 12, Height = 10, Margin = new Thickness(3) };
            cell.Children.Add(new Rectangle { Fill = Hex("#307F6FE0") });
            if (fromGround < on)
            {
                var light = new Rectangle { Fill = Hex("#6FF3FF") };
                cell.Children.Add(light);
                if (motion && !lit)
                    light.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(180))
                    { BeginTime = TimeSpan.FromMilliseconds(Math.Min(index, 10) * 70 + fromGround * 28), FillBehavior = FillBehavior.HoldEnd });
                if (motion && !lit) light.Opacity = 0;
            }
            grid.Children.Add(cell);
        }
        // Blur is costly, so only the newest towers glow.
        if (index < 30) grid.Effect = new DropShadowEffect { Color = Color.FromRgb(0x25, 0xD8, 0xF5), BlurRadius = 12, ShadowDepth = 0 };

        var building = new StackPanel { HorizontalAlignment = HorizontalAlignment.Left, Width = 96 };
        building.Children.Add(new Rectangle { Width = 2, Height = 22, Fill = Hex("#FF7FD6"), Margin = new Thickness(0, 0, 24, 0), HorizontalAlignment = HorizontalAlignment.Right });
        building.Children.Add(new Polygon
        {
            Points = new PointCollection { new Point(0.5, 18), new Point(0.5, 12), new Point(58, 0.5), new Point(95.5, 0.5), new Point(95.5, 18) },
            Fill = Hex("#150A3C"), Stroke = Hex("#FF7FD6"), StrokeThickness = 1
        });
        building.Children.Add(new Border { Background = Hex("#150A3C"), BorderBrush = Hex("#FF7FD6"), BorderThickness = new Thickness(1, 0, 1, 0), Child = grid });

        // Wet-street reflection: the bottom of the tower, flipped and faded out.
        var mirror = new Rectangle
        {
            Width = 96, Height = 34, HorizontalAlignment = HorizontalAlignment.Left, IsHitTestVisible = false,
            Fill = new VisualBrush(building) { Stretch = Stretch.None, AlignmentX = AlignmentX.Left, AlignmentY = AlignmentY.Bottom },
            RenderTransformOrigin = new Point(0.5, 0.5), RenderTransform = new ScaleTransform(1, -1),
            OpacityMask = new LinearGradientBrush(Color.FromArgb(0, 0, 0, 0), Color.FromArgb(130, 0, 0, 0), 90)
        };

        string title = ShortTitle(s.Title);
        var info = new StackPanel { Height = 230 };
        info.Children.Add(mirror);
        info.Children.Add(new TextBlock { Text = N(s.Views, "view"), Foreground = Hex("#B9F9FF"), FontSize = 18, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 12, 0, 0) });
        info.Children.Add(new TextBlock { Text = N(s.Likes, "like"), Foreground = Hex("#FF9ADB"), Margin = new Thickness(0, 3, 0, 0) });
        if (s.Comments != null) info.Children.Add(new TextBlock { Text = N(s.Comments, "comment"), Foreground = Hex("#FFD98A"), Margin = new Thickness(0, 3, 0, 0) });
        info.Children.Add(new TextBlock { Text = title, TextWrapping = TextWrapping.Wrap, TextTrimming = TextTrimming.CharacterEllipsis, MaxHeight = 70, FontSize = 13, Margin = new Thickness(0, 8, 0, 0) });

        var col = new StackPanel { Width = 122, Margin = new Thickness(12, 0, 12, 0), VerticalAlignment = VerticalAlignment.Bottom };
        col.Children.Add(building); col.Children.Add(info);
        var b = new Button { Style = (Style)w.FindResource("House"), Content = col, ToolTip = "Watch: " + s.Title, VerticalAlignment = VerticalAlignment.Bottom };
        AutomationProperties.SetName(b, s.Title + ", " + N(s.Views, "view") + ", " + N(s.Likes, "like"));
        b.Click += (o, e) => Process.Start("https://www.youtube.com/shorts/" + s.Id);
        return b;
    }

    // A series often starts every title the same way ("In this town, ..."), which wastes the small space under a tower.
    static string lead = "";
    void FindLead()
    {
        lead = "";
        var g = shorts.Where(s => s.Title.Contains(", ")).GroupBy(s => s.Title.Substring(0, s.Title.IndexOf(", ") + 2)).OrderByDescending(x => x.Count()).FirstOrDefault();
        if (g != null && g.Count() >= 3 && g.Count() * 2 > shorts.Count) lead = g.Key;
    }
    static string ShortTitle(string title)
    {
        if (lead != "" && title.StartsWith(lead, StringComparison.Ordinal) && title.Length > lead.Length) title = title.Substring(lead.Length);
        int c = title.TakeWhile(ch => !char.IsLetter(ch)).Count();
        return c < title.Length ? title.Substring(0, c) + char.ToUpper(title[c]) + title.Substring(c + 1) : title;
    }
}
