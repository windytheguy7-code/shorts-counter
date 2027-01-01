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
    public bool HideBuildings { get; set; }
    public string ShortsLight { get; set; }    // "#RRGGBB", "rainbow", or null for the usual color
    public string VideosLight { get; set; }
    public Settings() { Background = "neon"; Dim = 0.45; }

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
    public static void FixPath() { try { if (On) On = true; } catch (Exception) { } }   // the exe may have been moved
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

    bool OnPicture { get { return Get<Image>("Photo").Source != null; } }

    static readonly string[] Lights = { "#6FF3FF", "#FFD27A", "#FF7FD6", "#7CFF9B", "#FF6B6B", "#B48CFF", "#FFFFFF", "rainbow" };
    static readonly string[] LightNames = { "Blue", "Gold", "Pink", "Green", "Red", "Purple", "White", "Rainbow" };

    string LightOf(VideoSet v)
    {
        string c = v == shorts ? settings.ShortsLight : settings.VideosLight;
        return c != null && (c == "rainbow" || System.Text.RegularExpressions.Regex.IsMatch(c, "^#[0-9A-Fa-f]{6}$")) ? c : v.Light;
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
        var towers = Get<CheckBox>("ShowBuildings");
        RoutedEventHandler flipTowers = (s, e) => { if (settingUp) return; settings.HideBuildings = towers.IsChecked != true; settings.Save(); ShowStreet(); };
        towers.Checked += flipTowers; towers.Unchecked += flipTowers;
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
        Get<CheckBox>("ShowBuildings").IsChecked = !settings.HideBuildings;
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
        DrawFloor(); DrawSky();
    }

    void DrawSky()
    {
        var c = Get<Canvas>("SkyArt"); double wd = c.ActualWidth, h = c.ActualHeight;
        c.Children.Clear();
        if (wd < 1 || h < 1) return;
        if (scene.Id == "space") { Stars(c, wd, h, 170); Planet(c, wd * 0.8, h * 0.36, Math.Min(74, h * 0.2)); }
        if (scene.Id == "aurora") { Stars(c, wd, h * 0.7, 70); Aurora(c, wd, h); }
        if (scene.Id == "sun") { Stars(c, wd, h * 0.4, 40); Sun(c, wd * 0.72, h, Math.Min(h * 0.62, wd * 0.24)); }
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
