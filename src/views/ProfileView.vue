<script setup lang="ts">
// 个人主页：布局参考网易云个人页（大图背景 + 大头像 + 标签页 + 封面网格），
// 去掉笔记/播客，功能只留：音乐（歌单）、关注、粉丝；点歌手进歌手主页看作品。
import { computed, nextTick, onActivated, onMounted, onUnmounted, ref, watch } from 'vue';
import { api } from '../lib/api';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { coverSrc } from '../lib/format';
import {
  go,
  page as navPage,
  pendingPlaylistId,
  bumpSidebarPlaylists,
  playlistTracksTick,
  refreshTick,
  setDetailCloser,
} from '../lib/nav';
import { playList } from '../lib/player';
import { session } from '../lib/session';
import type { Playlist, Track, UserBrief, UserProfile } from '../lib/types';
import Icon from '../components/Icon.vue';
import TrackList from '../components/TrackList.vue';
import ArtistPane from './ArtistPane.vue';

/** 当前看的是谁；null = 自己 */
const viewUid = ref<number | null>(null);
/** 从关注列表点进来的歌手，直接走歌手主页 */
const viewIsArtist = ref(false);

const data = ref<UserProfile | null>(null);
const loading = ref(false);
const err = ref('');

const tab = ref<'music' | 'follows' | 'followeds'>('music');

/** 音乐页：创建 / 收藏 */
const plFilter = ref<'created' | 'collected'>('created');
type PlaylistViewMode = 'grid' | 'list';

function readPlaylistView(): PlaylistViewMode {
  try {
    return localStorage.getItem('slim.playlists.view') === 'list' ? 'list' : 'grid';
  } catch {
    return 'grid';
  }
}

/** 歌单展示方式：大图网格 / 单行列表 */
const plView = ref<PlaylistViewMode>(readPlaylistView());
const playlists = ref<Playlist[]>([]);
const plLoading = ref(false);

watch(plView, (mode) => {
  try {
    localStorage.setItem('slim.playlists.view', mode);
  } catch {
    /* 本地存储不可用时只保留本次会话状态 */
  }
});

/** 展开某个歌单的歌曲 */
const openPl = ref<Playlist | null>(null);
const plTracks = ref<Track[]>([]);
const plTracksLoading = ref(false);
const detailEl = ref<HTMLElement | null>(null);
/** 歌手页里是否展开了某张专辑（用于页头返回按钮） */
const albumOpen = ref(false);
const artistRef = ref<{ closeAlbum: () => void } | null>(null);

/** 关注 / 粉丝列表 */
const artists = ref<UserBrief[]>([]);
const users = ref<UserBrief[]>([]);
const more = ref(false);
const cursor = ref('0');
const listLoading = ref(false);
const listErr = ref('');
const PAGE = 30;

/** 看自己的关注：用混合接口，能区分歌手 */
const mixedMode = computed(() => viewUid.value === null && tab.value === 'follows');
const loadedCount = computed(() => artists.value.length + users.value.length);

const shownPlaylists = computed(() =>
  playlists.value.filter((p) =>
    plFilter.value === 'created' ? p.owned || p.isLiked : p.subscribed,
  ),
);

function fmtHours(secs: number): string {
  if (!secs || secs <= 0) return '—';
  if (secs < 3600) return `${Math.max(1, Math.round(secs / 60))} 分钟`;
  const h = secs / 3600;
  return `${h >= 10000 ? Math.round(h) : h.toFixed(h < 10 ? 1 : 0)} 小时`;
}

function fmtCompact(n: number): string {
  if (n >= 100000000) return `${(n / 100000000).toFixed(1)} 亿`;
  if (n >= 10000) return `${(n / 10000).toFixed(1)} 万`;
  return String(n ?? 0);
}

/** 昵称下面那行小字：有简介就用简介；歌手没有简介就留空 */
function subline(u: UserBrief): string {
  if (u.signature) return u.signature;
  return u.isArtist ? '' : '暂无简介';
}

function resetList() {
  artists.value = [];
  users.value = [];
  cursor.value = '0';
  more.value = false;
  listErr.value = '';
}

