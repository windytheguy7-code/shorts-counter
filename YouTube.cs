using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Xml.Linq;
using Json = System.Collections.Generic.Dictionary<string, object>;

public class Comment
{
    public string Id, Author, AuthorChannel, Text, VideoId;
    public DateTime Published;
    public long Likes, ReplyCount;
    public List<Comment> Replies = new List<Comment>();
}

// Which channel to count, and reading its comments.
public static partial class Data
{
    public static string SiteUrl = "https://www.youtube.com/";
    public static string ChannelId;
    static string ChannelFile { get { return Path.Combine(Dir, "channel.txt"); } }

    // A release can carry a shared YouTube key (api-key.txt at build time). A key saved on this PC wins.
    public static string BuiltInKey = ReadBuiltInKey();
    public static bool Shared;
    static string ReadBuiltInKey()
    {
        using (var s = typeof(Data).Assembly.GetManifestResourceStream("api-key.txt"))
            return s == null ? null : new StreamReader(s).ReadToEnd().Trim();
    }

    public static string Start()
    {
        try { var id = File.ReadAllText(ChannelFile).Trim(); ChannelId = IsId(id) ? id : null; }
        catch (Exception) { ChannelId = null; }
        try { File.Delete(Path.Combine(Dir, "account.bin")); } catch (Exception) { }   // sign-in from early test versions
        string own = LoadKey();
        Shared = own == null && BuiltInKey != null;
        return own ?? BuiltInKey;
    }

    public static async Task CheckKey(string key)
    {
        if (!Regex.IsMatch(key, "^[A-Za-z0-9_-]{20,100}$")) throw new ApiException("That doesn't look like a key. Copy the whole key from Google Cloud. It starts with AIza.");
        try { await Api("channels?part=id&id=" + ChannelId, key); }
        catch (ApiException x)
        {
            string m = x.Message.ToLowerInvariant();
            if (m.Contains("has not been used") || m.Contains("disabled")) throw new ApiException("This key's project doesn't have YouTube turned on yet. Do step 2, wait a few minutes, then try again.");
            if (m.Contains("blocked")) throw new ApiException("This key isn't allowed to use YouTube. In its settings, add YouTube Data API v3 to the allowed APIs.");
            if (m.Contains("not valid")) throw new ApiException("Google says that key isn't right. Copy it again and paste the whole thing.");
            if (m.Contains("quota")) return;   // a real key that is just used up for today
            throw new ApiException("That key didn't work. Google said: " + x.Message);
        }
    }

    static bool IsId(string s) { return Regex.IsMatch(s, "^UC[A-Za-z0-9_-]{22}$"); }

    // Accepts a channel link, an @handle or a channel ID.
    public static async Task SetChannel(string input, string key)
    {
        input = input.Trim();
        var id = Regex.Match(input, "(?:^|/channel/)(UC[A-Za-z0-9_-]{22})(?:$|[/?#])");
        string found = id.Success ? id.Groups[1].Value : null, handle = id.Success ? null : Handle(input);
        bool asked = false;
        if (key != null)
        {
            try
            {
                var d = await Api("channels?part=id&" + (found != null ? "id=" + found : "forHandle=" + Uri.EscapeDataString("@" + handle)), key);
                var c = ((IEnumerable)Items(d)).Cast<Json>().FirstOrDefault();
                if (c == null) throw new ApiException("YouTube has no channel at that link. Check it and try again.");
                found = (string)c["id"]; asked = true;
            }
            catch (ApiException x) { if (x.Code == 0) throw; }   // key trouble: look it up without the key
        }
        if (!asked)
        {
            if (found == null) found = await FromHandle(handle);
            else using (var res = await Http.GetAsync(SiteUrl + "channel/" + found))
            {
                if (res.StatusCode == HttpStatusCode.NotFound) throw new ApiException("YouTube has no channel at that link. Check it and try again.");
                res.EnsureSuccessStatusCode();
            }
        }
        Directory.CreateDirectory(Dir);
        File.WriteAllText(ChannelFile, found);
        ChannelId = found;
    }

    static string Handle(string input)
    {
        var m = Regex.Match(Uri.UnescapeDataString(input), @"^(?:(?:https?://)?(?:www\.|m\.)?youtube\.com/)?@?([^\s/?#@:]+)(?:[/?#].*)?$", RegexOptions.IgnoreCase);
        if (!m.Success || m.Groups[1].Value.Equals("youtube.com", StringComparison.OrdinalIgnoreCase)
            || Regex.IsMatch(input, @"youtube\.com/[^@]", RegexOptions.IgnoreCase))
            throw new ApiException("That doesn't look like a channel. Paste your channel link, like youtube.com/@yourname.");
        return m.Groups[1].Value;
    }

    static async Task<string> FromHandle(string handle)
    {
        using (var res = await Http.GetAsync(SiteUrl + "@" + Uri.EscapeDataString(handle)))
        {
            if (res.StatusCode == HttpStatusCode.NotFound) throw new ApiException("There's no YouTube channel called @" + handle + ". Check the spelling.");
            res.EnsureSuccessStatusCode();
            var page = Regex.Match(await res.Content.ReadAsStringAsync(), "<link rel=\"canonical\" href=\"https://www\\.youtube\\.com/channel/(UC[A-Za-z0-9_-]{22})\"");
            if (page.Success) return page.Groups[1].Value;
        }
        throw new ApiException("YouTube didn't say which channel that is. Paste your channel ID instead. You can find it at youtube.com/account_advanced.");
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
}
