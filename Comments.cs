using System;
using System.Diagnostics;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;

// The Comments tab and choosing a channel.
public partial class App
{
    List<Comment> comments;            // null = not loaded yet
    string commentProblem;

    async Task LoadComments()
    {
        string channel = Data.ChannelId;
        try
        {
            var got = await Data.GetComments(key, new HashSet<string>(Sets.SelectMany(v => v.Items).Select(s => s.Id)));
            if (channel != Data.ChannelId) return;
            comments = got; commentProblem = null;
        }
        catch (ApiException x) { commentProblem = "Couldn't load comments. " + x.Message; }
        catch (Exception) { commentProblem = "Couldn't load comments. Check your internet connection."; }
        ShowComments();
    }

    TextBlock Line(string text, string color, double size = 14)
    {
        return new TextBlock { Text = text, Foreground = Hex(color), FontSize = size, TextWrapping = TextWrapping.Wrap };
    }
    Button Action(string text, string name = null)
    {
        var b = new Button { Style = (Style)w.FindResource("Text"), Content = text };
        if (name != null) AutomationProperties.SetName(b, name);
        return b;
    }
    static string Ago(DateTime t)
    {
        var s = DateTime.UtcNow - t;
        if (s.TotalMinutes < 1) return "just now";
        if (s.TotalHours < 1) return (int)s.TotalMinutes + " min ago";
        if (s.TotalDays < 1) return (int)s.TotalHours + " hr ago";
        return s.TotalDays < 7 ? N((long)s.TotalDays, "day") + " ago" : t.ToLocalTime().ToString("d MMM yyyy");
    }

    void ShowComments()
    {
        var list = Get<StackPanel>("CommentList");
        list.Children.Clear();
        if (commentProblem != null) { var p = Line(commentProblem, "#FFD98A"); p.Margin = new Thickness(0, 0, 0, 20); list.Children.Add(p); }
        if (comments == null) { if (commentProblem == null) list.Children.Add(Line("Loading comments", "#C9C0F2", 20)); return; }
        if (comments.Count == 0) { list.Children.Add(Line("No comments yet. New ones show up here.", "#F4F2FF", 20)); return; }
        foreach (var c in comments) list.Children.Add(Thread(c));
    }

    UIElement Body(Comment c, string about)
    {
        bool mine = c.AuthorChannel == Data.ChannelId;
        var p = new StackPanel();
        var head = new WrapPanel();
        var who = Line(mine ? "You" : c.Author, mine ? "#FF9ADB" : "#6FF3FF", 15); who.FontWeight = FontWeights.SemiBold; who.Margin = new Thickness(0, 0, 10, 0);
        head.Children.Add(who);
        head.Children.Add(Line(Ago(c.Published) + (about == null ? "" : " on " + about), "#C9C0F2", 13));
        p.Children.Add(head);
        var text = Line(c.Text, "#F4F2FF", 16); text.Margin = new Thickness(0, 4, 0, 0);
        p.Children.Add(text);
        if (c.Likes > 0) { var l = Line(N(c.Likes, "like"), "#FF9ADB", 13); l.Margin = new Thickness(0, 4, 0, 0); p.Children.Add(l); }
        return p;
    }

    UIElement Thread(Comment c)
    {
        var p = new StackPanel { Margin = new Thickness(0, 0, 0, 30) };
        var from = Sets.FirstOrDefault(v => v.Items.Any(s => s.Id == c.VideoId));
        var about = from == null ? null : from.Items.First(s => s.Id == c.VideoId);
        p.Children.Add(Body(c, about == null ? null : ShortTitle(about.Title, from.Lead)));
        foreach (var r in c.Replies)
            p.Children.Add(new Border { BorderBrush = Hex("#664FD0"), BorderThickness = new Thickness(2, 0, 0, 0), Padding = new Thickness(14, 0, 0, 0), Margin = new Thickness(6, 12, 0, 0), Child = Body(r, null) });

        var slot = new StackPanel { Margin = new Thickness(0, 6, 0, 0) };
        p.Children.Add(slot);
        var row = new WrapPanel { Margin = new Thickness(-6, 0, 0, 0) };
        var open = Action(c.ReplyCount > c.Replies.Count ? "See all " + N(c.ReplyCount, "reply").Replace("replys", "replies") + " on YouTube" : "Open on YouTube");
        open.Click += (s, e) => Process.Start("https://www.youtube.com/watch?v=" + Uri.EscapeDataString(c.VideoId) + "&lc=" + Uri.EscapeDataString(c.Id));
        row.Children.Add(open);
        slot.Children.Add(row);
        return p;
    }

    // Saves this person's own YouTube key after checking that it works.
    async Task UseKey()
    {
        var note = Get<TextBlock>("KeyError"); var go = Get<Button>("SaveKey"); var box = Get<PasswordBox>("KeyBox");
        string k = box.Password.Trim();
        if (k == "") { note.Text = "Paste your key first."; return; }
        go.IsEnabled = false; note.Text = "Checking the key with YouTube";
        try { await Data.CheckKey(k); Data.SaveKey(k); }
        catch (ApiException x) { note.Text = x.Message; return; }
        catch (Exception) { note.Text = "Couldn't check or save the key. Check your internet connection and try again."; return; }
        finally { go.IsEnabled = true; }
        box.Clear();
        await KeyChanged(k);
    }

    async Task KeyChanged(string own)
    {
        key = own ?? Data.BuiltInKey; Data.Shared = own == null && key != null;
        comments = null; commentProblem = null; keying = false;
        if (key == null) foreach (var s in Sets.SelectMany(v => v.Items)) s.Comments = null;   // they would only go stale
        nextApi = lastApi = DateTime.MinValue;
        ShowPage(); Show();
        await Update(true);
    }

    // Counts a different channel. Never mixes two channels' numbers or comments.
    async Task UseChannel()
    {
        var note = Get<TextBlock>("ChannelError"); var go = Get<Button>("UseChannel");
        string input = Get<TextBox>("ChannelBox").Text, before = Data.ChannelId;
        if (input.Trim() == "") { note.Text = "Paste your channel link first."; return; }
        go.IsEnabled = false; note.Text = "Finding your channel";
        try { await Data.SetChannel(input, key); }
        catch (ApiException x) { note.Text = x.Message; go.IsEnabled = true; return; }
        catch (Exception) { note.Text = "YouTube isn't answering. Check your internet connection, or try again in a few minutes."; go.IsEnabled = true; return; }
        go.IsEnabled = true; note.Text = ""; choosing = false;
        if (before != Data.ChannelId)
        {
            foreach (var v in Sets) { v.Items = new List<Short>(); v.Loaded = v.Lit = false; Data.ClearCache(v); }
            shown.Clear();
            comments = null; commentProblem = null;
            nextApi = lastApi = DateTime.MinValue; message = "Getting your numbers";
            Show(); ShowComments();
        }
        ShowPage();
        await Update(true);
    }
}