function resetDetail() {
  openPl.value = null;
  plTracks.value = [];
}

async function load() {
  if (!session.profile) return;
  loading.value = true;
  err.value = '';
  data.value = null;
  playlists.value = [];
  resetList();
  resetDetail();
  if (viewIsArtist.value) {
    // 歌手主页由 ArtistPane 自己拉数据
    loading.value = false;
    return;
  }
  try {
    data.value = await api.userProfile(viewUid.value ?? undefined);
    await Promise.all([
      loadPlaylists(),
      // 只有停在「关注/粉丝」页签时才需要拉列表
      tab.value === 'music' ? Promise.resolve() : loadList(true),
    ]);
    await consumePendingPlaylist();
  } catch (e) {
    err.value = String(e);
    data.value = null;
  } finally {
    loading.value = false;
  }
}

async function loadPlaylists() {
  const uid = data.value?.userId;
  if (!uid) return;
  plLoading.value = true;
  try {
    playlists.value = await api.userPlaylistsOf(uid);
    // 没有自建歌单时默认看收藏
    if (!playlists.value.some((p) => p.owned || p.isLiked)) plFilter.value = 'collected';
  } catch {
    playlists.value = [];
  } finally {
    plLoading.value = false;
  }
}

/** 在网易云里新建歌单（会同步到账号） */
async function createNeteasePlaylist() {
  const name = prompt('新建歌单名称', '新歌单');
  if (!name?.trim()) return;
  try {
    await api.playlistCreate(name.trim());
    await loadPlaylists();
    bumpSidebarPlaylists();
  } catch (e) {
    alert(String(e));
  }
}

/** 侧栏点进来的歌单：拉齐数据后直接打开 */
async function consumePendingPlaylist() {
  const id = pendingPlaylistId.value;
  if (id == null) return;
  pendingPlaylistId.value = null;
  const uid = data.value?.userId;
  if (!uid) return;
  let found = playlists.value.find((p) => p.id === id);
  if (!found) {
    // 列表里没有（还没加载过 / 数据旧了）就重新拉一次
    try {
      playlists.value = await api.userPlaylistsOf(uid);
    } catch {
      return;
    }
    found = playlists.value.find((p) => p.id === id);
  }
  if (found) {
    tab.value = 'music';
    // 已经在看这张就不动了（openPlaylist 对同一张是"再点一次收起"）
    if (openPl.value?.id !== found.id) await openPlaylist(found);
  }
}

/** 点歌单卡片：在下面展开歌曲 */
async function openPlaylist(p: Playlist) {
  if (openPl.value?.id === p.id) {
    resetDetail();
    return;
  }
  openPl.value = p;
  plTracks.value = [];
  plTracksLoading.value = true;
  // 详情在网格下方，滚过去让用户看到点开的歌单
  await nextTick();
  detailEl.value?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  try {
    const hit = await api.playlistTracks(p.id, false);
    if (openPl.value?.id === p.id) plTracks.value = hit.data;
    if (hit.fromCache) {
      // 缓存可能是旧的：后台再拉一次最新的
      const fresh = await api.playlistTracks(p.id, true);
      if (openPl.value?.id === p.id) plTracks.value = fresh.data;
    }
  } catch {
    plTracks.value = [];
  } finally {
    plTracksLoading.value = false;
  }
}

/** 卡片上的播放按钮：直接开播整张歌单 */
async function playPlaylist(p: Playlist) {
  try {
    const hit = await api.playlistTracks(p.id, false);
    if (hit.data.length) playList(hit.data, 0, p.name);
  } catch {
    /* 拿不到就算了 */
  }
}

/** 点列表里的人 → 看他的主页 */
async function openUser(u: UserBrief) {
  if (u.userId === data.value?.userId && !viewIsArtist.value) return;
  viewUid.value = u.userId;
  viewIsArtist.value = u.isArtist;
  await load();
}

function closeDetail() {
  if (openPl.value) {
    resetDetail();
    return;
  }
  artistRef.value?.closeAlbum();
}

async function backToSelf() {
  viewUid.value = null;
  viewIsArtist.value = false;
  await load();
}

