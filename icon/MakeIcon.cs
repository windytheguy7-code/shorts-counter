// Draws the app icon and packs every size into app.ico.
using System; using System.Collections.Generic; using System.IO; using System.Linq; using System.Windows; using System.Windows.Media; using System.Windows.Media.Imaging;
class MakeIcon {
  static Color C(string h) { return (Color)ColorConverter.ConvertFromString(h); }
  static Brush B(string h) { return new SolidColorBrush(C(h)); }
  static Brush Down(params string[] c) { return new LinearGradientBrush(new GradientStopCollection(c.Select((h, i) => new GradientStop(C(h), i / (double)(c.Length - 1)))), 90); }
  static Geometry Poly(string p) { return Geometry.Parse("M " + p + " Z"); }
  static void Window(DrawingContext d, double x, double y, double w, double h, bool glow) {
    if (glow) d.DrawRoundedRectangle(new RadialGradientBrush(C("#906FF3FF"), C("#006FF3FF")), null, new Rect(x - w * .6, y - h * .6, w * 2.2, h * 2.2), 4, 4);
    d.DrawRectangle(B("#8FF7FF"), null, new Rect(x, y, w, h)); }
  static void Draw(DrawingContext d, int size) {
    bool small = size <= 32;
    var tile = new RectangleGeometry(small ? new Rect(0, 0, 256, 256) : new Rect(4, 4, 248, 248), 58, 58);
    d.PushClip(tile);
    d.DrawRectangle(small ? Down("#6A33C9", "#9A2FB0", "#E0489F", "#FF7FB0") : Down("#170A45", "#4B1A8C", "#B12F9C", "#FF6FA8"), null, new Rect(0, 0, 256, 256));
    // sunset disc
    Geometry sun = new EllipseGeometry(new Point(128, 158), 92, 92);
    if (!small) for (int i = 0; i < 5; i++) sun = new CombinedGeometry(GeometryCombineMode.Exclude, sun, new RectangleGeometry(new Rect(0, 128 + i * 20, 256, 4 + i * 1.5)));
    d.DrawGeometry(Down("#FFE58C", "#FF9A6B", "#FF4F93"), null, sun);
    if (!small) {
      foreach (var s in new[] { new[] { 44.0, 58 }, new[] { 200, 44.0 }, new[] { 72, 30.0 }, new[] { 222, 84.0 } }) d.DrawEllipse(Brushes.White, null, new Point(s[0], s[1]), 2.6, 2.6);
      d.DrawGeometry(B("#3A1478"), null, Poly("10,222 10,164 46,164 46,148 70,148 70,222")); d.DrawGeometry(B("#3A1478"), null, Poly("190,222 190,156 216,156 216,176 250,176 250,222"));
      foreach (var q in new[] { new[] { 24.0, 180 }, new[] { 52, 164.0 }, new[] { 52, 190.0 }, new[] { 200, 172.0 }, new[] { 226, 194.0 } }) d.DrawRectangle(B("#FFD27A"), null, new Rect(q[0], q[1], 8, 8));
    }
    // the tower
    var edge = new Pen(B("#FF9BE0"), small ? 0 : 4) { LineJoin = PenLineJoin.Round };
    if (small) {
      d.DrawRectangle(B("#12083A"), null, new Rect(64, 40, 128, 192)); d.DrawRectangle(B("#12083A"), null, new Rect(118, 14, 20, 30));
      int cols = 2, rows = size <= 20 ? 3 : 3; double w = 36, h = 32;
      for (int r = 0; r < rows; r++) for (int c = 0; c < cols; c++) Window(d, 80 + c * 60, 64 + r * 50, w, h, false);
    } else {
      d.DrawLine(new Pen(B("#FF9BE0"), 5), new Point(118, 26), new Point(118, 56)); d.DrawEllipse(new RadialGradientBrush(C("#FFFF5C7A"), C("#00FF5C7A")), null, new Point(118, 25), 16, 16); d.DrawEllipse(B("#FF6B86"), null, new Point(118, 25), 6, 6);
      d.DrawGeometry(B("#5A35BD"), edge, Poly("74,70 94,54 188,54 168,70")); d.DrawGeometry(Down("#45249C", "#1E0D55"), edge, Poly("168,70 188,54 188,224 168,224")); d.DrawGeometry(Down("#25125F", "#0E062C"), edge, Poly("74,70 168,70 168,224 74,224"));
      for (int r = 0; r < 5; r++) for (int c = 0; c < 3; c++) if (!(r == 0 && c == 2)) Window(d, 87 + c * 26, 84 + r * 26, 16, 15, true); else d.DrawRectangle(B("#3D2A80"), null, new Rect(87 + c * 26, 84, 16, 15));
    }
    d.DrawRectangle(B("#12083A"), null, new Rect(0, 222, 256, 40)); d.DrawRectangle(B("#6FF3FF"), null, new Rect(0, small ? 216 : 220, 256, small ? 40 : 5));
    d.Pop();
    if (!small) d.DrawGeometry(null, new Pen(Down("#80FFFFFF", "#20FFFFFF"), 4), new RectangleGeometry(new Rect(6, 6, 244, 244), 56, 56));
  }
  static byte[] Png(int size) { int over = 4; var v = new DrawingVisual(); using (var d = v.RenderOpen()) { d.PushTransform(new ScaleTransform(size * over / 256.0, size * over / 256.0)); Draw(d, size); d.Pop(); }
    var big = new RenderTargetBitmap(size * over, size * over, 96, 96, PixelFormats.Pbgra32); big.Render(v);
    var s = new DrawingVisual(); RenderOptions.SetBitmapScalingMode(s, BitmapScalingMode.Fant); using (var d = s.RenderOpen()) d.DrawImage(big, new Rect(0, 0, size, size));
    var o = new RenderTargetBitmap(size, size, 96, 96, PixelFormats.Pbgra32); o.Render(s); var e = new PngBitmapEncoder(); e.Frames.Add(BitmapFrame.Create(o)); using (var m = new MemoryStream()) { e.Save(m); return m.ToArray(); } }
  [STAThread] static void Main(string[] a) { int[] sizes = { 16, 20, 24, 32, 40, 48, 64, 128, 256 }; var png = sizes.Select(Png).ToArray();
    using (var w = new BinaryWriter(File.Create("app.ico"))) { w.Write((short)0); w.Write((short)1); w.Write((short)sizes.Length); int at = 6 + 16 * sizes.Length;
      for (int i = 0; i < sizes.Length; i++) { byte s = (byte)(sizes[i] == 256 ? 0 : sizes[i]); w.Write(s); w.Write(s); w.Write((short)0); w.Write((short)1); w.Write((short)32); w.Write(png[i].Length); w.Write(at); at += png[i].Length; }
      foreach (var p in png) w.Write(p); }
    File.WriteAllBytes("icon.png", png.Last());
    // a sheet for checking: real size on dark and light taskbars, and enlarged
    var v = new DrawingVisual(); RenderOptions.SetBitmapScalingMode(v, BitmapScalingMode.NearestNeighbor); using (var d = v.RenderOpen()) { d.DrawRectangle(B("#202020"), null, new Rect(0, 0, 900, 200)); d.DrawRectangle(B("#F0F0F0"), null, new Rect(0, 200, 900, 90)); d.DrawRectangle(B("#202020"), null, new Rect(0, 290, 900, 280)); double x = 20;
      Func<byte[], BitmapSource> img = q => BitmapFrame.Create(new MemoryStream(q), BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
      foreach (int i in new[] { 0, 2, 3, 5 }) { d.DrawImage(img(png[i]), new Rect(x, 20, 160, 160)); x += 180; } x = 20; foreach (int i in new[] { 0, 2, 3, 5, 6 }) { d.DrawImage(img(png[i]), new Rect(x, 212, sizes[i], sizes[i])); x += 90; } d.DrawImage(img(png[8]), new Rect(20, 302, 256, 256)); d.DrawImage(img(png[7]), new Rect(300, 302, 128, 128)); x = 460; foreach (int i in new[] { 0, 2, 3, 5 }) { d.DrawImage(img(png[i]), new Rect(x, 330, sizes[i], sizes[i])); x += 70; } }
    var sh = new RenderTargetBitmap(900, 570, 96, 96, PixelFormats.Pbgra32); sh.Render(v); var en = new PngBitmapEncoder(); en.Frames.Add(BitmapFrame.Create(sh)); using (var f = File.Create(a[0])) en.Save(f); } }
