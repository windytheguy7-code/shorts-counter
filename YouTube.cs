using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using Json = System.Collections.Generic.Dictionary<string, object>;

public class Account
{
    public string ClientId { get; set; }
    public string ClientSecret { get; set; }
    public string Refresh { get; set; }      // null = signed out, but the Google setup is remembered
    public string Channel { get; set; }
    public string ChannelId { get; set; }
    public string Scope { get; set; }
}

public class Comment
{
    public string Id, Author, AuthorChannel, Text, VideoId;
    public DateTime Published;
    public long Likes, ReplyCount;
    public List<Comment> Replies = new List<Comment>();
}

// Google sign-in, reading comments and sending replies.
public static partial class Data
{
    // View totals need read-only access. Google has no narrower permission for comments than "manage".
    const string ReadScope = "https://www.googleapis.com/auth/youtube.readonly", FullScope = "https://www.googleapis.com/auth/youtube.force-ssl";
    static string savedChannel;   // channel.txt: counts a channel without signing in
    public static string ChannelId { get { return Account != null && Account.ChannelId != null ? Account.ChannelId : savedChannel; } }
    public static bool CanReply { get { return SignedIn && (Account.Scope == null || Account.Scope == FullScope); } }

    // The public version carries its Google client inside the exe, so people only have to sign in.
    public static Account Client = BuiltInClient();
    public static bool Shared { get { return Client != null; } }
    static Account BuiltInClient()
    {
        using (var s = typeof(Data).Assembly.GetManifestResourceStream("client.json"))
            return s == null ? null : ParseClient(new StreamReader(s).ReadToEnd());
    }
    public static string AuthUrl = "https://accounts.google.com/o/oauth2/v2/auth";
    public static string TokenUrl = "https://oauth2.googleapis.com/token";
    public static string RevokeUrl = "https://oauth2.googleapis.com/revoke";
    public static Action<string> OpenUrl = u => Process.Start(u);

    public static Account Account;
    public static bool SignedIn { get { return Account != null && Account.Refresh != null; } }
    static string accessToken; static DateTime accessExpires;
    static string AccountFile { get { return System.IO.Path.Combine(Dir, "account.bin"); } }

    public static void LoadAccount()
    {
        try { savedChannel = File.ReadAllText(System.IO.Path.Combine(Dir, "channel.txt")).Trim(); if (!savedChannel.StartsWith("UC")) savedChannel = null; }
        catch (Exception) { savedChannel = null; }
        try
        {
            var b = ProtectedData.Unprotect(File.ReadAllBytes(AccountFile), null, DataProtectionScope.CurrentUser);
            Account = new JavaScriptSerializer().Deserialize<Account>(Encoding.UTF8.GetString(b));
        }
        catch (Exception) { Account = null; }
    }
    static void SaveAccount()
    {
        Directory.CreateDirectory(Dir);
        File.WriteAllBytes(AccountFile, ProtectedData.Protect(Encoding.UTF8.GetBytes(new JavaScriptSerializer().Serialize(Account)), null, DataProtectionScope.CurrentUser));
    }

    // Reads the file downloaded from Google Cloud. Only the id and secret are used, never its web addresses.
    public static Account ReadClientFile(string path)
    {
        string text;
        try { text = File.ReadAllText(path); } catch (Exception) { text = ""; }
        return ParseClient(text);
    }
    static Account ParseClient(string text)
    {
        Json d;
        try { d = (Json)new JavaScriptSerializer().DeserializeObject(text); }
        catch (Exception) { throw new ApiException("That file couldn't be read. Choose the JSON file you downloaded from Google Cloud."); }
        if (d != null && d.ContainsKey("web")) throw new ApiException("That file is for a web app. In Google Cloud, create a client with the type Desktop app.");
        if (d == null || !d.ContainsKey("installed")) throw new ApiException("That isn't a Google client file. Choose the JSON file you downloaded from Google Cloud.");
        var i = (Json)d["installed"];
        return new Account { ClientId = (string)i["client_id"], ClientSecret = i.ContainsKey("client_secret") ? (string)i["client_secret"] : "" };
    }

