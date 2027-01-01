using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using Microsoft.Win32;
using IOPath = System.IO.Path;
using Path = System.Windows.Shapes.Path;

public class Settings
{
    public string Background { get; set; }
    public double Dim { get; set; }
    public bool StartMinimized { get; set; }   // only when Windows opens the app
    public string Look { get; set; }           // "classic" or "city"
    public string Chart { get; set; }          // "buildings", "graph" or "none"
    public bool HideBuildings { get; set; }    // from 1.4.0, before there was a graph
    public string ShortsLight { get; set; }    // "#RRGGBB", "rainbow", or null for the usual color
    public string VideosLight { get; set; }
    public Settings() { Background = "neon"; Look = "classic"; Dim = 0.45; }

    static string SettingsFile { get { return IOPath.Combine(Data.Dir, "settings.json"); } }
    public static string Picture { get { return IOPath.Combine(Data.Dir, "background.jpg"); } }
    public static Settings Load()
    {
        try { return new JavaScriptSerializer().Deserialize<Settings>(File.ReadAllText(SettingsFile)) ?? new Settings(); }
        catch (Exception) { return new Settings(); }
    }
    public void Save()
    {
        try { Directory.CreateDirectory(Data.Dir); File.WriteAllText(SettingsFile, new JavaScriptSerializer().Serialize(this)); }
        catch (Exception) { }
    }

    // Copies a picture into the app's folder: turned the right way up, at most 2560 wide, without its photo details.
    public static void ImportPicture(string path)
    {
        BitmapFrame frame;
        using (var s = File.OpenRead(path)) frame = BitmapFrame.Create(s, BitmapCreateOptions.PreservePixelFormat, BitmapCacheOption.OnLoad);
        int turn = 0;
        try
        {
            var m = frame.Metadata as BitmapMetadata;
            object o = m == null ? null : m.GetQuery("System.Photo.Orientation");
            if (o != null) { int v = Convert.ToInt32(o); turn = v == 3 ? 180 : v == 6 ? 90 : v == 8 ? 270 : 0; }
        }
        catch (Exception) { }   // many formats have no such note
        var t = new TransformGroup();
        double scale = Math.Min(1, 2560.0 / Math.Max(frame.PixelWidth, frame.PixelHeight));
        t.Children.Add(new ScaleTransform(scale, scale)); t.Children.Add(new RotateTransform(turn));
        var jpg = new JpegBitmapEncoder { QualityLevel = 90 };
        jpg.Frames.Add(BitmapFrame.Create(new FormatConvertedBitmap(new TransformedBitmap(frame, t), PixelFormats.Bgr24, null, 0)));
        Directory.CreateDirectory(Data.Dir);
        using (var ms = new MemoryStream()) { jpg.Save(ms); File.WriteAllBytes(Picture, ms.ToArray()); }
    }
}

// Opening with Windows, for this person only. Off unless they turn it on.
public static class Startup
{
    public static string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    public static string ApprovedKey = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const string Name = "ShortsCounter";
    static string Command { get { return "\"" + Updater.Exe + "\" --startup"; } }

    public static bool On
    {
        get { using (var k = Registry.CurrentUser.OpenSubKey(RunKey)) return k != null && k.GetValue(Name) != null; }
        set
        {
            using (var k = Registry.CurrentUser.CreateSubKey(RunKey))
                if (value) k.SetValue(Name, Command); else k.DeleteValue(Name, false);
        }
    }
    // Windows keeps its own off switch in Task Manager. The app respects it rather than changing it.
    public static bool BlockedByWindows
    {
        get
        {
            using (var k = Registry.CurrentUser.OpenSubKey(ApprovedKey))
            {
                var b = k == null ? null : k.GetValue(Name) as byte[];
                return b != null && b.Length > 0 && (b[0] & 1) == 1;
            }
        }
    }
    // Follows the app when it has been moved. Another copy never takes the entry over while the first one still exists.
    public static void FixPath()
    {
        try
        {
            string now;
            using (var k = Registry.CurrentUser.OpenSubKey(RunKey)) now = k == null ? null : k.GetValue(Name) as string;
            if (now == null || now == Command) return;
            var m = System.Text.RegularExpressions.Regex.Match(now, "^\"([^\"]+)\"");
            if (!m.Success || !File.Exists(m.Groups[1].Value)) On = true;
        }
        catch (Exception) { }
    }
}

