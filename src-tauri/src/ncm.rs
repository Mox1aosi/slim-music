//! 网易云接口封装：基于 crates.io 的 ncm-api-rs（WTFPL），只保留本应用需要的几个接口。
use crate::model::{
    Album, AlbumDetail, ArtistProfile, Comment, CommentPage, FollowPage, MsgHistory, MsgItem,
    MsgSession, SongExtra, LyricLine, LyricPayload, Playlist, Profile, Source, Track,
    UserBrief, UserPage, UserProfile,
};
use ncm_api_rs::{create_client, ApiResponse, CryptoType, Query, RequestOption};
use serde_json::Value;

type R<T> = Result<T, String>;

fn ok(res: Result<ApiResponse, ncm_api_rs::NcmError>) -> R<ApiResponse> {
    let res = res.map_err(|e| e.to_string())?;
    if res.status != 200 {
        let msg = res.body.get("message").or(res.body.get("msg")).and_then(Value::as_str).unwrap_or("请求失败");
        return Err(format!("网易云返回 {}: {}", res.status, msg));
    }
    Ok(res)
}

fn q(cookie: &Option<String>) -> Query {
    let q = Query::new();
    match cookie {
        Some(c) => q.cookie(c),
        None => q,
    }
}

/// 网易云 CDN / 试听地址常返回 http://。Tauri 正式包 webview 是 https 源，
/// http 资源会被当成混合内容拦掉（封面蓝 ?、第一次播放失败）。统一升 https。
pub fn ncm_https_url(raw: &str) -> String {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix("http://") {
        format!("https://{rest}")
    } else if let Some(rest) = s.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        s.to_string()
    }
}

/// 封面图：升 https 并规范 ?param= 尺寸。
pub fn ncm_img_url(raw: &str, param: &str) -> String {
    let s = ncm_https_url(raw);
    let base = s.split_once('?').map(|(b, _)| b).unwrap_or(s.as_str());
    format!("{base}?param={param}")
}

/// 把网易云歌曲 JSON（song/detail、cloudsearch、推荐等通用格式）转换为 Track
pub fn to_track(v: &Value) -> Option<Track> {
    let id = v.get("id")?.as_i64()?;
    let al = v.get("al").or(v.get("album"));
    let ar = v.get("ar").or(v.get("artists"));
    Some(Track {
        id: format!("ncm:{id}"),
        source: Source::Netease,
        title: v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
        artists: ar
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|x| x.get("name")?.as_str().map(String::from)).collect())
            .unwrap_or_default(),
        album: al.and_then(|a| a.get("name")).and_then(Value::as_str).unwrap_or("").to_string(),
        duration_ms: v.get("dt").or(v.get("duration")).and_then(Value::as_u64).unwrap_or(0),
        cover: al
            .and_then(|a| a.get("picUrl"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| ncm_img_url(s, "200y200")),
        path: None,
        ncm_id: Some(id),
    })
}

fn tracks_at(v: &Value) -> Vec<Track> {
    v.as_array().map(|a| a.iter().filter_map(to_track).collect()).unwrap_or_default()
}

