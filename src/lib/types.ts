// 与 Rust 端 model.rs 保持一致
export type Source = 'local' | 'netease';

export interface Track {
  id: string;
  source: Source;
  title: string;
  artists: string[];
  album: string;
  durationMs: number;
  cover: string | null;
  path: string | null;
  ncmId: number | null;
}

export interface Playlist {
  id: number;
  name: string;
  cover: string | null;
  trackCount: number;
  /** 播放量（个人主页网格角标） */
  playCount?: number;
  isLiked: boolean;
  owned: boolean;
  subscribed: boolean;
  creatorId: number;
}

export interface Profile {
  userId: number;
  nickname: string;
  avatar: string | null;
  /** 会员类型：11 = SVIP，10 = VIP，0 = 非会员 */
  vipType: number;
}

/** 歌手主页 */
export interface ArtistProfile {
  id: number;
  name: string;
  avatar: string | null;
  briefDesc: string;
  albumSize: number;
  musicSize: number;
  fans: number;
}

/** 专辑详情：专辑 + 里面的歌 */
export interface AlbumDetail {
  album: Album;
  songs: Track[];
}

/** 专辑 */
export interface Album {
  id: number;
  name: string;
  cover: string | null;
  /** 发行时间（毫秒） */
  publishTime: number;
  songCount: number;
}

/** 个人主页（与 Rust model.rs 的 UserProfile 对应） */
export interface UserProfile {
  userId: number;
  nickname: string;
  avatar: string | null;
  /** 主页背景大图 */
  background: string | null;
  signature: string;
  /** 网易云等级 */
  level: number;
  /** 累计听歌数（首） */
  listenSongs: number;
  /** 云龄（天） */
  createDays: number;
  follows: number;
  followeds: number;
  playlistCount: number;
  /** 累计听歌时长（秒，按听歌排行估算） */
  listenSecs: number;
  /** 本周听歌时长（秒，估算） */
  weekSecs: number;
}

/** 私信会话 */
export interface MsgSession {
  userId: number;
  nickname: string;
  avatar: string | null;
  lastMsg: string;
  time: number;
  unread: number;
}

/** 一条私信 */
export interface MsgItem {
  id: number;
  fromMe: boolean;
  content: string;
  time: number;
}

export interface MsgHistory {
  items: MsgItem[];
  more: boolean;
}

/** 歌曲的收藏人数 + 评论数 */
export interface SongExtra {
  liked: number;
  comments: number;
}

/** 歌曲评论 */
export interface Comment {
  id: number;
  nickname: string;
  avatar: string | null;
  content: string;
  /** 发表时间（毫秒） */
  time: number;
  likedCount: number;
  /** 110 = SVIP，11 = VIP */
  vipType: number;
}

export interface CommentPage {
  total: number;
  /** 热门评论（只有第一页有） */
  hot: Comment[];
  /** 最新评论（分页） */
  comments: Comment[];
  more: boolean;
}

/** 关注 / 粉丝列表项 */
export interface UserBrief {
  userId: number;
  nickname: string;
  avatar: string | null;
  signature: string;
  follows: number;
  followeds: number;
  /** 是否歌手（关注列表里带 artistInfo 的条目） */
  isArtist: boolean;
  /** 歌手的歌曲数，非歌手为 0 */
  songCount: number;
}

/** 关注的歌手/用户（游标分页） */
export interface FollowPage {
  users: UserBrief[];
  cursor: string;
  more: boolean;
}

export interface UserPage {
  users: UserBrief[];
  more: boolean;
}

export interface LyricLine {
  timeMs: number;
  text: string;
  /** tlyric 对齐翻译，可能为空 */
  translation?: string | null;
}

export interface LyricPayload {
  lines: LyricLine[];
  raw: string;
  translated: string | null;
}

export type Quality = 'standard' | 'higher' | 'exhigh' | 'lossless' | 'hires';

export interface Settings {
  quality: Quality;
  localFolders: string[];
  volume: number;
  shuffle: boolean;
  repeat: 'off' | 'all' | 'one';
  cacheEnabled: boolean;
  audioCacheMaxMb: number;
  /** 自定义背景图片（本地绝对路径），null = 默认磨砂背景 */
  backgroundImage: string | null;
}

/** 上次播放会话（playback.json） */
export interface PlaybackSession {
  queue: Track[];
  order: number[];
  pos: number;
  currentTime: number;
  wasPlaying: boolean;
}

export interface CacheHit<T> {
  data: T;
  fromCache: boolean;
  ageSecs: number;
}

export interface PlaySrc {
  kind: 'file' | 'url' | string;
  value: string;
  fromCache: boolean;
}

export interface CacheStats {
  totalBytes: number;
  metaBytes: number;
  audioBytes: number;
  audioFiles: number;
}

export const QUALITY_LABELS: Record<Quality, string> = {
  standard: '标准 (128k)',
  higher: '较高 (192k)',
  exhigh: '极高 (320k)',
  lossless: '无损 (FLAC)',
  hires: 'Hi-Res',
};

/** 本机播放列表（非网易云歌单；与当前播放队列无关） */
export interface LocalPlaylist {
  id: string;
  name: string;
  tracks: Track[];
  updatedAt: number;
}