public class Scene { public string Id, Floor; public string[] Sky, Ground; }

// The Settings tab and the backgrounds.
public partial class App
{
    readonly Settings settings = Settings.Load();
    bool settingUp;
    bool OnSettings { get { return Get<RadioButton>("SettingsTab").IsChecked == true; } }

    static readonly Scene[] Scenes = {
        new Scene { Id = "neon", Floor = "#FF6FD0", Sky = new[] { "#0B0726", "#22105C", "#64208C", "#C23A9E" }, Ground = new[] { "#1E0C48", "#0B0726" } },
        new Scene { Id = "sun", Floor = "#FF9A5C", Sky = new[] { "#140A33", "#3D1060", "#A02A6B", "#F0784A" }, Ground = new[] { "#3A1036", "#0B0726" } },
        new Scene { Id = "space", Floor = "#5C8DFF", Sky = new[] { "#02030F", "#060A22", "#0D1740", "#22408C" }, Ground = new[] { "#0C1638", "#0B0726" } },
        new Scene { Id = "aurora", Floor = "#4CE0B3", Sky = new[] { "#03101C", "#062433", "#0A3D45", "#14695F" }, Ground = new[] { "#08302F", "#0B0726" } } };
    Scene scene = Scenes[0];

    bool CityLook { get { return settings.Look == "city"; } }

    void UseLook(string look)
    {
        settings.Look = look; settings.Save();
        ShowBackground(); ShowStreet(); ShowComments();
    }

    // Swaps the parts that differ: tabs, buttons and the totals.
    void ShowLook()
    {
        bool city = CityLook, photo = OnPicture;
        foreach (var n in new[] { "VideosTab", "SkylineTab", "CommentsTab", "SettingsTab" }) Get<RadioButton>(n).Style = (Style)w.FindResource(city ? "Tab" : "TabClassic");
        foreach (var n in new[] { "OpenKeyPage", "ChangeChannel", "Refresh", "UseChannel", "SaveKey", "ChoosePicture" }) Get<Button>(n).Style = (Style)w.FindResource(city ? "Neon" : "NeonClassic");
        var pill = Get<Border>("TabsPill");
        pill.Background = city ? Hex("#40120A38") : Brushes.Transparent; pill.BorderBrush = city ? Hex("#33FFFFFF") : Brushes.Transparent;
        pill.Margin = city ? new Thickness(32, 10, 0, 0) : new Thickness(22, 0, 0, 0);
        ((FrameworkElement)pill.Parent).Height = city ? 52 : 40;
        Get<FrameworkElement>("Totals").Margin = city ? new Thickness(34, 14, 34, 0) : new Thickness(36, 8, 36, 0);
        double[] gaps = city ? new[] { 26.0, 20, 0 } : new[] { 64.0, 52, 0 }; int at = 0;
        foreach (var n in new[] { "Views", "Likes", "Comments" })
        {
            var part = (StackPanel)Get<TextBlock>(n).Parent;
            part.Margin = new Thickness(0, 0, gaps[at++], 0);
            ((TextBlock)part.Children[part.Children.Count - 1]).Margin = city ? new Thickness(2, 9, 0, 0) : new Thickness(0);
            Get<TextBlock>(n).Visibility = city ? Visibility.Collapsed : Visibility.Visible;
            var b = Get<Border>(n + "Sign"); b.Visibility = city ? Visibility.Visible : Visibility.Collapsed;
            // nothing dark over a picture
            b.Background = photo ? Brushes.Transparent : Hex("#B3080418"); b.BorderThickness = new Thickness(photo ? 0 : 2); b.Padding = photo ? new Thickness(0, 8, 0, 4) : new Thickness(16, 13, 16, 13);
            Get<Ui.Led>(n + "Led").Off = photo ? null : Hex("#0DFFFFFF");
        }
    }