async function loadList(reset: boolean) {
  const uid = data.value?.userId;
  if (!uid) return;
  if (reset) resetList();
  listLoading.value = true;
  listErr.value = '';
  try {
    if (mixedMode.value) {
      const page = await api.followsMixed(cursor.value, 50);
      for (const u of page.users) (u.isArtist ? artists.value : users.value).push(u);
      cursor.value = page.cursor;
      more.value = page.more;
    } else {
      const offset = reset ? 0 : loadedCount.value;
      const page = await api.userRelation(uid, tab.value === 'follows', offset, PAGE);
      users.value = reset ? page.users : [...users.value, ...page.users];
      more.value = page.more;
    }
  } catch (e) {
    listErr.value = String(e);
    if (reset) resetList();
  } finally {
    listLoading.value = false;
  }
}

async function switchTab(t: 'music' | 'follows' | 'followeds') {
  if (tab.value === t) return;
  tab.value = t;
  resetDetail();
  resetList();
  if (t !== 'music') await loadList(true);
}

// 顶栏刷新 -> 重新拉数据
watch(refreshTick, () => void load());

// 每次切回个人主页，歌单列表都重新拉一遍（在网易云那边新建/删除了能立刻看到）
watch(navPage, (p) => {
  if (p === 'profile' && data.value && viewUid.value === null && !viewIsArtist.value) {
    void loadPlaylists();
  }
});

// 侧栏点歌单：不管个人主页是不是已经打开过，都要直接进那张歌单
watch(pendingPlaylistId, async (id) => {
  if (id == null) return;
  // 只有自己的歌单能从侧栏打开，先切回自己的主页
  if (viewUid.value !== null || viewIsArtist.value) {
    viewUid.value = null;
    viewIsArtist.value = false;
    await load(); // load 内部会消费 pending
    return;
  }
  if (!data.value) {
    await load();
    return;
  }
  await consumePendingPlaylist();
});

// KeepAlive 缓存后重新进入个人主页时，也要把待打开的歌单消费掉
onActivated(async () => {
  if (pendingPlaylistId.value == null) return;
  if (!data.value) {
    await load();
    return;
  }
  await consumePendingPlaylist();
});

// 顶栏返回键：有内层详情先关掉它
onMounted(() => {
  setDetailCloser(() => {
    // 只有停在个人主页时才接管返回键
    if (navPage.value !== 'profile') return false;
    if (openPl.value) {
      resetDetail();
      return true;
    }
    if (albumOpen.value) {
      artistRef.value?.closeAlbum();
      return true;
    }
    if (viewUid.value !== null) {
      void backToSelf();
      return true;
    }
    return false;
  });
});
onUnmounted(() => setDetailCloser(null));

// 在别处给歌单加了/删了歌：打开着的歌单立刻刷新
watch(playlistTracksTick, async () => {
  if (!openPl.value) return;
  try {
    const fresh = await api.playlistTracks(openPl.value.id, true);
    if (openPl.value) plTracks.value = fresh.data;
  } catch {
    /* 忽略 */
  }
  void loadPlaylists();
});

// 从别的窗口切回来时自动同步：歌单列表 + 当前打开的歌单歌曲
let unlistenFocus: (() => void) | undefined;
onMounted(async () => {
  unlistenFocus = await getCurrentWindow()
    .onFocusChanged(async ({ payload }) => {
      if (!payload || navPage.value !== 'profile' || viewIsArtist.value) return;
      await loadPlaylists();
      if (openPl.value) {
        try {
          const fresh = await api.playlistTracks(openPl.value.id, true);
          if (openPl.value) plTracks.value = fresh.data;
        } catch {
          /* 忽略 */
        }
      }
    })
    .catch(() => undefined);
});
onUnmounted(() => unlistenFocus?.());

onMounted(load);
</script>