    static string Url64(byte[] b) { return Convert.ToBase64String(b).TrimEnd('=').Replace('+', '-').Replace('/', '_'); }
    static string Random()
    {
        var b = new byte[32];
        using (var r = RandomNumberGenerator.Create()) r.GetBytes(b);
        return Url64(b);
    }

    public static async Task SignIn(Account client, bool comments, CancellationToken cancel)
    {
        string Scope = comments ? FullScope : ReadScope;
        string verifier = Random(), state = Random(), challenge, code;
        using (var sha = SHA256.Create()) challenge = Url64(sha.ComputeHash(Encoding.ASCII.GetBytes(verifier)));
        var probe = new TcpListener(IPAddress.Loopback, 0); probe.Start();
        int port = ((IPEndPoint)probe.LocalEndpoint).Port; probe.Stop();
        string redirect = "http://127.0.0.1:" + port + "/";

        using (var listener = new HttpListener())
        {
            listener.Prefixes.Add(redirect); listener.Start();
            using (cancel.Register(() => listener.Abort()))
            {
                OpenUrl(AuthUrl + "?response_type=code&access_type=offline&prompt=" + Uri.EscapeDataString("consent select_account")
                    + "&client_id=" + Uri.EscapeDataString(client.ClientId) + "&redirect_uri=" + Uri.EscapeDataString(redirect)
                    + "&scope=" + Uri.EscapeDataString(Scope) + "&state=" + state + "&code_challenge_method=S256&code_challenge=" + challenge);
                code = await WaitForCode(listener, state, cancel);
            }
        }

        var t = await Token(new Dictionary<string, string> {
            { "grant_type", "authorization_code" }, { "code", code }, { "redirect_uri", redirect }, { "code_verifier", verifier },
            { "client_id", client.ClientId }, { "client_secret", client.ClientSecret } });
        if (!t.ContainsKey("scope") || !((string)t["scope"]).Split(' ').Contains(Scope) || !t.ContainsKey("refresh_token"))
            throw new ApiException("Google didn't give the app permission to see your channel. Sign in again and allow the YouTube permission.");

        string access = (string)t["access_token"], refresh = (string)t["refresh_token"], name = null;
        foreach (Json c in (IEnumerable)Items(await Send("channels?part=snippet&mine=true", null, access, null)))
        {
            name = (string)((Json)c["snippet"])["title"];
            cancel.ThrowIfCancellationRequested();
            accessToken = access; accessExpires = Expiry(t);
            Account = new Account { ClientId = client.ClientId, ClientSecret = client.ClientSecret, Refresh = refresh, Channel = name, ChannelId = (string)c["id"], Scope = Scope };
            SaveAccount();
            return;
        }
        await Revoke(refresh);
        throw new ApiException("That Google account has no YouTube channel. Sign in again with the one you post from.");
    }

    static async Task<string> WaitForCode(HttpListener listener, string state, CancellationToken cancel)
    {
        while (true)
        {
            HttpListenerContext c;
            try { c = await listener.GetContextAsync(); }
            catch (Exception) { cancel.ThrowIfCancellationRequested(); throw; }
            var q = c.Request.QueryString;
            bool ours = q["state"] == state && (q["code"] != null || q["error"] != null);
            var html = Encoding.UTF8.GetBytes("<!doctype html><meta charset=utf-8><title>Shorts Counter</title><body style='background:#0B0726;color:#F4F2FF;font:20px Bahnschrift,sans-serif;padding:60px'>"
                + (!ours ? "Nothing to see here." : q["code"] != null ? "Google sent you back. You can close this page and return to Shorts Counter." : "Sign-in was cancelled. You can close this page."));
            c.Response.StatusCode = ours ? 200 : 404;
            c.Response.ContentType = "text/html; charset=utf-8";
            try { await c.Response.OutputStream.WriteAsync(html, 0, html.Length); c.Response.Close(); } catch (Exception) { }
            if (!ours) continue;
            if (q["code"] == null) throw new ApiException("Google sign-in was cancelled.");
            return q["code"];
        }
    }

    static DateTime Expiry(Json t) { return DateTime.UtcNow.AddSeconds(Convert.ToInt32(t["expires_in"]) - 60); }

