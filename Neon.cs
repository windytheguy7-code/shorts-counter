using System; using System.Collections.Generic; using System.Linq; using System.Windows; using System.Windows.Media;
namespace Ui {
// A dot-matrix sign: every character is 5 x 7 little lamps.
public class Led : FrameworkElement {
  public static readonly DependencyProperty TextProperty = DependencyProperty.Register("Text", typeof(string), typeof(Led), new FrameworkPropertyMetadata("", FrameworkPropertyMetadataOptions.AffectsMeasure | FrameworkPropertyMetadataOptions.AffectsRender));
  public static readonly DependencyProperty LampProperty = DependencyProperty.Register("Lamp", typeof(Brush), typeof(Led), new FrameworkPropertyMetadata(Brushes.White, FrameworkPropertyMetadataOptions.AffectsRender));
  public static readonly DependencyProperty OffProperty = DependencyProperty.Register("Off", typeof(Brush), typeof(Led), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));
  public static readonly DependencyProperty PitchProperty = DependencyProperty.Register("Pitch", typeof(double), typeof(Led), new FrameworkPropertyMetadata(8.0, FrameworkPropertyMetadataOptions.AffectsMeasure));
  public string Text { get { return (string)GetValue(TextProperty); } set { SetValue(TextProperty, value); } }
  public Brush Lamp { get { return (Brush)GetValue(LampProperty); } set { SetValue(LampProperty, value); } }
  public Brush Off { get { return (Brush)GetValue(OffProperty); } set { SetValue(OffProperty, value); } }
  public double Fit { get; set; }   // widest it may get; long numbers use smaller lamps
  double Size_() { double p = PitchSet; return Fit > 0 ? Math.Min(p, Fit / Columns()) : p; }
  double PitchSet { get { return (double)GetValue(PitchProperty); } }
  public double Pitch { get { return (double)GetValue(PitchProperty); } set { SetValue(PitchProperty, value); } }
  static readonly Dictionary<char, string> Font = new Dictionary<char, string> {
    {'0',"01110 10001 10011 10101 11001 10001 01110"},{'1',"00100 01100 00100 00100 00100 00100 01110"},{'2',"01110 10001 00001 00110 01000 10000 11111"},{'3',"11110 00001 00001 01110 00001 00001 11110"},
    {'4',"00010 00110 01010 10010 11111 00010 00010"},{'5',"11111 10000 11110 00001 00001 10001 01110"},{'6',"00110 01000 10000 11110 10001 10001 01110"},{'7',"11111 00001 00010 00100 01000 01000 01000"},
    {'8',"01110 10001 10001 01110 10001 10001 01110"},{'9',"01110 10001 10001 01111 00001 00010 01100"},{',',"00 00 00 00 01 01 10"},{'.',"0 0 0 0 0 0 1"},{' ',"00 00 00 00 00 00 00"},{'\u2013',"000 000 000 111 000 000 000"},{'\u2026',"00000 00000 00000 00000 00000 00000 10101"} };
  IEnumerable<string[]> Glyphs() { foreach (char c in Text ?? "") { string g; yield return (Font.TryGetValue(c, out g) ? g : Font[' ']).Split(' '); } }
  int Columns() { return Math.Max(1, Glyphs().Sum(g => g[0].Length + 1) - 1); }
  protected override Size MeasureOverride(Size s) { return new Size(Columns() * Size_(), 7 * Size_()); }
  protected override void OnRender(DrawingContext d) { double Pitch = Size_(), r = Pitch * 0.4; int x = 0, total = Columns();
    var lit = new HashSet<int>(); foreach (var g in Glyphs()) { for (int row = 0; row < 7; row++) for (int c = 0; c < g[row].Length; c++) if (g[row][c] == '1') lit.Add((x + c) * 7 + row); x += g[0].Length + 1; }
    for (int c = 0; c < total; c++) for (int row = 0; row < 7; row++) { var b = lit.Contains(c * 7 + row) ? Lamp : Off; if (b != null) d.DrawEllipse(b, null, new Point((c + 0.5) * Pitch, (row + 0.5) * Pitch), r, r); } }
}}