/// 把 Set-Cookie 列表压成 "k=v; k2=v2" 形式，供后续请求使用
fn join_set_cookie(list: &[String]) -> String {
    list.iter()
        .filter_map(|c| c.split(';').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("; ")
}

pub struct QrKey {
    pub key: String,
    pub svg: String,
}


fn normalize_qr_svg(raw: &str, size: u32) -> String {
    // 覆盖 width/height，保留 viewBox，保证按正方形缩放
    let mut tag_end = None;
    let start = raw.find("<svg").unwrap_or(0);
    for (i, ch) in raw[start..].char_indices() {
        if ch == '>' {
            tag_end = Some(start + i);
            break;
        }
    }
    let Some(end) = tag_end else { return raw.to_string() };
    let mut tag = raw[start..=end].to_string();
    for attr in ["width", "height"] {
        let key = format!("{attr}=\"");
        if let Some(a) = tag.find(&key) {
            let val_start = a + key.len();
            if let Some(rel) = tag[val_start..].find('"') {
                tag.replace_range(a..val_start + rel + 1, &format!("{attr}=\"{size}\""));
            }
        } else {
            tag = tag.replacen("<svg", &format!("<svg {attr}=\"{size}\""), 1);
        }
    }
    format!("{}{}{}", &raw[..start], tag, &raw[end + 1..])
}

pub async fn qr_key() -> R<QrKey> {
    let c = create_client(None);
    let res = ok(c.login_qr_key(&Query::new()).await)?;
    let key = res.body.pointer("/unikey").or(res.body.pointer("/data/unikey")).and_then(Value::as_str).ok_or("未取得二维码 key")?.to_string();
    let url = format!("https://music.163.com/login?codekey={key}");
    let code = qrcode::QrCode::new(url.as_bytes()).map_err(|e| e.to_string())?;
    // quiet_zone + 固定正方形；前端白底也是正方，避免参差白边
    let raw = code
        .render::<qrcode::render::svg::Color>()
        .quiet_zone(true)
        .min_dimensions(180, 180)
        .dark_color(qrcode::render::svg::Color("#000000"))
        .light_color(qrcode::render::svg::Color("#ffffff"))
        .build();
    Ok(QrKey { key, svg: normalize_qr_svg(&raw, 180) })
}

/// 返回 (状态码, 登录成功时的 cookie)。800 过期 / 801 等待扫码 / 802 待确认 / 803 成功
pub async fn qr_check(key: &str) -> R<(i64, Option<String>)> {
    let c = create_client(None);
    let res = c.login_qr_check(&Query::new().param("key", key)).await.map_err(|e| e.to_string())?;
    let code = res.body.get("code").and_then(Value::as_i64).unwrap_or(res.status);
    if code == 803 {
        let cookie = res.body.get("cookie").and_then(Value::as_str).map(String::from).unwrap_or_else(|| join_set_cookie(&res.cookie));
        return Ok((code, Some(cookie)));
    }
    Ok((code, None))
}

pub async fn profile(cookie: &Option<String>) -> R<Option<Profile>> {
    if cookie.is_none() {
        return Ok(None);
    }
    let res = ok(create_client(None).user_account(&q(cookie)).await)?;
    let p = res.body.get("profile").filter(|p| !p.is_null());
    Ok(p.map(|p| Profile {
        user_id: p.get("userId").and_then(Value::as_i64).unwrap_or(0),
        nickname: p.get("nickname").and_then(Value::as_str).unwrap_or("").into(),
        avatar: p.get("avatarUrl").and_then(Value::as_str).filter(|s| !s.is_empty()).map(|s| ncm_img_url(s, "100y100")),
        vip_type: p.get("vipType").and_then(Value::as_i64).unwrap_or(0),
    }))
}

fn user_brief(v: &Value) -> Option<UserBrief> {
    Some(UserBrief {
        user_id: v.get("userId").and_then(Value::as_i64)?,
        nickname: v.get("nickname").and_then(Value::as_str).unwrap_or("").into(),
        avatar: v
            .get("avatarUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| ncm_img_url(s, "120y120")),
        signature: v.get("signature").and_then(Value::as_str).unwrap_or("").into(),
        follows: v.get("follows").and_then(Value::as_i64).unwrap_or(0),
        followeds: v.get("followeds").and_then(Value::as_i64).unwrap_or(0),
        is_artist: false,
        song_count: 0,
    })
}

/// 关注混合列表里的一条：普通用户只给 userProfile，纯歌手只给 artistInfo，
/// 歌手本人的账号两个都给。只要有 artistInfo 就算「歌手」。
fn mixed_brief(r: &Value) -> Option<UserBrief> {
    let artist = r.get("artistInfo").filter(|v| !v.is_null());
    let user = r.get("userProfile").filter(|v| !v.is_null());
    let user_id = user
        .and_then(|u| u.get("userId"))
        .and_then(Value::as_i64)
        .or_else(|| artist.and_then(|a| a.get("id")).and_then(Value::as_i64))?;
    let avatar = user
        .and_then(|u| u.get("avatarUrl"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| artist.and_then(|a| a.get("picUrl")).and_then(Value::as_str));
    Some(UserBrief {
        user_id,
        nickname: user
            .and_then(|u| u.get("nickname"))
            .and_then(Value::as_str)
            .or_else(|| artist.and_then(|a| a.get("name")).and_then(Value::as_str))
            .unwrap_or("")
            .into(),
        avatar: avatar.map(|s| ncm_img_url(s, "120y120")),
        signature: user.and_then(|u| u.get("signature")).and_then(Value::as_str).unwrap_or("").into(),
        follows: user.and_then(|u| u.get("follows")).and_then(Value::as_i64).unwrap_or(0),
        followeds: user.and_then(|u| u.get("followeds")).and_then(Value::as_i64).unwrap_or(0),
        is_artist: artist.is_some(),
        song_count: artist.and_then(|a| a.get("musicSize")).and_then(Value::as_i64).unwrap_or(0),
    })
}

/// 当前账号的关注（含歌手），游标分页。只有看自己时能用。
pub async fn follows_mixed(cookie: &Option<String>, cursor: &str, size: u32) -> R<FollowPage> {
    let query = q(cookie).param("size", &size.to_string()).param("cursor", cursor);
    let res = ok(create_client(None).user_follow_mixed(&query).await)?;
    let data = &res.body["data"];
    let users = data["records"]
        .as_array()
        .map(|a| a.iter().filter_map(mixed_brief).collect())
        .unwrap_or_default();
    Ok(FollowPage {
        users,
        cursor: data.pointer("/page/cursor").and_then(Value::as_str).unwrap_or("").to_string(),
        more: data.pointer("/page/more").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// 听歌排行里每首「播放次数 × 时长」之和（秒）。网易云没有直接给总听歌时长的
/// 接口，只能这样估算；接口不可用（隐私设置/未登录）时返回 0。
fn sum_secs(list: &Value) -> i64 {
    list.as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let plays = x.get("playCount").and_then(Value::as_i64).unwrap_or(0);
                    let dt = x.pointer("/song/dt").and_then(Value::as_i64).unwrap_or(0);
                    plays.saturating_mul(dt) / 1000
                })
                .sum()
        })
        .unwrap_or(0)
}

async fn record_secs(cookie: &Option<String>, uid: i64, kind: &str) -> R<i64> {
    let query = q(cookie).param("uid", &uid.to_string()).param("type", kind);
    let res = ok(create_client(None).user_record(&query).await)?;
    let key = if kind == "1" { "weekData" } else { "allData" };
    Ok(sum_secs(&res.body[key]))
}

/// 个人主页：资料 + 等级 + 听歌统计。`uid` 为空时取当前登录账号。
pub async fn user_profile(cookie: &Option<String>, uid: Option<i64>) -> R<UserProfile> {
    let uid = match uid {
        Some(u) if u > 0 => u,
        _ => profile(cookie).await?.ok_or("请先登录")?.user_id,
    };
    let res = ok(create_client(None).user_detail(&q(cookie).param("uid", &uid.to_string())).await)?;
    let body = &res.body;
    // 用户不存在时 HTTP 仍是 200，靠 body.code 判断
    if let Some(code) = body.get("code").and_then(Value::as_i64) {
        if code != 200 {
            let msg = body.get("message").and_then(Value::as_str).unwrap_or("查不到这个用户");
            return Err(format!("{msg}"));
        }
    }
    let p = body.get("profile").filter(|p| !p.is_null()).ok_or("查不到这个用户")?;
    let listen_secs = record_secs(cookie, uid, "0").await.unwrap_or(0);
    let week_secs = record_secs(cookie, uid, "1").await.unwrap_or(0);
    Ok(UserProfile {
        user_id: uid,
        nickname: p.get("nickname").and_then(Value::as_str).unwrap_or("").into(),
        avatar: p
            .get("avatarUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| ncm_img_url(s, "200y200")),
        background: p
            .get("backgroundUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| ncm_img_url(s, "1000y1000")),
        signature: p.get("signature").and_then(Value::as_str).unwrap_or("").into(),
        level: body.get("level").and_then(Value::as_i64).unwrap_or(0),
        listen_songs: body.get("listenSongs").and_then(Value::as_i64).unwrap_or(0),
        create_days: body.get("createDays").and_then(Value::as_i64).unwrap_or(0),
        follows: p.get("follows").and_then(Value::as_i64).unwrap_or(0),
        followeds: p.get("followeds").and_then(Value::as_i64).unwrap_or(0),
        playlist_count: p.get("playlistCount").and_then(Value::as_i64).unwrap_or(0),
        listen_secs,
        week_secs,
    })
}

/// 歌手主页：资料 + 粉丝数
pub async fn artist_profile(cookie: &Option<String>, id: i64) -> R<ArtistProfile> {
    let client = create_client(None);
    let res = ok(client.artist_detail(&q(cookie).param("id", &id.to_string())).await)?;
    let a = res
        .body
        .pointer("/data/artist")
        .filter(|v| !v.is_null())
        .ok_or("查不到这个歌手")?;
    let fans = match ok(client.artist_follow_count(&q(cookie).param("id", &id.to_string())).await) {
        Ok(r) => r.body.pointer("/data/fansCnt").and_then(Value::as_i64).unwrap_or(0),
        Err(_) => 0,
    };
    Ok(ArtistProfile {
        id,
        name: a.get("name").and_then(Value::as_str).unwrap_or("").into(),
        avatar: a
            .get("avatar")
            .or_else(|| a.get("picUrl"))
            .or_else(|| a.get("cover"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| ncm_img_url(s, "400y400")),
        brief_desc: a.get("briefDesc").and_then(Value::as_str).unwrap_or("").into(),
        album_size: a.get("albumSize").and_then(Value::as_i64).unwrap_or(0),
        music_size: a.get("musicSize").and_then(Value::as_i64).unwrap_or(0),
        fans,
    })
}

/// 歌手热门作品（约 50 首，可直接播放）
pub async fn artist_top_songs(cookie: &Option<String>, id: i64) -> R<Vec<Track>> {
    let res = ok(create_client(None).artist_top_song(&q(cookie).param("id", &id.to_string())).await)?;
    Ok(tracks_at(&res.body["songs"]))
}

/// 歌手专辑
pub async fn artist_albums(
    cookie: &Option<String>,
    id: i64,
    offset: u32,
    limit: u32,
) -> R<Vec<Album>> {
    let query = q(cookie)
        .param("id", &id.to_string())
        .param("offset", &offset.to_string())
        .param("limit", &limit.to_string());
    let res = ok(create_client(None).artist_album(&query).await)?;
    let list = res
        .body
        .get("hotAlbums")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .iter()
        .filter_map(|a| {
            Some(Album {
                id: a.get("id").and_then(Value::as_i64)?,
                name: a.get("name").and_then(Value::as_str).unwrap_or("").into(),
                cover: a
                    .get("picUrl")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(|s| ncm_img_url(s, "300y300")),
                publish_time: a.get("publishTime").and_then(Value::as_i64).unwrap_or(0),
                song_count: a.get("size").and_then(Value::as_i64).unwrap_or(0),
            })
        })
        .collect())
}

/// 关注的人（following=true）或粉丝（following=false），分页
pub async fn user_relation(
    cookie: &Option<String>,
    uid: i64,
    following: bool,
    offset: u32,
    limit: u32,
) -> R<UserPage> {
    let query = q(cookie)
        .param("uid", &uid.to_string())
        .param("offset", &offset.to_string())
        .param("limit", &limit.to_string());
    let client = create_client(None);
    let res = if following {
        ok(client.user_follows(&query).await)?
    } else {
        ok(client.user_followeds(&query).await)?
    };
    // 不同接口/版本给的字段名不一样，挨个兜底
    let list = ["follow", "followeds", "data"]
        .iter()
        .find_map(|k| res.body.get(*k).and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    let users: Vec<UserBrief> = list.iter().filter_map(user_brief).collect();
    let more = users.len() as u32 >= limit && res.body.get("more").and_then(Value::as_bool) != Some(false);
    Ok(UserPage { users, more })
}

pub async fn daily(cookie: &Option<String>) -> R<Vec<Track>> {
    let res = ok(create_client(None).recommend_songs(&q(cookie)).await)?;
    Ok(tracks_at(&res.body["data"]["dailySongs"]))
}

pub async fn search(cookie: &Option<String>, keywords: &str, offset: u32) -> R<Vec<Track>> {
    let query = q(cookie).param("keywords", keywords).param("type", "1").param("limit", "50").param("offset", &offset.to_string());
    let res = ok(create_client(None).cloudsearch(&query).await)?;
    Ok(tracks_at(&res.body["result"]["songs"]))
}

pub async fn user_playlists(cookie: &Option<String>, uid: i64) -> R<Vec<Playlist>> {
    let query = q(cookie).param("uid", &uid.to_string()).param("limit", "1000");
    let res = ok(create_client(None).user_playlist(&query).await)?;
    let list = res.body["playlist"].as_array().cloned().unwrap_or_default();
    Ok(list
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let creator_id = p.pointer("/creator/userId").and_then(Value::as_i64).unwrap_or(0);
            let is_liked = p["specialType"].as_i64() == Some(5) || (i == 0 && creator_id == uid);
            let owned = creator_id == uid;
            Playlist {
                id: p["id"].as_i64().unwrap_or(0),
                name: p["name"].as_str().unwrap_or("").into(),
                cover: p["coverImgUrl"].as_str().filter(|s| !s.is_empty()).map(|s| ncm_img_url(s, "200y200")),
                track_count: p["trackCount"].as_i64().unwrap_or(0),
                play_count: p["playCount"].as_i64().unwrap_or(0),
                is_liked,
                owned,
                subscribed: !owned && !is_liked,
                creator_id,
            }
        })
        .collect())
}

pub async fn playlist_tracks(cookie: &Option<String>, id: i64) -> R<Vec<Track>> {
    // playlist_track_all 内部先取 trackIds 再取 song/detail；单次最多 limit 首
    let mut all = Vec::new();
    let mut offset = 0;
    loop {
        let query = q(cookie).param("id", &id.to_string()).param("limit", "500").param("offset", &offset.to_string());
        let res = ok(create_client(None).playlist_track_all(&query).await)?;
        let page = tracks_at(&res.body["songs"]);
        let n = page.len();
        all.extend(page);
        if n < 500 {
            break;
        }
        offset += 500;
    }
    Ok(all)
}

/// 音质从高到低。用户选的档位拿不到时逐级往下退（很多歌只是没有这个清晰度）。
const LEVELS_DESC: [&str; 5] = ["hires", "lossless", "exhigh", "higher", "standard"];

/// 音质 → 老接口的 br 值
fn br_for(level: &str) -> i64 {
    match level {
        "hires" | "lossless" | "jymaster" | "sky" => 999000,
        "exhigh" => 320000,
        "higher" => 192000,
        _ => 128000,
    }
}

/// 取播放地址的通道。网易云会随机对某一条通道整体 400（今天 weapi 挂、明天 linuxapi 挂），
/// 所以每条通道都记健康度，失败两次就冷却 2 分钟，自动换下一条能用的。
#[derive(Clone, Copy, PartialEq, Eq)]
enum UrlChannel {
    /// /song/enhance/player/url/v1（weapi，按 level，音质最好）
    V1Weapi,
    /// /song/enhance/player/url（weapi，按 br，最老最稳）
    Legacy,
    /// /song/enhance/player/url/v1（linuxapi 加密）
    V1Linux,
}

const CHANNEL_COUNT: usize = 3;

fn ch_idx(ch: UrlChannel) -> usize {
    match ch {
        UrlChannel::V1Weapi => 0,
        UrlChannel::Legacy => 1,
        UrlChannel::V1Linux => 2,
    }
}

/// (连续失败次数, 冷却到什么时候)
type HealthTable = [(u32, Option<std::time::Instant>); CHANNEL_COUNT];

fn health() -> &'static std::sync::Mutex<HealthTable> {
    static H: std::sync::OnceLock<std::sync::Mutex<HealthTable>> = std::sync::OnceLock::new();
    H.get_or_init(|| std::sync::Mutex::new([(0, None); CHANNEL_COUNT]))
}

fn channel_ready(ch: UrlChannel) -> bool {
    let h = health().lock().unwrap();
    match h[ch_idx(ch)].1 {
        Some(until) => std::time::Instant::now() >= until,
        None => true,
    }
}

fn mark_fail(ch: UrlChannel) {
    let mut h = health().lock().unwrap();
    let slot = &mut h[ch_idx(ch)];
    slot.0 += 1;
    if slot.0 >= 2 {
        slot.0 = 0;
        slot.1 = Some(std::time::Instant::now() + std::time::Duration::from_secs(120));
    }
}

fn mark_ok(ch: UrlChannel) {
    let mut h = health().lock().unwrap();
    h[ch_idx(ch)] = (0, None);
}

/// 一次取地址的结果：拿到 / 确认不可播 / 这条通道坏了
enum UrlOutcome {
    Url(String),
    None,
    Fail(String),
}

/// 解析网易云 data[0]：有 url 就是成功；200 + 有 data 但 url 空 = 真没版权；其余算通道故障
fn classify(body: &Value) -> UrlOutcome {
    let code = body.get("code").and_then(Value::as_i64);
    if code != Some(200) {
        return UrlOutcome::Fail(format!("code={:?}", code));
    }
    let Some(arr) = body.get("data").and_then(Value::as_array) else {
        return UrlOutcome::Fail("响应缺 data".into());
    };
    if arr.is_empty() {
        return UrlOutcome::Fail("响应 data 为空".into());
    }
    match arr[0]
        .get("url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        Some(u) => UrlOutcome::Url(ncm_https_url(u)),
        None => UrlOutcome::None,
    }
}

async fn song_url_channel(
    ch: UrlChannel,
    cookie: &Option<String>,
    id: i64,
    level: &str,
) -> UrlOutcome {
    let (uri, crypto, data) = match ch {
        UrlChannel::V1Weapi | UrlChannel::V1Linux => (
            "/api/song/enhance/player/url/v1",
            if matches!(ch, UrlChannel::V1Linux) { CryptoType::Linuxapi } else { CryptoType::Weapi },
            serde_json::json!({
                "ids": format!("[{id}]"),
                "level": level,
                "encodeType": "flac",
            }),
        ),
        UrlChannel::Legacy => (
            "/api/song/enhance/player/url",
            CryptoType::Weapi,
            serde_json::json!({ "ids": format!("[{id}]"), "br": br_for(level) }),
        ),
    };
    let opt = RequestOption {
        crypto,
        cookie: cookie.clone(),
        ..Default::default()
    };
    let client = create_client(None);
    let fut = client.request(uri, data, opt);
    let res = match tokio::time::timeout(std::time::Duration::from_secs(8), fut).await {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => return UrlOutcome::Fail(e.to_string()),
        Err(_) => return UrlOutcome::Fail("请求超时".into()),
    };
    if res.status != 200 {
        return UrlOutcome::Fail(format!("HTTP {}", res.status));
    }
    classify(&res.body)
}

/// 免密官方外链兜底：免费歌曲会 302 到 CDN（128k），会员曲会 302 到 404 页。
async fn outer_url(id: i64) -> Option<String> {
    let url = format!("https://music.163.com/song/media/outer/url?id={id}.mp3");
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .ok()?;
    let res = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .send()
        .await
        .ok()?;
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // 有 CDN 重定向才是能播的；指向 404 页说明这首需要会员/无版权。
    // 直接把 302 目标（升成 https）交给播放器，避免 webview 里 http 降级被拦。
    if loc.contains(".126.net") || loc.contains(".126.com") {
        Some(ncm_https_url(loc))
    } else {
        None
    }
}

fn friendly_url_err(raw: &str) -> String {
    if raw.contains("Invalid parameter") || raw.contains("Unknown error") {
        "网易云接口繁忙，暂时没给播放地址".into()
    } else if raw.contains("Authentication") {
        "登录已失效，请重新扫码登录".into()
    } else if raw.contains("Request timeout") || raw.contains("超时") {
        "取播放地址超时，请检查网络".into()
    } else {
        raw.to_string()
    }
}

/// 降一档音质（没有更低就 None）
fn lower_level(level: &str) -> Option<&'static str> {
    let i = LEVELS_DESC.iter().position(|l| *l == level)?;
    LEVELS_DESC.get(i + 1).copied()
}

pub async fn song_url(cookie: &Option<String>, id: i64, level: &str) -> R<Option<String>> {
    // 把用户选的音质、再降一档各试一遍；每档按「能用的通道」依次试。
    // 这样无论网易云今天封的是 weapi 还是 linuxapi，都能自动绕过去。
    let mut levels = vec![level];
    if let Some(l) = lower_level(level) {
        levels.push(l);
    }

    let all_channels = [UrlChannel::V1Weapi, UrlChannel::Legacy, UrlChannel::V1Linux];
    let mut last_err = String::new();

    for lv in levels {
        // 优先用没在冷却的通道；全在冷却就强行都试一遍，别直接放弃
        let mut chans: Vec<UrlChannel> = all_channels
            .iter()
            .copied()
            .filter(|c| channel_ready(*c))
            .collect();
        if chans.is_empty() {
            chans = all_channels.to_vec();
        }
        for ch in chans {
            match song_url_channel(ch, cookie, id, lv).await {
                UrlOutcome::Url(url) => {
                    mark_ok(ch);
                    return Ok(Some(url));
                }
                // 通道健康且明确回了「没 url」：没版权/要会员，换档也没用
                UrlOutcome::None => {
                    mark_ok(ch);
                    return Ok(None);
                }
                UrlOutcome::Fail(e) => {
                    mark_fail(ch);
                    last_err = e;
                }
            }
        }
    }

    // 三条接口通道都挂了：退到免密官方外链（免费歌 128k，能播就播）
    if let Some(url) = outer_url(id).await {
        return Ok(Some(url));
    }

    if last_err.is_empty() {
        Ok(None)
    } else {
        Err(friendly_url_err(&last_err))
    }
}

/// 喜欢歌曲 id 列表（仅 id，不是详情）
pub async fn liked_ids(cookie: &Option<String>, uid: i64) -> R<Vec<i64>> {
    let query = q(cookie).param("uid", &uid.to_string());
    let res = ok(create_client(None).likelist(&query).await)?;
    Ok(res.body["ids"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default())
}

/// 听歌打卡：把本次播放上报给网易云（更新听歌排行 / 听歌时长统计）。
/// 与官方网页播放器同一条 weblog 通道；返回 200 只代表已接收，网易云统计有延迟。
pub async fn scrobble(cookie: &Option<String>, id: i64, source_id: i64, secs: i64) -> R<()> {
    // 未登录没有可同步的账号，直接跳过
    if cookie.is_none() {
        return Ok(());
    }
    let mut last_err = String::new();
    for attempt in 0..3 {
        let query = q(cookie)
            .param("id", &id.to_string())
            .param("sourceid", &source_id.to_string())
            .param("time", &secs.max(1).to_string());
        match create_client(None).scrobble(&query).await {
            Ok(_) => return Ok(()),
            // 这个接口偶发 400，重试两次基本必中
            Err(e) => last_err = e.to_string(),
        }
        if attempt < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(400 * (attempt as u64 + 1))).await;
        }
    }
    Err(friendly_url_err(&last_err))
}