    static async Task<Json> Token(Dictionary<string, string> form)
    {
        using (var res = await Http.PostAsync(TokenUrl, new FormUrlEncodedContent(form)))
        {
            var body = await res.Content.ReadAsStringAsync();
            Json d = null;
            try { d = (Json)new JavaScriptSerializer().DeserializeObject(body); } catch (Exception) { }
            if (res.IsSuccessStatusCode && d != null) return d;
            string err = d != null && d.ContainsKey("error") ? d["error"] as string : null;
            if (err == "invalid_grant" && form["grant_type"] == "refresh_token")
            {
                Account.Refresh = null; accessToken = null; SaveAccount();
                throw new ApiException("Your Google sign-in has expired. Choose Connect YouTube to sign in again.");
            }
            throw new ApiException("Google sign-in didn't work (" + (err ?? "error " + (int)res.StatusCode) + ").");
        }
    }

    static async Task<string> AccessToken()
    {
        if (!SignedIn) throw new ApiException("Sign in with Google first.");
        if (accessToken == null || DateTime.UtcNow >= accessExpires)
        {
            var t = await Token(new Dictionary<string, string> { { "grant_type", "refresh_token" }, { "refresh_token", Account.Refresh },
                { "client_id", Account.ClientId }, { "client_secret", Account.ClientSecret } });
            accessToken = (string)t["access_token"]; accessExpires = Expiry(t);
        }
        return accessToken;
    }

    static async Task Revoke(string token)
    {
        try { (await Http.PostAsync(RevokeUrl, new FormUrlEncodedContent(new Dictionary<string, string> { { "token", token } }))).Dispose(); }
        catch (Exception) { }
    }
    public static async Task SignOut()
    {
        string r = Account.Refresh;
        Account.Refresh = Account.Channel = Account.ChannelId = null; accessToken = null; SaveAccount(); ClearCache();
        await Revoke(r);
    }

    static object Items(Json d) { return d.ContainsKey("items") ? d["items"] : new object[0]; }

    public const int CommentPages = 4;   // 50 conversations each
    public static async Task<List<Comment>> GetComments(string key, ICollection<string> videoIds)
    {
        var list = new List<Comment>(); string page = null;
        for (int n = 0; n < CommentPages; n++)
        {
            var d = await Api("commentThreads?part=snippet,replies&order=time&textFormat=plainText&maxResults=50&allThreadsRelatedToChannelId=" + ChannelId
                + (page == null ? "" : "&pageToken=" + Uri.EscapeDataString(page)), key);
            foreach (Json t in (IEnumerable)Items(d))
            {
                var sn = (Json)t["snippet"];
                if (!sn.ContainsKey("videoId") || !videoIds.Contains((string)sn["videoId"])) continue;
                var c = ParseComment((Json)sn["topLevelComment"]);
                c.VideoId = (string)sn["videoId"];
                c.ReplyCount = Convert.ToInt64(sn["totalReplyCount"]);
                if (t.ContainsKey("replies"))
                    foreach (Json r in (IEnumerable)((Json)t["replies"])["comments"]) c.Replies.Add(ParseComment(r));
                c.Replies = c.Replies.OrderBy(r => r.Published).ToList();
                list.Add(c);
            }
            if (!d.ContainsKey("nextPageToken")) break;
            page = (string)d["nextPageToken"];
        }
        return list;
    }

    static Comment ParseComment(Json d)
    {
        var s = (Json)d["snippet"];
        return new Comment
        {
            Id = (string)d["id"], Author = s.ContainsKey("authorDisplayName") ? (string)s["authorDisplayName"] : "Unknown",
            AuthorChannel = s.ContainsKey("authorChannelId") ? (string)((Json)s["authorChannelId"])["value"] : null,
            Text = (string)(s.ContainsKey("textOriginal") ? s["textOriginal"] : s["textDisplay"]),
            Likes = s.ContainsKey("likeCount") ? Convert.ToInt64(s["likeCount"]) : 0,
            Published = DateTimeOffset.Parse((string)s["publishedAt"], CultureInfo.InvariantCulture).UtcDateTime
        };
    }

    public static async Task<Comment> SendReply(string parentId, string text)
    {
        var body = new JavaScriptSerializer().Serialize(new { snippet = new { parentId = parentId, textOriginal = text } });
        return ParseComment(await Send("comments?part=snippet", null, await AccessToken(), body));
    }
}