    static Brush ChartTile(string kind)
    {
        var g = new DrawingGroup();
        using (var d = g.Open())
        {
            d.DrawRectangle(Hex("#1B0E4A"), null, new Rect(0, 0, 112, 66));
            if (kind == "graph")
            {
                for (int i = 0; i < 4; i++) d.DrawRectangle(Hex("#40FFFFFF"), null, new Rect(16, 10 + i * 12, 86, 1));
                int[] tall = { 38, 30, 20, 44, 26 };
                for (int i = 0; i < 5; i++) d.DrawRectangle(Hex(Bars[i]), null, new Rect(20 + i * 16, 58 - tall[i], 16, tall[i]));
                d.DrawRectangle(Hex("#C9C0F2"), null, new Rect(15, 8, 1.5, 51));
            }
            else if (kind == "buildings")
                foreach (var t in new[] { new[] { 16.0, 34 }, new[] { 45, 20.0 }, new[] { 74, 28.0 } })
                {
                    d.DrawRectangle(Hex("#150A3C"), new Pen(Hex("#FF7FD6"), 1), new Rect(t[0], t[1], 22, 58 - t[1]));
                    for (double y = t[1] + 5; y < 55; y += 6) for (int c = 0; c < 3; c++) d.DrawRectangle(Hex("#6FF3FF"), null, new Rect(t[0] + 3 + c * 6, y, 4, 3));
                }
            else for (int i = 0; i < 3; i++) { d.DrawRectangle(Hex("#B9F9FF"), null, new Rect(16 + i * 29, 22, 20, 5)); d.DrawRectangle(Hex("#FF9ADB"), null, new Rect(16 + i * 29, 32, 14, 3)); d.DrawRectangle(Hex("#C9C0F2"), null, new Rect(16 + i * 29, 40, 20, 3)); }
            d.DrawRectangle(Hex("#6FF3FF"), null, new Rect(0, 58, 112, 1));
        }
        return new DrawingBrush(g) { Stretch = Stretch.Fill };
    }

    // Little drawings for the two Look tiles.
    static Brush LookTile(bool city)
    {
        var g = new DrawingGroup();
        using (var d = g.Open())
        {
            d.DrawRectangle(Down(Scenes[0].Sky), null, new Rect(0, 0, 112, 66));
            var edge = new Pen(Hex("#FF7FD6"), 1);
            if (city)
            {
                foreach (var r in new[] { new Rect(4, 30, 14, 30), new Rect(40, 24, 12, 36), new Rect(74, 32, 16, 28), new Rect(96, 26, 12, 34) }) d.DrawRectangle(Hex("#805A2AA6"), null, r);
                d.DrawRoundedRectangle(Hex("#080418"), new Pen(Hex("#6FF3FF"), 1), new Rect(6, 6, 40, 14), 2, 2);
                for (int i = 0; i < 7; i++) for (int k = 0; k < 3; k++) if ((i * 3 + k * 5) % 4 != 1) d.DrawEllipse(Hex("#8FF7FF"), null, new Point(11 + i * 5, 9.5 + k * 3.6), 1.3, 1.3);
            }
            else d.DrawText(new FormattedText("123", System.Globalization.CultureInfo.InvariantCulture, FlowDirection.LeftToRight, new Typeface("Bahnschrift Light"), 17, Hex("#B9F9FF")), new Point(7, 3));
            foreach (var t in new[] { new[] { 18.0, 38 }, new[] { 56, 30.0 } })
            {
                double x = t[0], y = t[1];
                if (city) { d.DrawGeometry(Hex("#4A2AA6"), edge, Geometry.Parse(FormattableString.Invariant(x, y))); }
                d.DrawRectangle(Hex("#150A3C"), edge, new Rect(x, y, 22, 60 - y));
                for (double wy = y + 5; wy < 57; wy += 6) for (int c = 0; c < 3; c++) d.DrawRectangle(Hex("#6FF3FF"), null, new Rect(x + 3 + c * 6, wy, 4, 3));
            }
            d.DrawRectangle(Hex("#0B0726"), null, new Rect(0, 60, 112, 6)); d.DrawRectangle(Hex("#6FF3FF"), null, new Rect(0, 59.5, 112, 1));
        }
        return new DrawingBrush(g) { Stretch = Stretch.Fill };
    }
    static class FormattableString { public static string Invariant(double x, double y) { return string.Format(System.Globalization.CultureInfo.InvariantCulture, "M {0},{1} L {2},{3} {4},{3} {4},60 {5},60 {5},{1} Z", x, y, x + 5, y - 4, x + 27, x + 22); } }

