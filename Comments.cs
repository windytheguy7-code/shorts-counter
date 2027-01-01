using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;

// The Comments tab and the Connect YouTube window.
public partial class App
{
    List<Comment> comments;            // null = not loaded yet
    string commentProblem;
    string openReply, draft = "";      // the conversation being answered
    bool sending;
    readonly List<KeyValuePair<string, Comment>> sent = new List<KeyValuePair<string, Comment>>();

    bool Connected { get { return key != null || Data.SignedIn; } }
    string ReadKey { get { return Data.SignedIn ? null : key; } }   // the sign-in wins over the key

    bool CanRead { get { return Data.CanReply || key != null; } }

    async Task LoadComments()
    {
        string channel = Data.ChannelId;
        try
        {
            var got = await Data.GetComments(Data.CanReply ? null : key, new HashSet<string>(shorts.Select(s => s.Id)));
            if (channel != Data.ChannelId) return;
            // YouTube can take a moment to list a new reply, so keep showing it until it does.
            sent.RemoveAll(p => p.Value.Published < DateTime.UtcNow.AddMinutes(-10));
            foreach (var p in sent)
            {
                var t = got.FirstOrDefault(c => c.Id == p.Key);
                if (t != null && t.Replies.All(r => r.Id != p.Value.Id) && t.ReplyCount <= t.Replies.Count) { t.Replies.Add(p.Value); t.ReplyCount++; }
            }
            comments = got; commentProblem = null;
        }
        catch (ApiException x) { commentProblem = "Couldn't load comments. " + x.Message; }
        catch (Exception) { commentProblem = "Couldn't load comments. Check your internet connection."; }
        // Redrawing would interrupt typing, so wait until the reply box closes.
        if (openReply == null) ShowComments();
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
        if (!CanRead)
        {
            list.Children.Add(Line("Turn on comments to read and answer them here.", "#F4F2FF", 20));
            var why = Line("Google calls this permission managing your YouTube account. Shorts Counter only uses it to read comments and post the replies you write.", "#C9C0F2"); why.Margin = new Thickness(0, 8, 0, 0);
            list.Children.Add(why);
            var b = new Button { Style = (Style)w.FindResource("Neon"), Content = "Turn on comments", HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 16, 0, 0) };
            b.Click += async (s, e) => { if (Connect(true)) await Update(true); };
            list.Children.Add(b);
            return;
        }
        if (commentProblem != null) { var p = Line(commentProblem, "#FFD98A"); p.Margin = new Thickness(0, 0, 0, 20); list.Children.Add(p); }
        if (comments == null) { if (commentProblem == null) list.Children.Add(Line("Loading comments", "#C9C0F2", 20)); return; }
        if (comments.Count == 0) { list.Children.Add(Line("No comments on your Shorts yet. New ones show up here.", "#F4F2FF", 20)); return; }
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
        var about = shorts.FirstOrDefault(s => s.Id == c.VideoId);
        p.Children.Add(Body(c, about == null ? null : ShortTitle(about.Title)));
        foreach (var r in c.Replies)
            p.Children.Add(new Border { BorderBrush = Hex("#664FD0"), BorderThickness = new Thickness(2, 0, 0, 0), Padding = new Thickness(14, 0, 0, 0), Margin = new Thickness(6, 12, 0, 0), Child = Body(r, null) });

        var slot = new StackPanel { Margin = new Thickness(0, 6, 0, 0) };
        p.Children.Add(slot);
        if (openReply == c.Id) { ReplyBox(c, slot); return p; }

