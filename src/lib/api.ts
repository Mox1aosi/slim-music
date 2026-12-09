import { invoke } from '@tauri-apps/api/core';
import type {
  Album,
  AlbumDetail,
  ArtistProfile,
  CacheHit,
  CacheStats,
  CommentPage,
  FollowPage,
  LocalPlaylist,
  LyricPayload,
  MsgHistory,
  MsgSession,
  Playlist,
  PlaySrc,
  Profile,
  PlaybackSession,
  Settings,
  SongExtra,
  Track,
  UserPage,
  UserProfile,
} from './types';

export const api = {
  loginQrKey: () => invoke<{ key: string; svg: string }>('login_qr_key'),
  loginQrCheck: (key: string) => invoke<number>('login_qr_check', { key }),
  logout: () => invoke<void>('logout'),
  profile: () => invoke<Profile | null>('get_profile'),
  /** 个人主页；uid 不传看自己 */
  userProfile: (uid?: number) => invoke<UserProfile>('user_profile', { uid: uid ?? null }),
  /** 关注（following=true）/ 粉丝列表 */
  userRelation: (uid: number, following: boolean, offset = 0, limit = 30) =>
    invoke<UserPage>('user_relation', { uid, following, offset, limit }),
  /** 自己的关注列表（含歌手），游标分页；只有看自己时可用 */
  followsMixed: (cursor = '0', limit = 50) =>
    invoke<FollowPage>('user_follows_mixed', { cursor, limit }),
  /** 任意用户的歌单 */
  userPlaylistsOf: (uid: number) => invoke<Playlist[]>('user_playlists_of', { uid }),
  /** 歌手主页 */
  artistProfile: (id: number) => invoke<ArtistProfile>('artist_profile', { id }),
  artistTopSongs: (id: number) => invoke<Track[]>('artist_top_songs', { id }),
  artistAlbums: (id: number, offset = 0, limit = 30) =>
    invoke<Album[]>('artist_albums', { id, offset, limit }),
  /** 私信会话列表 */
  msgSessions: (offset = 0) => invoke<MsgSession[]>('msg_sessions', { offset }),
  /** 发私信 */
  msgSend: (uid: number, text: string) => invoke<void>('msg_send', { uid, text }),
  /** 和某人的私信记录 */
  msgHistory: (uid: number, before = 0) => invoke<MsgHistory>('msg_history', { uid, before }),
  /** 收藏人数 + 评论数 */
  songExtra: (id: number) => invoke<SongExtra>('song_extra', { id }),
  /** 歌曲评论 */
  songComments: (id: number, offset = 0, limit = 30) =>
    invoke<CommentPage>('song_comments', { id, offset, limit }),
  /** 专辑详情：里面的歌曲 */
  albumDetail: (id: number) => invoke<AlbumDetail>('album_detail', { id }),
  /** 把歌曲加进自己的网易云歌单 */
  playlistAddTrack: (pid: number, ids: number[]) =>
    invoke<void>('playlist_add_track', { pid, ids }),
  /** 从自己的网易云歌单移除歌曲 */
  playlistRemoveTrack: (pid: number, ids: number[]) =>
    invoke<void>('playlist_remove_track', { pid, ids }),
  /** 新建网易云歌单，返回 id */
  playlistCreate: (name: string) => invoke<number>('playlist_create', { name }),
  daily: () => invoke<Track[]>('daily_recommend'),
  search: (keywords: string, offset = 0) => invoke<Track[]>('search', { keywords, offset }),
  myPlaylists: (refresh = false) =>
    invoke<CacheHit<Playlist[]>>('my_playlists', { refresh }),
  playlistTracks: (id: number, refresh = false) =>
    invoke<CacheHit<Track[]>>('playlist_tracks', { id, refresh }),
  songUrl: (id: number) => invoke<string | null>('song_url', { id }),
  /** 听歌打卡：id 歌曲，sourceId 歌单 id（没有就 0），time 本次听了几秒 */
  scrobble: (id: number, sourceId: number, time: number) =>
    invoke<void>('scrobble', { id, sourceId, time }),
  songPlaySrc: (id: number) => invoke<PlaySrc | null>('song_play_src', { id }),
  cacheStats: () => invoke<CacheStats>('cache_stats'),
  cacheClear: () => invoke<CacheStats>('cache_clear'),
  getSettings: () => invoke<Settings>('get_settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  getPlaybackSession: () => invoke<PlaybackSession>('get_playback_session'),
  savePlaybackSession: (session: PlaybackSession) =>
    invoke<void>('save_playback_session', { session }),
  scanLocal: () => invoke<Track[]>('scan_local'),
  likedIds: () => invoke<number[]>('liked_ids'),
  likeTrack: (id: number, like: boolean) => invoke<void>('like_track', { id, like }),
  playlistSubscribe: (id: number, subscribe: boolean) =>
    invoke<void>('playlist_subscribe', { id, subscribe }),
  playlistDelete: (id: number) => invoke<void>('playlist_delete', { id }),
  lyric: (id: number) => invoke<LyricPayload>('get_lyric', { id }),
  localLyric: (path: string) => invoke<LyricPayload>('get_local_lyric', { path }),
  showMainWindow: () => invoke<void>('show_main_window'),
  quitApp: () => invoke<void>('quit_app'),

  localPlaylistsList: () => invoke<LocalPlaylist[]>('local_playlists_list'),
  localPlaylistCreate: (name: string) => invoke<LocalPlaylist>('local_playlist_create', { name }),
  localPlaylistRename: (id: string, name: string) =>
    invoke<LocalPlaylist>('local_playlist_rename', { id, name }),
  localPlaylistDelete: (id: string) => invoke<void>('local_playlist_delete', { id }),
  localPlaylistGet: (id: string) => invoke<LocalPlaylist>('local_playlist_get', { id }),
  localPlaylistAddTrack: (id: string, track: Track) =>
    invoke<LocalPlaylist>('local_playlist_add_track', { id, track }),
  localPlaylistRemoveTrack: (id: string, trackId: string, index?: number | null) =>
    invoke<LocalPlaylist>('local_playlist_remove_track', { id, trackId, index: index ?? null }),
  localPlaylistMoveTrack: (id: string, from: number, to: number) =>
    invoke<LocalPlaylist>('local_playlist_move_track', { id, from, to }),
  localPlaylistSetTracks: (id: string, tracks: Track[]) =>
    invoke<LocalPlaylist>('local_playlist_set_tracks', { id, tracks }),
};