<template>
  <section class="profile">

    <div v-if="!session.profile" class="card logged-out">
      <p class="muted">登录网易云账号后才能查看个人主页、关注和粉丝。</p>
      <button @click="go('settings')">去设置页登录</button>
    </div>

    <!-- 歌手：作品优先 -->
    <ArtistPane
      v-else-if="viewIsArtist && viewUid !== null"
      ref="artistRef"
      :key="viewUid"
      :id="viewUid"
      @album-change="albumOpen = $event"
    />

    <template v-else>
      <p v-if="loading && !data" class="muted">加载中…</p>
      <p v-if="err" class="error">{{ err }}</p>

      <template v-if="data">
        <!-- 顶部大图：背景模糊，参考网易云个人页 -->
        <div v-if="!openPl" class="hero">
          <div class="hero-inner">
            <img v-if="data.avatar" class="avatar" :src="coverSrc(data.avatar, '300y300')" alt="" />
            <div v-else class="avatar placeholder">{{ data.nickname.slice(0, 1) }}</div>
            <div class="meta">
              <div class="name">
                {{ data.nickname }}
                <span class="lv">LV.{{ data.level }}</span>
              </div>
              <div class="nums">
                <a @click="switchTab('follows')">关注 {{ fmtCompact(data.follows) }}</a>
                <a @click="switchTab('followeds')">粉丝 {{ fmtCompact(data.followeds) }}</a>
              </div>
              <div class="sign">{{ data.signature || '这个人很懒，什么也没留下' }}</div>
              <div class="chips">
                <span>云龄 {{ data.createDays }} 天</span>
                <span>歌单 {{ data.playlistCount }} 个</span>
                <span>累计听歌 {{ fmtCompact(data.listenSongs) }} 首</span>
                <span>听歌时长 {{ fmtHours(data.listenSecs) }}</span>
              </div>
            </div>
          </div>
        </div>

        <nav v-if="!openPl" class="tabs">
          <a :class="{ on: tab === 'music' }" @click="switchTab('music')">音乐</a>
          <a :class="{ on: tab === 'follows' }" @click="switchTab('follows')">关注</a>
          <a :class="{ on: tab === 'followeds' }" @click="switchTab('followeds')">粉丝</a>
        </nav>

        <!-- 音乐：歌单网格 / 打开后的歌单详情（参考网易云歌单页） -->
        <template v-if="tab === 'music'">
          <div v-if="openPl" ref="detailEl" class="pd">
            <div class="pd-hero">
              <div
                class="pd-bg"
                :style="{ backgroundImage: `url(${coverSrc(openPl.cover, '600y600')})` }"
              ></div>
              <div class="pd-inner">
                <img v-if="openPl.cover" class="pd-cover" :src="coverSrc(openPl.cover, '400y400')" alt="" />
                <div v-else class="pd-cover cover-empty"><Icon name="music" :size="40" /></div>
                <div class="pd-meta">
                  <div class="pd-kind">歌单</div>
                  <h2 class="pd-title">{{ openPl.name }}</h2>
                  <div class="pd-by">
                    <img
                      v-if="data.avatar"
                      class="pd-avatar"
                      :src="coverSrc(data.avatar, '60y60')"
                      alt=""
                    />
                    <span>{{ data.nickname }}</span>
                    <span class="dot">·</span>
                    <span>{{ openPl.trackCount }} 首</span>
                    <template v-if="openPl.playCount">
                      <span class="dot">·</span>
                      <span>播放 {{ fmtCompact(openPl.playCount) }}</span>
                    </template>
                  </div>
                  <div class="pd-actions">
                    <button class="primary" :disabled="!plTracks.length" @click="playList(plTracks, 0, openPl.name)">
                      <Icon name="play" :size="13" /> 播放全部
                    </button>
                                      </div>
                </div>
              </div>
            </div>

            <header class="table-head">
              <span>歌曲</span>
              <span v-if="plTracks.length" class="muted">{{ plTracks.length }} 首</span>
            </header>
            <p v-if="plTracksLoading" class="muted">加载中…</p>
            <p v-else-if="!plTracks.length" class="muted">这张歌单里没有歌</p>
            <TrackList v-else :tracks="plTracks" />
          </div>

          <template v-else>
            <div class="subtabs">
              <a :class="{ on: plFilter === 'created' }" @click="plFilter = 'created'">创建</a>
              <a :class="{ on: plFilter === 'collected' }" @click="plFilter = 'collected'">收藏</a>
              <div class="sub-actions">
                <div class="view-switch" role="group" aria-label="歌单排列方式">
                  <button
                    :class="{ on: plView === 'grid' }"
                    title="大图网格"
                    :aria-pressed="plView === 'grid'"
                    @click="plView = 'grid'"
                  >
                    <Icon name="grid" :size="15" />
                  </button>
                  <button
                    :class="{ on: plView === 'list' }"
                    title="列表排列"
                    :aria-pressed="plView === 'list'"
                    @click="plView = 'list'"
                  >
                    <Icon name="rows" :size="15" />
                  </button>
                </div>
                <button
                  v-if="viewUid === null"
                  class="new-pl"
                  title="在网易云账号里新建歌单"
                  @click="createNeteasePlaylist"
                >
                  ＋ 新建歌单
                </button>
              </div>
            </div>

            <div v-if="plLoading" class="pl-skeleton" :class="plView" aria-hidden="true">
              <template v-if="plView === 'grid'">
                <div v-for="i in 10" :key="i" class="pl-sk-card">
                  <span class="pl-sk-cover"></span>
                  <span class="pl-sk-line"></span>
                  <span class="pl-sk-line short"></span>
                </div>
              </template>
              <template v-else>
                <div v-for="i in 8" :key="i" class="pl-sk-row">
                  <span class="pl-sk-thumb"></span>
                  <span class="pl-sk-copy">
                    <i></i>
                    <i></i>
                  </span>
                </div>
              </template>
            </div>
            <p v-else-if="!shownPlaylists.length" class="muted">
              {{ plFilter === 'created' ? '还没有创建歌单' : '还没有收藏歌单' }}
            </p>

            <div v-else-if="plView === 'grid'" class="grid">
              <div
                v-for="p in shownPlaylists"
                :key="p.id"
                class="pl-card"
                @click="openPlaylist(p)"
              >
                <div class="pl-cover">
                  <img v-if="p.cover" :src="coverSrc(p.cover, '300y300')" alt="" />
                  <div v-else class="cover-empty"><Icon name="music" :size="28" /></div>
                  <span v-if="p.playCount" class="plays">
                    <Icon name="play" :size="9" />{{ fmtCompact(p.playCount || 0) }}
                  </span>
                  <button class="play-btn" title="播放全部" @click.stop="playPlaylist(p)">
                    <Icon name="play" :size="14" />
                  </button>
                </div>
                <div class="pl-name">{{ p.name }}</div>
                <div class="pl-sub muted">{{ p.trackCount }} 首</div>
              </div>
            </div>

            <div v-else class="pl-rows">
              <div
                v-for="p in shownPlaylists"
                :key="p.id"
                class="pl-row"
                role="button"
                tabindex="0"
                @click="openPlaylist(p)"
                @keydown.enter="openPlaylist(p)"
                @keydown.space.prevent="openPlaylist(p)"
              >
                <span class="pl-row-cover">
                  <img v-if="p.cover" :src="coverSrc(p.cover, '120y120')" alt="" />
                  <span v-else class="cover-empty"><Icon name="music" :size="20" /></span>
                </span>
                <span class="pl-row-main">
                  <span class="pl-row-name">{{ p.name }}</span>
                  <span class="pl-row-sub muted">
                    {{ p.trackCount }} 首
                    <template v-if="p.playCount"> · 播放 {{ fmtCompact(p.playCount) }}</template>
                  </span>
                </span>
                <button class="pl-row-play" title="播放全部" @click.stop="playPlaylist(p)">
                  <Icon name="play" :size="14" />
                </button>
              </div>
            </div>
          </template>
        </template>

        <!-- 关注 / 粉丝 -->
        <template v-else>
          <p class="muted hint">
            听歌时长按「听歌排行」里每首的播放次数 × 时长累加估算（本周
            {{ fmtHours(data.weekSecs) }}），网易云没有官方的总时长数据。
          </p>

          <p v-if="listErr" class="error">{{ listErr }}</p>
          <p v-else-if="listLoading && !loadedCount" class="muted">加载中…</p>

          <template v-if="mixedMode">
            <h3 class="list-title">
              关注的歌手
              <span class="muted">· {{ artists.length }}</span>
            </h3>
            <p v-if="!artists.length && !listLoading" class="muted">还没有关注歌手</p>
            <ul class="users">
              <li
                v-for="u in artists"
                :key="'a' + u.userId"
                class="clickable"
                @click="openUser(u)"
              >
                <img v-if="u.avatar" class="mini" :src="coverSrc(u.avatar, '80y80')" alt="" />
                <span v-else class="mini placeholder">{{ u.nickname.slice(0, 1) }}</span>
                <div class="who">
                  <div class="nick">
                    {{ u.nickname }}
                    <span class="tag">歌手</span>
                  </div>
                  <div v-if="subline(u)" class="sign muted">{{ subline(u) }}</div>
                </div>
                <div class="counts muted">{{ fmtCompact(u.songCount) }} 首歌曲</div>
              </li>
            </ul>

            <h3 class="list-title">
              关注的人
              <span class="muted">· {{ users.length }}</span>
            </h3>
            <p v-if="!users.length && !listLoading" class="muted">还没有关注用户</p>
            <ul class="users">
              <li
                v-for="u in users"
                :key="'u' + u.userId"
                class="clickable"
                @click="openUser(u)"
              >
                <img v-if="u.avatar" class="mini" :src="coverSrc(u.avatar, '80y80')" alt="" />
                <span v-else class="mini placeholder">{{ u.nickname.slice(0, 1) }}</span>
                <div class="who">
                  <div class="nick">{{ u.nickname }}</div>
                  <div v-if="subline(u)" class="sign muted">{{ subline(u) }}</div>
                </div>
              </li>
            </ul>
          </template>

          <template v-else>
            <ul class="users">
              <li v-for="u in users" :key="u.userId" class="clickable" @click="openUser(u)">
                <img v-if="u.avatar" class="mini" :src="coverSrc(u.avatar, '80y80')" alt="" />
                <span v-else class="mini placeholder">{{ u.nickname.slice(0, 1) }}</span>
                <div class="who">
                  <div class="nick">{{ u.nickname }}</div>
                  <div v-if="subline(u)" class="sign muted">{{ subline(u) }}</div>
                </div>
                <div class="counts muted">
                  关注 {{ fmtCompact(u.follows) }} · 粉丝 {{ fmtCompact(u.followeds) }}
                </div>
              </li>
            </ul>
            <p v-if="!users.length && !listLoading" class="muted">
              {{ tab === 'follows' ? '还没有关注任何人' : '还没有粉丝' }}
            </p>
          </template>

          <div v-if="more" class="more">
            <button :disabled="listLoading" @click="loadList(false)">
              {{ listLoading ? '加载中…' : '加载更多' }}
            </button>
          </div>
        </template>
      </template>
    </template>
  </section>