/// like=true 红心；false 取消
pub async fn like_track(cookie: &Option<String>, id: i64, like: bool) -> R<()> {
    let query = q(cookie)
        .param("id", &id.to_string())
        .param("like", if like { "true" } else { "false" });
    ok(create_client(None).like(&query).await)?;
    Ok(())
}

/// 把歌曲加进自己的网易云歌单。重复添加时网易云会返回 400/502，这里翻成中文提示
pub async fn playlist_add_track(cookie: &Option<String>, pid: i64, ids: &[i64]) -> R<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let joined = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let query = q(cookie)
        .param("op", "add")
        .param("pid", &pid.to_string())
        .param("tracks", &joined);
    let res = ok(create_client(None).playlist_tracks(&query).await)?;
    check_manipulate(&res).map_err(|e| {
        if e.contains("已经") || e.contains("重复") {
            format!("这首歌已经在歌单里了")
        } else {
            e
        }
    })
}

/// 私信正文有时是 JSON（分享的歌曲/专辑/歌手）。尽量翻成人话，实在不行就标成非文本。
fn msg_text(raw: &str) -> String {
    let t = raw.trim();
    if !t.starts_with('{') {
        return raw.to_string();
    }
    let Ok(v) = serde_json::from_str::<Value>(t) else {
        return raw.to_string();
    };
    if let Some(s) = v.get("msg").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(s) = v.pointer("/song/name").and_then(Value::as_str) {
        return format!("[分享歌曲] {s}");
    }
    if let Some(s) = v.get("name").and_then(Value::as_str) {
        return format!("[分享] {s}");
    }
    if let Some(s) = v.get("title").and_then(Value::as_str) {
        return format!("[分享] {s}");
    }
    "[非文本消息]".to_string()
}