        var row = new WrapPanel { Margin = new Thickness(-6, 0, 0, 0) };
        var reply = Action("Reply", "Reply to " + c.Author);
        reply.Click += async (s, e) =>
        {
            if (sending) return;
            if (!Data.CanReply) { if (Connect(true)) await Update(true); return; }
            if (openReply != null && draft.Trim() != "")
            {
                if (MessageBox.Show(w, "You have an unsent reply. Discard it and start this one?", "Shorts Counter", MessageBoxButton.OKCancel) != MessageBoxResult.OK) return;
            }
            openReply = c.Id; draft = "";
            ShowComments();
        };
        row.Children.Add(reply);
        var open = Action(c.ReplyCount > c.Replies.Count ? "See all " + N(c.ReplyCount, "reply").Replace("replys", "replies") + " on YouTube" : "Open on YouTube");
        open.Click += (s, e) => Data.OpenUrl("https://www.youtube.com/watch?v=" + Uri.EscapeDataString(c.VideoId) + "&lc=" + Uri.EscapeDataString(c.Id));
        row.Children.Add(open);
        slot.Children.Add(row);
        return p;
    }

    void ReplyBox(Comment c, StackPanel slot)
    {
        var box = new TextBox
        {
            Text = draft, AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MinHeight = 74, MaxHeight = 200, MaxLength = 10000, FontSize = 16, Padding = new Thickness(10, 8, 10, 8),
            Background = Hex("#160B3D"), Foreground = Hex("#F4F2FF"), CaretBrush = Hex("#6FF3FF"), BorderBrush = Hex("#996FF3FF"),
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto, SpellCheck = { IsEnabled = true }
        };
        AutomationProperties.SetName(box, "Your reply to " + c.Author);
        var note = Line("Posts publicly as " + Data.Account.Channel + ".", "#C9C0F2", 13); note.Margin = new Thickness(0, 6, 0, 8);
        var send = new Button { Style = (Style)w.FindResource("Neon"), Content = "Send reply", Margin = new Thickness(0, 0, 8, 0), IsEnabled = draft.Trim() != "" };
        var cancel = Action("Cancel");
        box.TextChanged += (s, e) => { draft = box.Text; send.IsEnabled = !sending && draft.Trim() != ""; };
        cancel.Click += (s, e) => { openReply = null; draft = ""; ShowComments(); };
        send.Click += async (s, e) =>
        {
            if (sending || box.Text.Trim() == "") return;
            sending = true; send.IsEnabled = cancel.IsEnabled = false; box.IsReadOnly = true;
            note.Text = "Sending"; note.Foreground = Hex("#C9C0F2");
            string problem;
            try
            {
                var r = await Data.SendReply(c.Id, box.Text.Trim());
                sent.Add(new KeyValuePair<string, Comment>(c.Id, r));
                // The list may have been refreshed while this box was open.
                var now = comments.FirstOrDefault(x => x.Id == c.Id);
                if (now != null && now.Replies.All(x => x.Id != r.Id)) { now.Replies.Add(r); now.ReplyCount++; }
                openReply = null; draft = ""; sending = false;
                ShowComments();
                return;
            }
            catch (ApiException x) { problem = "Your reply wasn't sent. " + x.Message; }
            catch (Exception) { problem = "The connection dropped, so your reply may or may not have been sent. Check on YouTube before you send it again."; }
            sending = false; box.IsReadOnly = false; send.IsEnabled = cancel.IsEnabled = true;
            note.Text = problem; note.Foreground = Hex("#FFD98A");
        };
        slot.Children.Add(box); slot.Children.Add(note);
        var row = new StackPanel { Orientation = Orientation.Horizontal };
        row.Children.Add(send); row.Children.Add(cancel);
        slot.Children.Add(row);
        box.Loaded += (s, e) => { box.Focus(); slot.BringIntoView(); };
    }

    // Returns true when the connection changed.
    bool Connect(bool forComments = false)
    {
        string before = Data.ChannelId;
        bool changed = ConnectWindow(forComments);
        if (before != Data.ChannelId)   // never mix two channels' numbers, comments or drafts
        {
            shorts = new List<Short>(); Data.ClearCache(); shown.Clear(); lit = false;
            comments = null; commentProblem = null; sent.Clear(); openReply = null; draft = "";
            message = "Getting your numbers";
            Show(); ShowComments();
        }
        if (changed) nextApi = lastApi = DateTime.MinValue;
        ShowPage();
        return changed;
    }

    bool ConnectWindow(bool forComments)
    {
        var d = (Window)Load("Connect.xaml"); d.Owner = w;
        Func<string, Button> button = n => (Button)d.FindName(n);
        var box = (PasswordBox)d.FindName("Key"); var err = (TextBlock)d.FindName("Error"); var file = (TextBlock)d.FindName("File");
        var client = Data.Client ?? (Data.Account != null && Data.Account.ClientId != null ? Data.Account : null); var stop = new CancellationTokenSource();
        button("SignIn").IsEnabled = client != null;
        if (Data.Shared)
        {
            foreach (var n in new[] { "Setup", "Choose", "KeyPart" }) ((UIElement)d.FindName(n)).Visibility = Visibility.Collapsed;
            ((TextBlock)d.FindName("Heading")).Text = forComments ? "Turn on comments" : Data.SignedIn ? "Your YouTube connection" : "Sign in with your YouTube account";
            ((TextBlock)d.FindName("Intro")).Text = forComments ? "Sign in again and allow the extra permission. Pick the same channel."
                : "Your browser opens Google's sign-in page. Shorts Counter never sees your password, and your numbers stay on this PC.";
            if (Data.SignedIn && !forComments) button("SignIn").Content = "Switch channel";
        }
        if (Data.Shared && !Data.SignedIn) file.Text = "";
        else if (client != null) file.Text = Data.SignedIn ? "Signed in as " + Data.Account.Channel + "." : "Your Google file is saved. Just sign in.";
        button("SignOut").Visibility = Data.SignedIn ? Visibility.Visible : Visibility.Collapsed;
        button("RemoveKey").Visibility = key != null ? Visibility.Visible : Visibility.Collapsed;
        button("OpenApi").Click += (s, e) => Data.OpenUrl("https://console.cloud.google.com/apis/library/youtube.googleapis.com");
        button("OpenAudience").Click += (s, e) => Data.OpenUrl("https://console.cloud.google.com/auth/audience");
        button("OpenClients").Click += (s, e) => Data.OpenUrl("https://console.cloud.google.com/auth/clients");
        button("Choose").Click += (s, e) =>
        {
            var f = new Microsoft.Win32.OpenFileDialog { Title = "Choose your Google client file", Filter = "Google client file (*.json)|*.json" };
            if (f.ShowDialog(d) != true) return;
            try { client = Data.ReadClientFile(f.FileName); file.Text = "File ready. Now sign in."; err.Text = ""; button("SignIn").IsEnabled = true; }
            catch (ApiException x) { err.Text = x.Message; }
        };
        button("SignIn").Click += async (s, e) =>
        {
            button("SignIn").IsEnabled = false; err.Text = "Finish signing in with Google in your browser.";
            try { await Data.SignIn(client, forComments || !Data.Shared || Data.CanReply, stop.Token); if (d.IsVisible) { d.DialogResult = true; w.Activate(); } return; }
            catch (OperationCanceledException) { if (stop.IsCancellationRequested) return; err.Text = "Google took too long to answer. Try again."; }
            catch (ApiException x) { err.Text = x.Message; }
            catch (Exception) { err.Text = "Couldn't finish signing in. Check your internet connection and try again."; }
            button("SignIn").IsEnabled = true; d.Activate();
        };
        button("SignOut").Click += async (s, e) => { button("SignOut").IsEnabled = false; await Data.SignOut(); comments = null; openReply = null; draft = ""; if (d.IsVisible) d.DialogResult = true; };
        button("RemoveKey").Click += (s, e) => { Data.SaveKey(null); key = null; d.DialogResult = true; };
        button("SaveKey").Click += async (s, e) =>
        {
            var k = box.Password.Trim();
            if (k == "") { err.Text = "Paste your API key first."; return; }
            button("SaveKey").IsEnabled = false; err.Text = "Checking the key with YouTube";
            try { await Data.FromApi(k); if (d.IsVisible) { Data.SaveKey(k); key = k; d.DialogResult = true; } }
            catch (ApiException x) { err.Text = "That key didn't work. YouTube said: " + x.Message; }
            catch (Exception) { err.Text = "Couldn't check or save the key. Check your internet connection and try again."; }
            button("SaveKey").IsEnabled = true;
        };
        d.Closed += (s, e) => stop.Cancel();
        return d.ShowDialog() == true;
    }
}