</template>

<style scoped>
.head-back {
  width: 32px;
  height: 30px;
  padding: 0;
  border-radius: 9px;
  display: grid;
  place-items: center;
  color: var(--muted);
}
.head-back:hover {
  color: inherit;
}
.card {
  border: 1px solid var(--border);
  border-radius: 14px;
  padding: 16px;
}
.logged-out {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
  max-width: 460px;
}

/* ---------- 顶部大图 ---------- */
.hero {
  position: relative;
}
.hero-inner {
  position: relative;
  display: flex;
  gap: 22px;
  align-items: center;
  padding: 20px 4px 18px;
  color: inherit;
}
.avatar {
  width: 128px;
  height: 128px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  border: 3px solid var(--border);
  background: var(--hover);
}
.avatar.placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 40px;
  color: var(--muted);
}
.meta {
  min-width: 0;
}
.name {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 26px;
  font-weight: 700;
}
.lv {
  font-size: 12px;
  font-weight: 600;
  border: 1px solid rgba(255, 255, 255, 0.6);
  border-radius: 14px;
  padding: 1px 8px;
  opacity: 0.9;
}
.nums {
  display: flex;
  gap: 18px;
  margin-top: 10px;
  font-size: 14px;
}
.nums a {
  cursor: pointer;
  opacity: 0.92;
}
.nums a:hover {
  opacity: 1;
  text-decoration: underline;
}
.hero-inner .sign {
  margin-top: 10px;
  font-size: 13px;
  opacity: 0.85;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  margin-top: 10px;
  font-size: 12px;
  opacity: 0.75;
}

