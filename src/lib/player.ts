// 播放器：一个 <audio> + 队列。本地文件走 asset 协议，网易云按需取 URL。
// 队列 / 当前曲 / 进度写入 playback.json（防抖），启动时恢复。
import { reactive } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import { api } from './api';
import { isAndroid, nativeCall, nativeListen } from './native';
import type { PlaybackSession, Track } from './types';

export type Repeat = 'off' | 'all' | 'one';

const audio = new Audio();

export const player = reactive({
  queue: [] as Track[],
  /** 播放顺序：queue 的下标序列（随机时被打乱） */
  order: [] as number[],
  /** 在 order 中的位置 */
  pos: -1,
  playing: false,
  shuffle: false,
  repeat: 'off' as Repeat,
  currentTime: 0,
  duration: 0,
  volume: 0.8,
  error: '' as string,
  /** 当前队列来自哪里（每日推荐 / 某个歌单名 / 某位歌手），播放页显示「来源」 */
  sourceLabel: '' as string,
  /** 来源标识（如 pl:123），用于侧栏判断正在播放的是哪张歌单 */
  sourceKey: '' as string,
});

export function current(): Track | null {
  const i = player.order[player.pos];
  return i === undefined ? null : player.queue[i] ?? null;
}

function buildOrder(startIndex: number) {
  const idx = player.queue.map((_, i) => i);
  if (!player.shuffle) {
    player.order = idx;
    player.pos = startIndex;
    return;
  }
  const rest = idx.filter((i) => i !== startIndex);
  for (let i = rest.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [rest[i], rest[j]] = [rest[j], rest[i]];
  }
  player.order = [startIndex, ...rest];
  player.pos = 0;
}

/** Android：后台播放走原生 Media3 服务（WebView <audio> 熄屏后会被挂起） */
const NATIVE = isAndroid;
/** 原生端最近一次状态 */
const nat = { hasSrc: false, paused: true, time: 0 };