/// 私信会话列表
pub async fn msg_sessions(cookie: &Option<String>, offset: u32, limit: u32) -> R<Vec<MsgSession>> {
    let query = q(cookie)
        .param("offset", &offset.to_string())
        .param("limit", &limit.to_string());
    let res = ok(create_client(None).msg_private(&query).await)?;
    let list = res.body.get("msgs").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(list
        .iter()
        .filter_map(|m| {
            let u = m.get("fromUser")?;
            Some(MsgSession {
                user_id: u.get("userId").and_then(Value::as_i64)?,
                nickname: u.get("nickname").and_then(Value::as_str).unwrap_or("").into(),
                avatar: u
                    .get("avatarUrl")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(|s| ncm_img_url(s, "80y80")),
                last_msg: msg_text(
                    m.get("lastMsg")
                        .or_else(|| m.get("msg"))
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                ),
                time: m.get("time").and_then(Value::as_i64).unwrap_or(0),
                unread: m
                    .get("newMsgCount")
                    .or_else(|| m.get("unreadCount"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            })
        })
        .collect())
}

/// 发一条私信
pub async fn msg_send(cookie: &Option<String>, uid: i64, text: &str) -> R<()> {
    if text.trim().is_empty() {
        return Ok(());
    }
    let query = q(cookie).param("msg", text).param("user_ids", &uid.to_string());
    let res = ok(create_client(None).send_text(&query).await)?;
    if let Some(code) = res.body.get("code").and_then(Value::as_i64) {
        if code != 200 {
            let msg = res
                .body
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("发送失败");
            return Err(format!("{msg}（code {code}）"));
        }
    }
    Ok(())
}

/// 和某个人的私信记录
pub async fn msg_history(
    cookie: &Option<String>,
    my_uid: i64,
    uid: i64,
    before: i64,
    limit: u32,
) -> R<MsgHistory> {
    let query = q(cookie)
        .param("uid", &uid.to_string())
        .param("before", &before.to_string())
        .param("limit", &limit.to_string());
    let res = ok(create_client(None).msg_private_history(&query).await)?;
    let body = &res.body;
    let list = body.get("msgs").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut items: Vec<MsgItem> = list
        .iter()
        .filter_map(|m| {
            let from = m.pointer("/fromUser/userId").and_then(Value::as_i64).unwrap_or(0);
            Some(MsgItem {
                id: m.get("id").and_then(Value::as_i64).unwrap_or(0),
                from_me: from == my_uid,
                content: msg_text(m.get("msg").and_then(Value::as_str).unwrap_or("")),
                time: m.get("time").and_then(Value::as_i64).unwrap_or(0),
            })
        })
        .collect();
    // 接口按时间倒序给，翻成从旧到新
    items.sort_by_key(|i| i.time);
    let more = body.get("more").and_then(Value::as_bool).unwrap_or(false);
    Ok(MsgHistory { items, more })
}

/// 歌曲的收藏人数 + 评论数（播放条左下角显示）
pub async fn song_extra(cookie: &Option<String>, id: i64) -> R<SongExtra> {
    let client = create_client(None);
    let mut liked = match ok(client.song_detail(&q(cookie).param("ids", &id.to_string())).await) {
        Ok(r) => r
            .body
            .get("songs")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|s| s.get("likedCount"))
            .and_then(Value::as_i64)
            .unwrap_or(0),
        Err(_) => 0,
    };
    // v3 接口有时不带 likedCount，退回老接口再取一次
    if liked == 0 {
        let data = serde_json::json!({ "ids": format!("[{id}]") });
        let opt = ncm_api_rs::RequestOption {
            crypto: CryptoType::Weapi,
            cookie: cookie.clone(),
            ..Default::default()
        };
        if let Ok(r) = client.request("/api/song/detail/", data, opt).await {
            liked = r
                .body
                .get("songs")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|s| s.get("likedCount"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
        }
    }
    let comments = song_comments(cookie, id, 0, 1)
        .await
        .map(|p| p.total)
        .unwrap_or(0);
    Ok(SongExtra { liked, comments })
}

/// 歌曲评论（按网易云默认排序）
pub async fn song_comments(
    cookie: &Option<String>,
    id: i64,
    offset: u32,
    limit: u32,
) -> R<CommentPage> {
    let query = q(cookie)
        .param("id", &id.to_string())
        .param("offset", &offset.to_string())
        .param("limit", &limit.to_string());
    let res = ok(create_client(None).comment_music(&query).await)?;
    let body = &res.body;
    let parse = |key: &str| -> Vec<Comment> {
        body.get(key)
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(comment_of).collect())
            .unwrap_or_default()
    };
    let hot = parse("hotComments");
    let comments = parse("comments");
    Ok(CommentPage {
        total: body.get("total").and_then(Value::as_i64).unwrap_or(0),
        hot,
        comments,
        more: body.get("more").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// 单条评论转成前端结构
fn comment_of(c: &Value) -> Option<Comment> {
            let user = c.get("user");
            Some(Comment {
                id: c.get("commentId").and_then(Value::as_i64).unwrap_or(0),
                nickname: user
                    .and_then(|u| u.get("nickname"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .into(),
                avatar: user
                    .and_then(|u| u.get("avatarUrl"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(|s| ncm_img_url(s, "80y80")),
                content: c.get("content").and_then(Value::as_str).unwrap_or("").into(),
                time: c.get("time").and_then(Value::as_i64).unwrap_or(0),
                liked_count: c.get("likedCount").and_then(Value::as_i64).unwrap_or(0),
                vip_type: user
                    .and_then(|u| u.get("vipType"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            })
}

/// 检查歌单增删接口的返回（成功时 code 为 200，失败会带 message）
fn check_manipulate(res: &ApiResponse) -> R<()> {
    if let Some(code) = res.body.get("code").and_then(Value::as_i64) {
        if code != 200 {
            let msg = res
                .body
                .get("message")
                .or(res.body.get("msg"))
                .and_then(Value::as_str)
                .unwrap_or("操作失败");
            return Err(format!("{msg}（code {code}）"));
        }
    }
    Ok(())
}

/// 从自己的网易云歌单里移除歌曲
pub async fn playlist_remove_track(cookie: &Option<String>, pid: i64, ids: &[i64]) -> R<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let joined = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let query = q(cookie)
        .param("op", "del")
        .param("pid", &pid.to_string())
        .param("tracks", &joined);
    let res = ok(create_client(None).playlist_tracks(&query).await)?;
    check_manipulate(&res)
}

/// 新建网易云歌单，返回新歌单的 id
pub async fn playlist_create(cookie: &Option<String>, name: &str) -> R<i64> {
    let query = q(cookie).param("name", name).param("privacy", "0");
    let res = ok(create_client(None).playlist_create(&query).await)?;
    res.body
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| "创建失败".to_string())
}

/// 专辑详情：专辑信息 + 里面的歌曲
pub async fn album_detail(cookie: &Option<String>, id: i64) -> R<AlbumDetail> {
    let res = ok(create_client(None).album(&q(cookie).param("id", &id.to_string())).await)?;
    let body = &res.body;
    if let Some(code) = body.get("code").and_then(Value::as_i64) {
        if code != 200 {
            return Err(format!("专辑拿不到（code {code}）"));
        }
    }
    let a = body.get("album").filter(|v| !v.is_null()).ok_or("查不到这张专辑")?;
    let album = Album {
        id,
        name: a.get("name").and_then(Value::as_str).unwrap_or("").into(),
        cover: a
            .get("picUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| ncm_img_url(s, "300y300")),
        publish_time: a.get("publishTime").and_then(Value::as_i64).unwrap_or(0),
        song_count: a
            .get("size")
            .and_then(Value::as_i64)
            .or_else(|| a.get("songs").and_then(Value::as_array).map(|x| x.len() as i64))
            .unwrap_or(0),
    };
    Ok(AlbumDetail { album, songs: tracks_at(&body["songs"]) })
}

/// t=1 收藏；t=2 取消收藏
pub async fn playlist_subscribe(cookie: &Option<String>, id: i64, subscribe: bool) -> R<()> {
    let query = q(cookie)
        .param("id", &id.to_string())
        .param("t", if subscribe { "1" } else { "2" });
    ok(create_client(None).playlist_subscribe(&query).await)?;
    Ok(())
}

/// 删除自己创建的歌单（不要用于「我喜欢的音乐」）
pub async fn playlist_delete(cookie: &Option<String>, id: i64) -> R<()> {
    let query = q(cookie).param("id", &id.to_string());
    ok(create_client(None).playlist_delete(&query).await)?;
    Ok(())
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    // [mm:ss.xx]text 或 [mm:ss.xxx]
    for line in raw.lines() {
        let line = line.trim();
        if !line.starts_with('[') {
            continue;
        }
        let Some(end) = line.find(']') else { continue };
        let tag = &line[1..end];
        let text = line[end + 1..].trim().to_string();
        // 跳过 meta：[ti:] [ar:] 等
        if tag.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) == false {
            continue;
        }
        let parts: Vec<&str> = tag.split(':').collect();
        if parts.len() < 2 {
            continue;
        }
        let Ok(min) = parts[0].parse::<u64>() else { continue };
        let sec_parts: Vec<&str> = parts[1].split('.').collect();
        let Ok(sec) = sec_parts[0].parse::<u64>() else { continue };
        let frac = sec_parts.get(1).copied().unwrap_or("0");
        // 两位→百分之一秒；三位→毫秒
        let ms = if frac.len() <= 2 {
            frac.parse::<u64>().unwrap_or(0) * 10
        } else {
            frac.parse::<u64>().unwrap_or(0)
        };
        lines.push(LyricLine {
            time_ms: min * 60_000 + sec * 1000 + ms,
            text,
            translation: None,
        });
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn merge_translations(mut lines: Vec<LyricLine>, tlyric: &str) -> Vec<LyricLine> {
    let tlines = parse_lrc(tlyric);
    if tlines.is_empty() {
        return lines;
    }
    // 按时间戳对齐；允许 ±50ms 误差（网易云偶发不一致）
    for line in &mut lines {
        let best = tlines.iter().min_by_key(|t| t.time_ms.abs_diff(line.time_ms));
        if let Some(t) = best {
            if t.time_ms.abs_diff(line.time_ms) <= 50 && !t.text.is_empty() {
                line.translation = Some(t.text.clone());
            }
        }
    }
    // 若几乎对不上，退化为按顺序填空行翻译
    let matched = lines.iter().filter(|l| l.translation.is_some()).count();
    if matched == 0 {
        for (line, t) in lines.iter_mut().zip(tlines.iter()) {
            if !t.text.is_empty() {
                line.translation = Some(t.text.clone());
            }
        }
    }
    lines
}

pub async fn lyric(cookie: &Option<String>, id: i64) -> R<LyricPayload> {
    let query = q(cookie).param("id", &id.to_string());
    let res = ok(create_client(None).lyric(&query).await)?;
    let raw = res.body
        .pointer("/lrc/lyric")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let translated = res
        .body
        .pointer("/tlyric/lyric")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty());
    let lines = match &translated {
        Some(t) => merge_translations(parse_lrc(&raw), t),
        None => parse_lrc(&raw),
    };
    Ok(LyricPayload {
        lines,
        raw,
        translated,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn ncm_https_url_upgrades_http() {
        assert_eq!(
            super::ncm_https_url("http://m7.music.126.net/x.flac?vuutv=1"),
            "https://m7.music.126.net/x.flac?vuutv=1"
        );
        assert_eq!(
            super::ncm_https_url("//m7.music.126.net/x.mp3"),
            "https://m7.music.126.net/x.mp3"
        );
    }

    #[test]
    fn ncm_img_url_upgrades_http_and_sets_param() {
        assert_eq!(
            super::ncm_img_url(
                "http://p3.music.126.net/abc==/1.jpg",
                "200y200"
            ),
            "https://p3.music.126.net/abc==/1.jpg?param=200y200"
        );
        assert_eq!(
            super::ncm_img_url(
                "https://p3.music.126.net/abc==/1.jpg?param=140y140",
                "200y200"
            ),
            "https://p3.music.126.net/abc==/1.jpg?param=200y200"
        );
        assert_eq!(
            super::ncm_img_url("//p1.music.126.net/x.jpg", "500y500"),
            "https://p1.music.126.net/x.jpg?param=500y500"
        );
    }

    // 联网测试：cargo test -- --ignored
    #[tokio::test]
    #[ignore]
    async fn anonymous_search_and_qr_key() {
        let r = super::search(&None, "周杰伦", 0).await.expect("search");
        assert!(!r.is_empty());
        println!("first: {} - {:?}", r[0].title, r[0].artists);
        let k = super::qr_key().await.expect("qr");
        assert!(!k.key.is_empty() && k.svg.contains("<svg"));
        let url = super::song_url(&None, r[0].ncm_id.unwrap(), "standard").await.expect("url");
        println!("url present: {}", url.is_some());
    }
}