/* ---------- 标签页 ---------- */
.tabs {
  display: flex;
  gap: 4px;
  margin: 14px 0 0;
}
.tabs a {
  padding: 8px 14px;
  cursor: pointer;
  color: var(--muted);
  border-radius: 10px;
  font-size: 15px;
}
.tabs a.on {
  color: inherit;
  font-weight: 600;
  background: var(--accent-soft);
}

.subtabs {
  display: flex;
  align-items: center;
  gap: 4px;
  margin: 14px 0 16px;
  font-size: 13px;
}
.subtabs a {
  cursor: pointer;
  color: var(--muted);
  padding: 6px 12px;
  border-radius: 9px;
}
.subtabs a.on {
  color: var(--accent);
  background: var(--hover);
  font-weight: 600;
}
.sub-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 8px;
}
.view-switch {
  display: inline-flex;
  gap: 2px;
  padding: 2px;
  border-radius: 10px;
  background: var(--hover);
}
.view-switch button {
  width: 30px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 8px;
  display: grid;
  place-items: center;
  background: transparent;
  color: var(--muted);
}
.view-switch button:hover {
  color: inherit;
}
.view-switch button.on {
  background: var(--surface-strong);
  color: var(--text);
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.08);
}
.subtabs .new-pl {
  font-size: 12px;
  padding: 5px 11px;
  border-radius: 999px;
  border: 0;
  background: var(--hover);
}