async function resolveSrc(t: Track): Promise<string | null> {
  if (NATIVE) {
    if (t.source === 'local' && t.path) return t.path; // content:// 或绝对路径
    if (t.source === 'netease' && t.ncmId != null) {
      const src = await api.songPlaySrc(t.ncmId);
      if (!src) return null;
      if (src.kind === 'file') return src.value;
      return src.value.replace(/^http:\/\//i, 'https://');
    }
    return null;
  }
  if (t.source === 'local' && t.path) return convertFileSrc(t.path);
  if (t.source === 'netease' && t.ncmId != null) {
    const src = await api.songPlaySrc(t.ncmId);
    if (!src) return null;
    if (src.kind === 'file') return convertFileSrc(src.value);
    // 防御：后端已升 https，这里再兜一层，避免旧会话/异常路径残留 http
    return src.value.replace(/^http:\/\//i, 'https://');
  }
  return null;
}

let loadToken = 0;
let suppressPersist = false;

/** 连续加载失败的曲目数：整张歌单都放不出来时别无限往下跳 */
let failStreak = 0;
const MAX_AUTO_SKIP = 8;

/* ---------- 听歌打卡：把听歌时长同步到网易云（听歌排行 / 统计） ---------- */
const SCROBBLE_MIN = 30; // 至少听 30 秒才算一次有效播放
const scrobble = {
  /** 当前曲目的唯一标识（歌曲 id + 来源），同一首自愈重载时不重置 */
  key: '',
  id: 0, // 网易云歌曲 id；0 = 本地歌曲，不上报
  sourceId: 0, // 来源歌单 id，没有就 0
  played: 0, // 本次实际听了几秒
  sent: false,
};
let scrobblePos = 0; // 上次统计到的播放位置，用来算增量（跳转不计）

function sourceIdOf(key: string): number {
  const m = /^pl:(\d+)$/.exec(key);
  return m ? Number(m[1]) : 0;
}

/** 只在真正往前走时累计，拖进度条 / 来回切歌不会虚增时长 */
function addPlayed(sec: number) {
  if (!scrobble.id || scrobble.sent) return;
  if (sec > 0 && sec < 2) scrobble.played += sec;
}

/** 换到新歌：先把上一首够时长的上报掉，再开始记这首 */
function beginScrobble(t: Track) {
  const key = `${t.id}|${player.sourceKey}`;
  if (scrobble.key === key) {
    scrobblePos = 0;
    return;
  }
  flushScrobble();
  scrobble.key = key;
  scrobble.id = t.source === 'netease' && t.ncmId != null ? t.ncmId : 0;
  scrobble.sourceId = sourceIdOf(player.sourceKey);
  scrobble.played = 0;
  scrobble.sent = false;
  scrobblePos = 0;
}

/** 上报一次（每首最多一次，失败静默，不打扰听歌） */
function flushScrobble(force = false) {
  if (!scrobble.id || scrobble.sent) return;
  if (scrobble.played < (force ? 10 : SCROBBLE_MIN)) return;
  scrobble.sent = true;
  const secs = Math.max(1, Math.round(scrobble.played));
  void api.scrobble(scrobble.id, scrobble.sourceId, secs).catch(() => {});
}

/** 后端 / WebView 的原始错误翻成人话（网易云偶发 400 "Unknown error"） */
function friendlyError(e: unknown): string {
  const s = String(e ?? '');
  if (/Invalid parameter|Unknown error/i.test(s)) return '网易云接口繁忙，没给播放地址';
  if (/Authentication|登录|login/i.test(s)) return '登录已失效，请重新扫码登录';
  return s || '未知错误';
}

/** 这首放不了：显示原因并自动跳下一首；连续失败太多就停下等用户处理 */
function skipAfterFailure(title: string, why: string) {
  failStreak++;
  // 队列里就这一首：没有下一首可跳，直接停
  if (failStreak > MAX_AUTO_SKIP || player.order.length <= 1) {
    player.playing = false;
    player.error =
      player.order.length <= 1
        ? `「${title}」无法播放（${why}）`
        : `连续 ${MAX_AUTO_SKIP} 首无法播放（${why}），请检查网络或重新登录`;
    schedulePersist(300);
    return;
  }
  player.error = `「${title}」暂时无法播放（${why}），已跳过`;
  schedulePersist(300);
  const token = loadToken;
  window.setTimeout(() => {
    // next(false)：单曲循环时也别把这首再拉回来重试
    if (loadToken === token) next(false);
  }, 900);
}

function isAbortError(e: unknown): boolean {
  return (
    (typeof DOMException !== 'undefined' && e instanceof DOMException && e.name === 'AbortError') ||
    (!!e && typeof e === 'object' && 'name' in e && (e as { name: string }).name === 'AbortError')
  );
}

async function loadCurrent(autoplay = true, seekTo?: number) {
  const t = current();
  if (!t) return;
  beginScrobble(t);
  // 自愈 / 卡顿重载会把进度挪动一下，别把这次跳变算成听歌时长
  scrobblePos = seekTo ?? 0;
  const token = ++loadToken;
  player.error = '';
  try {
    const src = await resolveSrc(t);
    if (token !== loadToken) return;
    if (!src) {
      skipAfterFailure(t.title, '无版权或需要 VIP');
      return;
    }
    if (NATIVE) {
      const target = seekTo != null && seekTo > 0 ? seekTo : 0;
      await nativeCall('load', {
        url: src,
        id: t.id,
        title: t.title,
        artist: t.artists.join(' / '),
        album: t.album,
        artwork: t.cover ? t.cover.replace(/^http:\/\//i, 'https://') + '?param=512y512' : '',
        position: target,
        autoplay,
      });
      if (token !== loadToken) return;
      nat.hasSrc = true;
      nat.time = target;
      player.currentTime = target;
      if (t.durationMs) player.duration = t.durationMs / 1000;
      if (!autoplay) player.playing = false;
      failStreak = 0;
      return;
    }
    audio.src = src;
    // 显式 load，避免沿用上一曲缓冲状态
    audio.load();
    const target = seekTo != null && seekTo > 0 ? seekTo : 0;
    if (target > 0) {
      await new Promise<void>((resolve) => {
        const done = () => {
          try {
            audio.currentTime = Math.min(target, audio.duration || target);
          } catch {
            /* ignore */
          }
          audio.removeEventListener('loadedmetadata', done);
          resolve();
        };
        if (audio.readyState >= 1) done();
        else audio.addEventListener('loadedmetadata', done);
      });
      if (token !== loadToken) return;
      player.currentTime = audio.currentTime;
    }
    if (autoplay) {
      try {
        await audio.play();
      } catch (e) {
        // 切歌时前一次 play() 被 abort 是正常的，不当错误
        if (token !== loadToken || isAbortError(e)) return;
        throw e;
      }
    } else {
      // 预加载到可 seek，界面显示曲目与进度，等用户按播放
      player.playing = false;
    }
    failStreak = 0;
  } catch (e) {
    if (token !== loadToken || isAbortError(e)) return;
    skipAfterFailure(t.title, friendlyError(e));
  } finally {
    if (token === loadToken) schedulePersist(400);
  }
}

/** 把整张列表设为队列，并从 startIndex 开始往后播放 */
export function playList(list: Track[], startIndex = 0, label = '', sourceKey = '') {
  player.sourceLabel = label;
  player.sourceKey = sourceKey;
  failStreak = 0;
  // 明确重新开一局：同一首歌再播一次也要重新打卡
  scrobble.key = '';
  player.queue = [...list];
  buildOrder(Math.max(0, Math.min(startIndex, list.length - 1)));
  void loadCurrent();
}

/** 追加到队列末尾（可混合本地与网易云歌曲） */
export function enqueue(t: Track) {
  player.queue.push(t);
  player.order.push(player.queue.length - 1);
  if (player.pos < 0) {
    player.pos = player.order.length - 1;
    void loadCurrent();
  } else {
    schedulePersist(400);
  }
}

export function togglePlay() {
  if (NATIVE) {
    if (!nat.hasSrc) return void loadCurrent(true);
    void nativeCall(player.playing ? 'pause' : 'play').catch(
      (e) => (player.error = friendlyError(e)),
    );
    schedulePersist(300);
    return;
  }
  if (!audio.src) return void loadCurrent(true);
  if (audio.paused) {
    void audio.play().catch((e) => {
      if (!isAbortError(e)) player.error = friendlyError(e);
    });
  } else audio.pause();
  schedulePersist(300);
}

export function next(auto = false) {
  if (!player.order.length) return;
  if (auto && player.repeat === 'one') {
    if (NATIVE) {
      void nativeCall('seek', { position: 0 }).then(() => nativeCall('play'));
      return;
    }
    audio.currentTime = 0;
    return void audio.play().catch(() => {});
  }
  if (player.pos + 1 < player.order.length) player.pos++;
  else if (player.repeat !== 'off' || !auto) player.pos = 0;
  else {
    player.playing = false;
    schedulePersist(300);
    return;
  }
  void loadCurrent();
}

export function prev() {
  if (!player.order.length) return;
  if (curTime() > 3) {
    seek(0);
    schedulePersist(300);
    return;
  }
  player.pos = player.pos > 0 ? player.pos - 1 : player.order.length - 1;
  void loadCurrent();
}

function curTime(): number {
  return NATIVE ? nat.time : audio.currentTime;
}

export function seek(sec: number) {
  if (NATIVE) {
    nat.time = sec;
    player.currentTime = sec;
    void nativeCall('seek', { position: sec });
    schedulePersist(400);
    return;
  }
  audio.currentTime = sec;
  player.currentTime = sec;
  schedulePersist(400);
}

export function setVolume(v: number, opts?: { persist?: boolean }) {
  const n = Math.min(1, Math.max(0, Number.isFinite(v) ? v : 0.8));
  player.volume = n;
  audio.volume = n;
  if (NATIVE) void nativeCall('setVolume', { volume: n }).catch(() => {});
  if (opts?.persist === false) return;
  void import('./session').then(({ session, persistPlaybackSettings }) => {
    session.settings.volume = n;
    persistPlaybackSettings();
  });
}

/** 启动时从 settings 恢复随机/循环（不写回磁盘） */
export function applyPlaybackPrefs(shuffle: boolean, repeat: Repeat) {
  player.shuffle = !!shuffle;
  player.repeat = repeat === 'all' || repeat === 'one' ? repeat : 'off';
}

export function toggleShuffle() {
  const cur = player.order[player.pos] ?? 0;
  player.shuffle = !player.shuffle;
  if (player.queue.length) buildOrder(cur);
  void import('./session').then(({ session, persistPlaybackSettings }) => {
    session.settings.shuffle = player.shuffle;
    persistPlaybackSettings();
  });
  schedulePersist(400);
}

export type PlayMode = 'order' | 'loop' | 'one' | 'shuffle';

/** 当前播放模式：顺序 → 列表循环 → 单曲循环 → 随机 */
export function playMode(): PlayMode {
  if (player.shuffle) return 'shuffle';
  if (player.repeat === 'one') return 'one';
  if (player.repeat === 'all') return 'loop';
  return 'order';
}

/** 一个按钮循环切换四种模式 */
export function cyclePlayMode() {
  const next: Record<PlayMode, PlayMode> = {
    order: 'loop',
    loop: 'one',
    one: 'shuffle',
    shuffle: 'order',
  };
  const target = next[playMode()];
  const cur = player.order[player.pos] ?? 0;
  player.shuffle = target === 'shuffle';
  player.repeat = target === 'one' ? 'one' : target === 'loop' ? 'all' : 'off';
  if (player.queue.length) buildOrder(cur);
  void import('./session').then(({ session, persistPlaybackSettings }) => {
    session.settings.shuffle = player.shuffle;
    session.settings.repeat = player.repeat;
    persistPlaybackSettings();
  });
  schedulePersist(400);
}

export function cycleRepeat() {
  player.repeat = player.repeat === 'off' ? 'all' : player.repeat === 'all' ? 'one' : 'off';
  void import('./session').then(({ session, persistPlaybackSettings }) => {
    session.settings.repeat = player.repeat;
    persistPlaybackSettings();
  });
}

function snapshot(): PlaybackSession {
  return {
    queue: player.queue.slice(0, 1000),
    order: [...player.order],
    pos: player.pos,
    currentTime: curTime() || player.currentTime || 0,
    wasPlaying: false,
  };
}

let persistTimer: number | undefined;
let lastTimePersist = 0;

export function schedulePersist(delayMs = 800) {
  if (suppressPersist) return;
  if (persistTimer) window.clearTimeout(persistTimer);
  persistTimer = window.setTimeout(() => {
    void api.savePlaybackSession(snapshot()).catch(() => {});
  }, delayMs);
}

/** 从 playback.json 恢复队列与进度；一律暂停在已存进度，不自动播放 */
export async function restorePlaybackSession() {
  suppressPersist = true;
  try {
    const snap = await api.getPlaybackSession();
    if (!snap?.queue?.length) return;
    player.queue = snap.queue;
    const order = (snap.order ?? []).filter((i) => i >= 0 && i < player.queue.length);
    if (order.length === player.queue.length) {
      player.order = order;
      player.pos =
        snap.pos >= 0 && snap.pos < order.length ? snap.pos : 0;
    } else {
      buildOrder(Math.max(0, Math.min(snap.pos ?? 0, player.queue.length - 1)));
    }
    const seekTo = Math.max(0, Number(snap.currentTime) || 0);
    await loadCurrent(false, seekTo);
  } catch (e) {
    console.warn('restore playback failed', e);
  } finally {
    suppressPersist = false;
    schedulePersist(1000);
  }
}

audio.addEventListener('play', () => {
  player.playing = true;
  player.error = '';
  failStreak = 0;
  schedulePersist(500);
});
audio.addEventListener('pause', () => {
  player.playing = false;
  schedulePersist(300);
});
audio.addEventListener('timeupdate', () => {
  const pos = audio.currentTime;
  if (!audio.paused) addPlayed(pos - scrobblePos);
  scrobblePos = pos;
  player.currentTime = pos;
  const now = Date.now();
  // 进度约每 2s 落盘一次，避免狂写
  if (now - lastTimePersist > 2000) {
    lastTimePersist = now;
    schedulePersist(1500);
  }
});
audio.addEventListener('durationchange', () => (player.duration = audio.duration || 0));
// 拖进度条：把基准位置挪过去，跳过去的部分不算进听歌时长
audio.addEventListener('seeking', () => (scrobblePos = audio.currentTime));
audio.addEventListener('ended', () => {
  flushScrobble(true);
  next(true);
});
audio.addEventListener('error', () => {
  if (NATIVE) return;
  // 1 = MEDIA_ERR_ABORTED（切歌打断），忽略
  const code = audio.error?.code;
  if (code === 1) return;
  const t = current();
  if (!t) return;
  void (async () => {
    player.error = `播放中断，正在重连：${t.title}`;
    for (let attempt = 0; attempt < 2; attempt++) {
      if (await recoverCurrent()) return;
      await new Promise((r) => setTimeout(r, 700 * (attempt + 1)));
    }
    player.error = `播放出错，已跳过：${t.title}`;
    next(false);
  })();
});

/**
 * 自愈：重新取一次可用地址（绕过磁盘缓存，从原进度继续）。
 * 网易云直链有效期有限（通常 20 分钟左右），长会话里会突然 403 导致"没声音"。
 */
async function recoverCurrent(): Promise<boolean> {
  if (NATIVE) return false; // 安卓由原生播放器自己做错误处理
  const t = current();
  if (!t) return false;
  if (recovering) return false;
  recovering = true;
  const token = ++loadToken;
  try {
    const pos = audio.currentTime || 0;
    let src: string | null = null;
    if (t.source === 'netease' && t.ncmId != null) {
      src = await api.songUrl(t.ncmId).catch(() => null);
    } else if (t.path) {
      src = convertFileSrc(t.path);
    }
    if (!src) return false;
    if (token !== loadToken) return false;
    audio.src = src;
    audio.load();
    await new Promise<void>((resolve) => {
      const done = () => {
        audio.removeEventListener('loadedmetadata', done);
        resolve();
      };
      audio.addEventListener('loadedmetadata', done);
      setTimeout(done, 4000);
    });
    if (token !== loadToken) return false;
    if (pos > 0.5) {
      try {
        audio.currentTime = Math.min(pos, audio.duration || pos);
      } catch {
        /* ignore */
      }
    }
    await audio.play();
    player.error = '';
    return true;
  } catch {
    return false;
  } finally {
    recovering = false;
  }
}

// 看门狗：明明在播但进度长时间不动（缓冲突发失败、静默 403），也触发一次自愈
let lastTickPos = -1;
let stallSince = 0;
let recovering = false;
window.setInterval(() => {
  if (NATIVE) return; // 原生端 audio 元素没在用，别让它触发自愈
  if (!player.playing) {
    lastTickPos = -1;
    stallSince = 0;
    return;
  }
  const now = Date.now();
  if (Math.abs(audio.currentTime - lastTickPos) > 0.3) {
    lastTickPos = audio.currentTime;
    stallSince = 0;
    return;
  }
  if (!stallSince) {
    stallSince = now;
    return;
  }
  if (now - stallSince > 12000) {
    stallSince = 0;
    void recoverCurrent().then((ok) => {
      if (!ok) next(false);
    });
  }
}, 4000);
audio.volume = player.volume;

if (NATIVE) {
  // 安卓端看门狗：进度 20 秒不动就重新加载当前曲目，连续两次失败才跳过
  let lastNatPos = -1;
  let natStall = 0;
  let natRetries = 0;
  window.setInterval(() => {
    if (!player.playing) {
      lastNatPos = -1;
      natStall = 0;
      return;
    }
    if (Math.abs(nat.time - lastNatPos) > 0.3) {
      lastNatPos = nat.time;
      natStall = 0;
      natRetries = 0;
      return;
    }
    if (!natStall) {
      natStall = Date.now();
      return;
    }
    if (Date.now() - natStall < 20000) return;
    natStall = 0;
    const t = current();
    if (!t) return;
    if (natRetries >= 2) {
      natRetries = 0;
      player.error = `播放中断，已跳过：${t.title}`;
      next(false);
      return;
    }
    natRetries++;
    const pos = player.currentTime || 0;
    void loadCurrent(true, pos).catch(() => {});
  }, 5000);

  let lastPlaying = false;
  void nativeListen((e) => {
    switch (e.type) {
      case 'state':
        nat.time = e.position;
        nat.paused = !e.playWhenReady;
        player.currentTime = e.position;
        if (e.duration > 0) player.duration = e.duration;
        // 缓冲中仍视为播放态，避免按钮闪烁
        player.playing = e.playing || (e.playWhenReady && e.buffering);
        if (player.playing) addPlayed(e.position - scrobblePos);
        scrobblePos = e.position;
        if (player.playing !== lastPlaying) {
          lastPlaying = player.playing;
          if (player.playing) player.error = '';
          schedulePersist(400);
        } else {
          const now = Date.now();
          if (now - lastTimePersist > 2000) {
            lastTimePersist = now;
            schedulePersist(1500);
          }
        }
        break;
      case 'ended':
        flushScrobble(true);
        next(true);
        break;
      case 'error': {
        const t = current();
        if (!t) break;
        player.error = `播放中断，正在重连：${t.title}`;
        console.warn(e.message);
        void (async () => {
          const pos = player.currentTime || 0;
          for (let i = 0; i < 2; i++) {
            await new Promise((r) => setTimeout(r, 700 * (i + 1)));
            if (current()?.id !== t.id) return; // 已经换歌了就别管
            try {
              await loadCurrent(true, pos);
              return;
            } catch {
              /* 继续重试 */
            }
          }
          player.error = `播放出错，已跳过：${t.title}`;
          next(false);
        })();
        break;
      }
      case 'remote':
        if (e.action === 'next') next();
        else prev();
        break;
      case 'back':
        // 播放页打开时先关闭，否则退到后台（不销毁，播放继续）
        void import('./session').then(({ session, closeNowPlaying }) => {
          if (session.nowPlaying) closeNowPlaying();
          else void nativeCall('moveToBack');
        });
        break;
    }
  }).catch((e) => console.warn('native player listen failed', e));
} else if ('mediaSession' in navigator) {
  navigator.mediaSession.setActionHandler('play', togglePlay);
  navigator.mediaSession.setActionHandler('pause', togglePlay);
  navigator.mediaSession.setActionHandler('nexttrack', () => next());
  navigator.mediaSession.setActionHandler('previoustrack', prev);
}
