//! 统一的数据模型：本地与网易云歌曲共用一个 Track。
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Local,
    Netease,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    /// 全局唯一 id："ncm:<歌曲id>" 或 "local:<文件路径>"
    pub id: String,
    pub source: Source,
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub duration_ms: u64,
    /// 封面 URL（网易云）；本地暂无（TODO）
    pub cover: Option<String>,
    /// 本地文件绝对路径
    pub path: Option<String>,
    /// 网易云歌曲 id
    pub ncm_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub cover: Option<String>,
    pub track_count: i64,
    /// 播放量（个人主页网格上的角标）
    #[serde(default)]
    pub play_count: i64,
    /// 是否为“我喜欢的音乐”（specialType == 5）
    pub is_liked: bool,
    /// 是否为自己创建（creator == 当前用户）
    pub owned: bool,
    /// 是否为收藏的别人的歌单（!owned && !is_liked）
    pub subscribed: bool,
    pub creator_id: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub user_id: i64,
    pub nickname: String,
    pub avatar: Option<String>,
    /// 会员类型：11 = SVIP，10 = VIP，0 = 不是会员
    pub vip_type: i64,
}

/// 歌手主页
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistProfile {
    pub id: i64,
    pub name: String,
    pub avatar: Option<String>,
    pub brief_desc: String,
    /// 专辑数
    pub album_size: i64,
    /// 歌曲数
    pub music_size: i64,
    /// 粉丝数
    pub fans: i64,
}

/// 专辑详情：专辑信息 + 里面的歌
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub album: Album,
    pub songs: Vec<Track>,
}

/// 专辑（歌手主页的专辑网格）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub id: i64,
    pub name: String,
    pub cover: Option<String>,
    /// 发行时间（毫秒）
    pub publish_time: i64,
    pub song_count: i64,
}

/// 个人主页：基本资料 + 等级 + 听歌统计
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub user_id: i64,
    pub nickname: String,
    pub avatar: Option<String>,
    /// 主页背景图（网易云个人页顶部的大图）
    pub background: Option<String>,
    pub signature: String,
    /// 网易云等级
    pub level: i64,
    /// 累计听歌数（首）
    pub listen_songs: i64,
    /// 云龄（天）
    pub create_days: i64,
    pub follows: i64,
    pub followeds: i64,
    pub playlist_count: i64,
    /// 累计听歌时长（秒）。网易云没有直接给总时长的接口，这里按「听歌排行」
    /// 里每首的播放次数 × 歌曲时长累加估算；拿不到时为 0
    pub listen_secs: i64,
    /// 本周听歌时长（秒），同样为估算
    pub week_secs: i64,
}

/// 私信会话（列表里的一个联系人）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MsgSession {
    pub user_id: i64,
    pub nickname: String,
    pub avatar: Option<String>,
    pub last_msg: String,
    /// 最后一条时间（毫秒）
    pub time: i64,
    pub unread: i64,
}

/// 一条私信
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MsgItem {
    pub id: i64,
    /// 是不是我自己发的
    pub from_me: bool,
    pub content: String,
    pub time: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MsgHistory {
    pub items: Vec<MsgItem>,
    pub more: bool,
}

/// 歌曲的两个数字：收藏人数（喜欢）和评论数
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongExtra {
    pub liked: i64,
    pub comments: i64,
}

/// 歌曲评论
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: i64,
    pub nickname: String,
    pub avatar: Option<String>,
    pub content: String,
    /// 发表时间（毫秒）
    pub time: i64,
    pub liked_count: i64,
    /// 会员：110 = SVIP，11 = VIP，0 = 普通
    pub vip_type: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentPage {
    pub total: i64,
    /// 热门评论（只有第一页返回）
    pub hot: Vec<Comment>,
    /// 最新评论（分页）
    pub comments: Vec<Comment>,
    pub more: bool,
}

/// 关注 / 粉丝列表里的单个用户
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserBrief {
    pub user_id: i64,
    pub nickname: String,
    pub avatar: Option<String>,
    pub signature: String,
    pub follows: i64,
    pub followeds: i64,
    /// 是否为歌手（关注列表里 type=2/3 带 artistInfo 的条目）
    pub is_artist: bool,
    /// 歌手的歌曲数，非歌手为 0
    pub song_count: i64,
}

/// 关注的歌手/用户（游标分页，来自 /user/follow/mixed）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowPage {
    pub users: Vec<UserBrief>,
    /// 下一页游标，空串表示没有下一页
    pub cursor: String,
    pub more: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPage {
    pub users: Vec<UserBrief>,
    /// 是否还有下一页
    pub more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
    /// 翻译行（tlyric），按时间戳对齐；无则 null
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricPayload {
    pub lines: Vec<LyricLine>,
    /// 原文 LRC（调试用）
    pub raw: String,
    pub translated: Option<String>,
}