    bool OnPicture { get { return Get<Image>("Photo").Source != null; } }

    static readonly string[] Lights = { "#6FF3FF", "#FFD27A", "#FF7FD6", "#7CFF9B", "#FF6B6B", "#B48CFF", "#FFFFFF", "rainbow" };
    static readonly string[] LightNames = { "Blue", "Gold", "Pink", "Green", "Red", "Purple", "White", "Rainbow" };

    string ChartKind { get { return settings.Chart ?? (settings.HideBuildings ? "none" : "buildings"); } }

    string LightOf(VideoSet v)
    {
        string c = v == shorts ? settings.ShortsLight : settings.VideosLight;
        return c != null && (c == "rainbow" || System.Text.RegularExpressions.Regex.IsMatch(c, "^#[0-9A-Fa-f]{6}$")) ? c : ChartKind == "graph" ? "rainbow" : v.Light;   // a graph starts with a color per bar
    }

    // Rainbow runs up the tower, one color per floor.
    static Color LightColor(string light, int floor)
    {
        if (light != "rainbow") return Rgb(light);
        double h = floor * 0.6 % 6, x = 1 - Math.Abs(h % 2 - 1);
        double[] c = h < 1 ? new[] { 1, x, 0 } : h < 2 ? new[] { x, 1, 0 } : h < 3 ? new[] { 0, 1, x } : h < 4 ? new[] { 0, x, 1 } : h < 5 ? new[] { x, 0, 1 } : new[] { 1, 0, x };
        return Color.FromRgb((byte)(105 + 150 * c[0]), (byte)(105 + 150 * c[1]), (byte)(105 + 150 * c[2]));
    }

    void SetLight(VideoSet v, string light)
    {
        if (v == shorts) settings.ShortsLight = light; else settings.VideosLight = light;
        settings.Save(); DrawLights(); ShowStreet();
    }

    void DrawLights()
    {
        foreach (var v in Sets)
        {
            var set = v; var row = Get<WrapPanel>(v == shorts ? "ShortsLights" : "VideosLights"); string now = LightOf(v);
            row.Children.Clear();
            for (int i = 0; i <= Lights.Length; i++)
            {
                bool custom = i == Lights.Length, mine = custom && !Lights.Contains(now, StringComparer.OrdinalIgnoreCase);
                string light = custom ? null : Lights[i], name = custom ? "Pick any color" : LightNames[i];
                Brush fill = custom ? (mine ? Hex(now) : Brushes.Transparent) : light != "rainbow" ? Hex(light)
                    : new LinearGradientBrush(new GradientStopCollection(Enumerable.Range(0, 9).Select(n => new GradientStop(LightColor("rainbow", n), n / 8.0))), 0);
                var b = new Button { Style = (Style)w.FindResource("Swatch"), Background = fill, ToolTip = name, Content = custom && !mine ? "+" : "",
                    BorderBrush = mine || (light != null && light.Equals(now, StringComparison.OrdinalIgnoreCase)) ? Brushes.White : Hex("#44FFFFFF") };
                System.Windows.Automation.AutomationProperties.SetName(b, name + " lights for " + v.Unit + "s");
                b.Click += (s, e) =>
                {
                    if (!custom) { SetLight(set, light); return; }
                    using (var d = new System.Windows.Forms.ColorDialog { FullOpen = true })
                        if (d.ShowDialog() == System.Windows.Forms.DialogResult.OK) SetLight(set, string.Format("#{0:X2}{1:X2}{2:X2}", d.Color.R, d.Color.G, d.Color.B));
                };
                row.Children.Add(b);
            }
        }
    }