/* ---------- 歌单网格 ---------- */
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 20px 16px;
}
.pl-card {
  cursor: pointer;
}
.pl-cover {
  position: relative;
  aspect-ratio: 1 / 1;
  border-radius: 12px;
  overflow: hidden;
  background: var(--hover);
}
.pl-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.cover-empty {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--muted);
}
.pl-card.on .pl-cover {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.plays {
  position: absolute;
  top: 6px;
  right: 8px;
  display: flex;
  align-items: center;
  gap: 3px;
  color: #fff;
  font-size: 11px;
  text-shadow: 0 1px 3px rgba(0, 0, 0, 0.7);
}
.play-btn {
  position: absolute;
  right: 10px;
  bottom: 10px;
  width: 32px;
  height: 32px;
  border-radius: 10px;
  padding: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--accent);
  border: 0;
  color: #fff;
  opacity: 0;
  transition: opacity 0.15s;
}
.pl-card:hover .play-btn {
  opacity: 1;
}
.pl-name {
  margin-top: 8px;
  font-size: 13px;
  line-height: 1.35;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.pl-sub {
  font-size: 12px;
  margin-top: 2px;
}

/* ---------- 歌单列表 ---------- */
.pl-rows {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.pl-row {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 60px;
  padding: 7px 10px;
  border-radius: 12px;
  cursor: pointer;
  transition: background 0.16s ease;
}
.pl-row:hover,
.pl-row:focus-visible {
  background: var(--hover);
  outline: none;
}
.pl-row-cover {
  position: relative;
  width: 46px;
  height: 46px;
  flex-shrink: 0;
  overflow: hidden;
  border-radius: 10px;
  background: var(--hover);
}
.pl-row-cover img {
  width: 100%;
  height: 100%;
  display: block;
  object-fit: cover;
}
.pl-row-main {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.pl-row-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 14px;
  font-weight: 550;
}
.pl-row-sub {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
}
.pl-row-play {
  width: 34px;
  height: 34px;
  flex-shrink: 0;
  padding: 0;
  border: 0;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--surface-strong);
  color: var(--text);
  opacity: 0;
  transition: opacity 0.16s ease, background 0.16s ease;
}
.pl-row:hover .pl-row-play,
.pl-row-play:focus-visible {
  opacity: 1;
}
.pl-row-play:hover {
  background: var(--hover);
}

/* ---------- 歌单加载骨架 ---------- */
.pl-skeleton.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 20px 16px;
}
.pl-sk-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.pl-sk-cover,
.pl-sk-line,
.pl-sk-thumb,
.pl-sk-copy i {
  display: block;
  border-radius: 8px;
  background: var(--hover);
  animation: pl-sk-pulse 1.35s ease-in-out infinite;
}
.pl-sk-cover {
  aspect-ratio: 1;
  border-radius: 12px;
}
.pl-sk-line {
  width: 78%;
  height: 12px;
}
.pl-sk-line.short {
  width: 38%;
  height: 10px;
  margin-top: -3px;
}
.pl-skeleton.list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.pl-sk-row {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 60px;
  padding: 7px 10px;
}
.pl-sk-thumb {
  width: 46px;
  height: 46px;
  flex-shrink: 0;
  border-radius: 10px;
}
.pl-sk-copy {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.pl-sk-copy i {
  width: 34%;
  height: 11px;
}
.pl-sk-copy i:last-child {
  width: 18%;
  height: 9px;
}
@keyframes pl-sk-pulse {
  0%,
  100% {
    opacity: 0.42;
  }
  50% {
    opacity: 0.9;
  }
}
/* ---------- 歌单详情（参考网易云歌单页） ---------- */
.pd-hero {
  position: relative;
}
.pd-bg {
  display: none;
}
.pd-inner {
  position: relative;
  display: flex;
  gap: 22px;
  align-items: center;
  padding: 4px 0 16px;
  color: inherit;
}
.pd-cover {
  width: 150px;
  height: 150px;
  border-radius: 14px;
  object-fit: cover;
  flex-shrink: 0;
  background: rgba(0, 0, 0, 0.35);
}
.pd-meta {
  min-width: 0;
}
.pd-kind {
  font-size: 12px;
  opacity: 0.7;
}
.pd-title {
  margin: 6px 0 10px;
  font-size: 22px;
  line-height: 1.3;
}
.pd-by {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  opacity: 0.88;
  flex-wrap: wrap;
}
.pd-avatar {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  object-fit: cover;
}
.pd-by .dot {
  opacity: 0.5;
}
.pd-actions {
  display: flex;
  gap: 10px;
  margin-top: 16px;
}
.pd-actions button {
  background: transparent;
  border: 1px solid var(--border);
  color: inherit;
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.pd-actions button:hover {
  background: var(--hover);
}
.pd-actions button.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: #fff;
}
.table-head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  margin: 18px 0 6px;
  font-size: 15px;
  font-weight: 600;
}