    // Over a picture there are no dark boxes, so the words carry a soft shadow instead.
    Effect TextShadow() { return OnPicture ? new DropShadowEffect { Color = Rgb("#05030F"), BlurRadius = 7, ShadowDepth = 1, Opacity = 1 } : null; }

    static Color Rgb(string hex) { return (Color)ColorConverter.ConvertFromString(hex); }
    static Brush Down(string[] colors)
    {
        var b = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) };
        double[] at = colors.Length == 2 ? new[] { 0, 0.5 } : new[] { 0, 0.5, 0.82, 1 };
        for (int i = 0; i < colors.Length; i++) b.GradientStops.Add(new GradientStop(Rgb(colors[i]), at[i]));
        return b;
    }

    void SetUpSettings()
    {
        Startup.FixPath();
        Get<RadioButton>("SettingsTab").Checked += (s, e) => { ReadSettings(); ShowPage(); };
        Get<RadioButton>("SettingsTab").Unchecked += (s, e) => ShowPage();
        Get<Canvas>("SkyArt").SizeChanged += (s, e) => DrawSky();
        var start = Get<CheckBox>("StartWithWindows");
        RoutedEventHandler flip = (s, e) =>
        {
            if (settingUp) return;
            try { Startup.On = start.IsChecked == true; Get<TextBlock>("StartNote").Text = StartNote(); Get<CheckBox>("StartMinimized").IsEnabled = Startup.On; }
            catch (Exception) { ReadSettings(); Get<TextBlock>("StartNote").Text = "Windows didn't allow that change."; }
        };
        start.Checked += flip; start.Unchecked += flip;
        var small = Get<CheckBox>("StartMinimized");
        RoutedEventHandler flipSmall = (s, e) => { if (settingUp) return; settings.StartMinimized = small.IsChecked == true; settings.Save(); };
        small.Checked += flipSmall; small.Unchecked += flipSmall;
        foreach (var kind in new[] { "buildings", "graph", "none" })
        {
            string id = kind; var tile = Get<RadioButton>("Chart_" + id);
            tile.Background = ChartTile(id);
            tile.Checked += (s, e) => { if (settingUp) return; settings.Chart = id; settings.Save(); shorts.Lit = videos.Lit = false; ShowStreet(); DrawLights(); };
        }
        foreach (var look in new[] { "classic", "city" })
        {
            string id = look; var tile = Get<RadioButton>("Look_" + id);
            tile.Background = LookTile(id == "city");
            tile.Checked += (s, e) => { if (!settingUp) UseLook(id); };
        }
        foreach (var sc in Scenes)
        {
            string id = sc.Id; var tile = Get<RadioButton>("Scene_" + id);
            tile.Background = Down(sc.Sky);
            tile.Checked += (s, e) => { if (!settingUp) UseBackground(id); };
        }
        Get<RadioButton>("Scene_picture").Checked += (s, e) => { if (!settingUp) UseBackground("picture"); };
        Get<Button>("ChoosePicture").Click += (s, e) =>
        {
            var f = new OpenFileDialog { Title = "Choose a background picture", Filter = "Pictures|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.heic" };
            if (f.ShowDialog(w) == true) UsePicture(f.FileName);
        };
        Get<Slider>("Dim").ValueChanged += (s, e) => { if (settingUp) return; settings.Dim = e.NewValue; Get<Rectangle>("Shade").Opacity = e.NewValue; settings.Save(); };
        ShowBackground();
    }

    void UsePicture(string path)
    {
        try { Settings.ImportPicture(path); }
        catch (Exception) { Get<TextBlock>("PictureNote").Text = "That picture couldn't be opened. Try a JPG or PNG."; return; }
        UseBackground("picture");
    }

    void UseBackground(string id)
    {
        settings.Background = id; settings.Save();
        ShowBackground(); ReadSettings(); ShowStreet();
    }

    string StartNote()
    {
        return Startup.On && Startup.BlockedByWindows ? "Windows has this turned off. Turn it on in Task Manager, under Startup apps."
            : "Opens by itself when you sign in to Windows.";
    }

    void ReadSettings()
    {
        settingUp = true;
        bool picture = settings.Background == "picture", have = File.Exists(Settings.Picture);
        try { Get<CheckBox>("StartWithWindows").IsChecked = Startup.On; Get<CheckBox>("StartMinimized").IsEnabled = Startup.On; Get<TextBlock>("StartNote").Text = StartNote(); } catch (Exception) { }
        Get<RadioButton>("Scene_" + (picture ? "picture" : scene.Id)).IsChecked = true;
        Get<RadioButton>("Scene_picture").Visibility = have ? Visibility.Visible : Visibility.Collapsed;
        if (have) { var img = LoadPicture(240); if (img != null) Get<RadioButton>("Scene_picture").Background = new ImageBrush(img) { Stretch = Stretch.UniformToFill }; }
        Get<Button>("ChoosePicture").Content = have ? "Choose another picture" : "Use your own picture";
        Get<FrameworkElement>("DimPart").Visibility = picture ? Visibility.Visible : Visibility.Collapsed;
        Get<Slider>("Dim").Value = settings.Dim;
        Get<CheckBox>("StartMinimized").IsChecked = settings.StartMinimized;
        Get<RadioButton>(CityLook ? "Look_city" : "Look_classic").IsChecked = true;
        Get<RadioButton>("Chart_" + (new[] { "graph", "none" }.Contains(ChartKind) ? ChartKind : "buildings")).IsChecked = true;
        DrawLights();
        Get<TextBlock>("PictureNote").Text = "";
        settingUp = false;
    }

    static BitmapImage LoadPicture(int width)
    {
        try
        {
            var b = new BitmapImage();
            b.BeginInit();
            b.CacheOption = BitmapCacheOption.OnLoad; b.CreateOptions = BitmapCreateOptions.IgnoreImageCache;
            if (width > 0) b.DecodePixelWidth = width;
            b.UriSource = new Uri(Settings.Picture);
            b.EndInit(); b.Freeze();
            return b;
        }
        catch (Exception) { return null; }
    }

    void ShowBackground()
    {
        var img = settings.Background == "picture" ? LoadPicture(0) : null;
        if (settings.Background == "picture" && img == null) settings.Background = "neon";   // the picture is gone
        scene = Scenes.FirstOrDefault(s => s.Id == settings.Background) ?? Scenes[0];
        bool photo = img != null;
        Get<Image>("Photo").Source = img;
        Get<Rectangle>("Shade").Visibility = photo ? Visibility.Visible : Visibility.Collapsed;
        Get<Rectangle>("Shade").Opacity = settings.Dim;
        Get<Rectangle>("Sky").Fill = photo ? Brushes.Transparent : Down(scene.Sky);
        Get<Rectangle>("Ground").Fill = photo ? Brushes.Transparent : Down(scene.Ground);
        Get<DockPanel>("Bar").Background = photo ? Brushes.Transparent : Hex("#0B0726");
        Get<Grid>("CommentsPage").Background = Hex(photo ? "#A00B0726" : "#0B0726");
        foreach (var n in new[] { "Tabs", "Totals", "Bar", "CaptionButtons", "WelcomePage", "KeyPage" }) Get<FrameworkElement>(n).Effect = TextShadow();
        Get<Canvas>("Floor").Visibility = photo ? Visibility.Collapsed : Visibility.Visible;
        Get<Canvas>("SkyArt").Visibility = photo ? Visibility.Collapsed : Visibility.Visible;
        ShowLook();
        DrawFloor(); DrawSky();
    }

    void DrawSky()
    {
        var c = Get<Canvas>("SkyArt"); double wd = c.ActualWidth, h = c.ActualHeight;
        c.Children.Clear();
        if (wd < 1 || h < 1) return;
        if (scene.Id == "neon" && CityLook) { Stars(c, wd, h * 0.55, 90); Moon(c, wd * 0.86, h * 0.27, 40); }
        if (scene.Id == "space") { Stars(c, wd, h, 170); Planet(c, wd * 0.8, h * 0.36, Math.Min(74, h * 0.2)); }
        if (scene.Id == "aurora") { Stars(c, wd, h * 0.7, 70); Aurora(c, wd, h); }
        if (scene.Id == "sun") { Stars(c, wd, h * 0.4, 40); Sun(c, wd * 0.72, h, Math.Min(h * 0.62, wd * 0.24)); }
        if (CityLook) City(c, wd, h);
    }

    static void Put(Canvas c, FrameworkElement e, double x, double y) { Canvas.SetLeft(e, x); Canvas.SetTop(e, y); c.Children.Add(e); }

    void Stars(Canvas c, double wd, double h, int count)
    {
        var r = new Random(7);   // the same sky every time
        for (int i = 0; i < count; i++)
        {
            double size = r.NextDouble() < 0.12 ? 3 : 1 + r.NextDouble();
            var star = new Ellipse { Width = size, Height = size, Fill = Brushes.White, Opacity = 0.35 + r.NextDouble() * 0.6 };
            Put(c, star, r.NextDouble() * wd, r.NextDouble() * h * 0.95);
            if (!motion || i % 12 != 0) continue;
            var twinkle = new DoubleAnimation(star.Opacity, 0.1, TimeSpan.FromSeconds(1.5 + r.NextDouble() * 2.5)) { AutoReverse = true, RepeatBehavior = RepeatBehavior.Forever };
            Timeline.SetDesiredFrameRate(twinkle, 10);   // barely any work for the PC
            star.BeginAnimation(UIElement.OpacityProperty, twinkle);
        }
    }

    void Moon(Canvas c, double x, double y, double r)
    {
        var moon = new Path { Data = new CombinedGeometry(GeometryCombineMode.Exclude, new EllipseGeometry(new Point(0, 0), r, r), new EllipseGeometry(new Point(r * 0.5, -r * 0.25), r * 0.88, r * 0.88)), Fill = Hex("#FFE6F6") };
        moon.Effect = new DropShadowEffect { Color = Rgb("#FF9ADB"), BlurRadius = 40, ShadowDepth = 0 };
        Put(c, moon, x, y);
    }

    // Two rows of far-off buildings, hazier the further away, and traffic in the sky.
    void City(Canvas c, double wd, double h)
    {
        var r = new Random(21); Color haze = Rgb(scene.Sky[3]), mid = Rgb(scene.Sky[2]), dark = Rgb(scene.Sky[1]);
        for (int layer = 0; layer < 2; layer++)
        {
            Color top = layer == 0 ? mid : dark, low = layer == 0 ? haze : mid; top.A = (byte)(layer == 0 ? 150 : 225); low.A = (byte)(layer == 0 ? 90 : 200);
            var fill = new LinearGradientBrush(top, low, 90);
            for (double x = -10; x < wd;)
            {
                double bw = 26 + r.NextDouble() * 44, bh = h * (layer == 0 ? 0.2 + r.NextDouble() * 0.26 : 0.08 + r.NextDouble() * 0.2);
                Put(c, new Rectangle { Width = bw, Height = bh, Fill = fill }, x, h - bh);
                if (r.NextDouble() < 0.3) Put(c, new Rectangle { Width = 2, Height = 16, Fill = fill }, x + bw / 2, h - bh - 16);
                if (layer == 1) for (int k = 0; k < 7; k++) if (r.NextDouble() < 0.55) Put(c, new Rectangle { Width = 3, Height = 3, Fill = Hex(r.NextDouble() < 0.5 ? "#B0FFD27A" : "#B06FF3FF") }, x + 5 + r.NextDouble() * (bw - 12), h - bh + 8 + r.NextDouble() * Math.Max(1, bh - 20));
                x += bw + r.NextDouble() * 8;
            }
        }
        for (int i = 0; i < 7; i++)
        {
            bool right = i % 2 == 0; double len = 40 + r.NextDouble() * 50; Color glow = Rgb(right ? "#6FF3FF" : "#FF7FD6"), clear = glow; clear.A = 0;
            var trail = new Rectangle { Width = len, Height = 2.5, RadiusX = 1, RadiusY = 1, Fill = new LinearGradientBrush(right ? clear : glow, right ? glow : clear, 0) };
            double y = h * (0.42 + r.NextDouble() * 0.3), x = r.NextDouble() * wd; Put(c, trail, x, y);
            if (!motion) continue;
            var fly = new DoubleAnimation(right ? -x - len : wd - x, right ? wd - x : -x - len, TimeSpan.FromSeconds(14 + r.NextDouble() * 14)) { RepeatBehavior = RepeatBehavior.Forever, BeginTime = TimeSpan.FromSeconds(-r.NextDouble() * 14) };
            Timeline.SetDesiredFrameRate(fly, 30); trail.RenderTransform = new TranslateTransform(); trail.RenderTransform.BeginAnimation(TranslateTransform.XProperty, fly);
        }
    }

    void Planet(Canvas c, double x, double y, double r)
    {
        var ring = new CombinedGeometry(GeometryCombineMode.Exclude, new EllipseGeometry(new Point(0, 0), r * 1.75, r * 0.42), new EllipseGeometry(new Point(0, 0), r * 1.45, r * 0.3));
        Func<bool, Path> half = front => new Path
        {
            Data = new CombinedGeometry(GeometryCombineMode.Intersect, ring, new RectangleGeometry(new Rect(-r * 2, front ? 0 : -r, r * 4, r))),
            Fill = Hex("#C8A9C4FF"), RenderTransform = new RotateTransform(-16)
        };
        Put(c, half(false), x, y);
        var ball = new Ellipse { Width = r * 2, Height = r * 2, Fill = new LinearGradientBrush(Rgb("#8FB2FF"), Rgb("#1B2A78"), 50) };
        ball.Effect = new DropShadowEffect { Color = Rgb("#5C8DFF"), BlurRadius = 50, ShadowDepth = 0, Opacity = 0.7 };
        Put(c, ball, x - r, y - r);
        Put(c, half(true), x, y);
    }

    void Sun(Canvas c, double x, double horizon, double r)
    {
        Geometry disc = new EllipseGeometry(new Point(0, 0), r, r);
        for (int i = 0; i < 7; i++)   // the classic slices, thicker toward the horizon
            disc = new CombinedGeometry(GeometryCombineMode.Exclude, disc, new RectangleGeometry(new Rect(-r, -r * 0.52 + i * r * 0.155, r * 2, 2 + i * r * 0.012)));
        var sun = new Path { Data = disc, Fill = new LinearGradientBrush(Rgb("#FFE38A"), Rgb("#FF4F8B"), 90) };
        sun.Effect = new DropShadowEffect { Color = Rgb("#FF7A5C"), BlurRadius = 60, ShadowDepth = 0, Opacity = 0.8 };
        Put(c, sun, x, horizon - r * 0.3);
    }

    void Aurora(Canvas c, double wd, double h)
    {
        string[] colors = { "#4CE0B3", "#3FB6E8", "#9B6BFF" };
        for (int n = 0; n < 3; n++)
        {
            double y = h * (0.3 + n * 0.13), tall = h * (0.34 - n * 0.05);
            var top = new List<Point>(); var bottom = new List<Point>();
            for (int i = 0; i <= 40; i++)
            {
                double x = wd * (i / 40.0 * 1.1 - 0.05), wave = Math.Sin(i * 0.22 + n * 1.9) * h * 0.08 + Math.Sin(i * 0.53 + n) * h * 0.025;
                top.Add(new Point(x, y + wave - tall)); bottom.Add(new Point(x, y + wave));
            }
            bottom.Reverse();
            Color color = Rgb(colors[n]), clear = color; clear.A = 0; color.A = 150;
            c.Children.Add(new Polygon { Points = new PointCollection(top.Concat(bottom)), Fill = new LinearGradientBrush(clear, color, 90), Effect = new BlurEffect { Radius = 26 } });
        }
    }
}