/* ---------- 用户列表 ---------- */
.hint {
  margin: 12px 0 0;
  font-size: 12px;
}
.list-title {
  margin: 22px 0 8px;
  font-size: 15px;
}
.users {
  list-style: none;
  margin: 0;
  padding: 0;
}
.users li {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 8px;
  border-radius: 12px;
}
.users li.clickable {
  cursor: pointer;
}
.users li:hover {
  background: var(--hover);
}
.mini {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  background: var(--hover);
}
.mini.placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  font-size: 16px;
}
.users .who {
  flex: 1;
  min-width: 0;
}
.nick {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 14px;
  font-weight: 600;
}
.tag {
  font-size: 11px;
  font-weight: 500;
  color: var(--accent);
  border: 1px solid var(--accent);
  border-radius: 6px;
  padding: 0 5px;
  line-height: 16px;
}
.users .sign {
  font-size: 12px;
  margin-top: 2px;
}
.counts {
  font-size: 12px;
  flex-shrink: 0;
}
.more {
  padding: 12px 0;
}

@media (max-width: 700px) {
  .hero-inner {
    flex-direction: column;
    align-items: flex-start;
    gap: 14px;
    padding: 18px 16px;
  }
  .avatar {
    width: 96px;
    height: 96px;
  }
  .name {
    font-size: 22px;
  }
  .grid {
    grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
  }
  .pl-skeleton.grid {
    grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
  }
  .subtabs {
    flex-wrap: wrap;
  }
  .sub-actions {
    width: 100%;
    margin-left: 0;
    justify-content: space-between;
  }
  .pl-row-play {
    opacity: 1;
  }
  .play-btn {
    opacity: 1;
  }
}
</style>
