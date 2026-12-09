<script setup lang="ts">
// 「我的歌单」页：手机端没有侧栏，歌单列表收在这里；点开看歌曲，点封面直接播
import { onMounted, ref, watch } from 'vue';
import { api } from '../lib/api';
import { coverSrc } from '../lib/format';
import { refreshTick } from '../lib/nav';
import { playList, player, togglePlay } from '../lib/player';
import { session } from '../lib/session';
import type { Playlist, Track } from '../lib/types';
import Icon from '../components/Icon.vue';
import TrackList from '../components/TrackList.vue';

const lists = ref<Playlist[]>([]);
const loading = ref(false);
const err = ref('');

const openPl = ref<Playlist | null>(null);
const tracks = ref<Track[]>([]);
const tracksLoading = ref(false);

async function load() {
  if (!session.profile) return;
  loading.value = true;
  err.value = '';
  try {
    const hit = await api.myPlaylists(true);
    lists.value = hit.data.filter((p) => p.owned || p.isLiked);
  } catch (e) {
    err.value = String(e);
  } finally {
    loading.value = false;
  }
}

function fmt(n: number) {
  if (n >= 10000) return `${(n / 10000).toFixed(1)}万`;
  return String(n ?? 0);
}

async function open(p: Playlist) {
  if (openPl.value?.id === p.id) {
    openPl.value = null;
    tracks.value = [];
    return;
  }
  openPl.value = p;
  tracks.value = [];
  tracksLoading.value = true;
  try {
    const hit = await api.playlistTracks(p.id, false);
    if (openPl.value?.id === p.id) tracks.value = hit.data;
  } catch {
    tracks.value = [];
  } finally {
    tracksLoading.value = false;
  }
}

async function play(p: Playlist) {
  // 已在播这张就暂停/继续
  if (player.sourceKey === `pl:${p.id}`) {
    togglePlay();
    return;
  }
  try {
    const hit = await api.playlistTracks(p.id, true);
    if (hit.data.length) playList(hit.data, 0, p.name, `pl:${p.id}`);
  } catch {
    /* 忽略 */
  }
}

function isActive(p: Playlist) {
  return player.sourceKey === `pl:${p.id}`;
}

onMounted(load);
watch(refreshTick, () => void load());
</script>

<template>
  <section class="mp">
    <header class="head">
      <h2>我的歌单</h2>
      <button class="icon-btn" title="刷新" :disabled="loading" @click="load">
        <Icon name="refresh" :size="16" />
      </button>
    </header>

    <template v-if="!openPl">
    <p v-if="!session.profile" class="muted">登录后这里会显示你创建的歌单。</p>
    <p v-else-if="loading && !lists.length" class="muted">加载中…</p>
    <p v-else-if="err" class="error">{{ err }}</p>
    <p v-else-if="!lists.length" class="muted">还没有歌单</p>

    <ul class="rows">
      <li v-for="p in lists" :key="p.id">
        <span class="cover-wrap" @click.stop="play(p)">
          <img v-if="p.cover" class="cover" :src="coverSrc(p.cover, '120y120')" alt="" />
          <span v-else class="cover ph"><Icon name="music" :size="18" /></span>
          <span class="eq" :class="{ paused: !player.playing }" v-if="isActive(p)">
            <i></i><i></i><i></i>
          </span>
        </span>
        <div class="info" @click="open(p)">
          <div class="name">{{ p.name }}</div>
          <div class="sub muted">{{ p.trackCount }} 首</div>
        </div>
        <button class="play" :title="isActive(p) ? '暂停/继续' : '播放'" @click.stop="play(p)">
          <Icon :name="isActive(p) && player.playing ? 'pause' : 'play'" :size="16" />
        </button>
      </li>
    </ul>

    </template>

    <!-- 歌单详情：整页，参考桌面版的歌单页 -->
    <div v-else class="detail">
      <header class="head">
        <button class="icon-btn back" title="返回" @click="openPl = null; tracks = []">
          <Icon name="back" :size="18" />
        </button>
        <h2 class="title">{{ openPl.name }}</h2>
      </header>
      <div class="hero">
        <img v-if="openPl.cover" class="hero-cover" :src="coverSrc(openPl.cover, '400y400')" alt="" />
        <div v-else class="hero-cover ph"><Icon name="music" :size="34" /></div>
        <button class="primary" :disabled="!tracks.length" @click="playList(tracks, 0, openPl.name, `pl:${openPl.id}`)">
          <Icon name="play" :size="14" /> 播放全部
        </button>
      </div>
      <p v-if="tracksLoading" class="muted">加载中…</p>
      <p v-else-if="!tracks.length" class="muted">这张歌单里没有歌</p>
      <TrackList v-else :tracks="tracks" :list-label="openPl.name" />
    </div>
  </section>
</template>

<style scoped>
.rows {
  list-style: none;
  margin: 0;
  padding: 0;
}
.rows li {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 4px;
  border-radius: 10px;
}
.rows li:hover,
.rows li.on {
  background: var(--hover);
}
.cover-wrap {
  position: relative;
  width: 52px;
  height: 52px;
  flex-shrink: 0;
  cursor: pointer;
}
.cover {
  width: 100%;
  height: 100%;
  border-radius: 10px;
  object-fit: cover;
  display: block;
  background: var(--hover);
}
.cover.ph {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.eq {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 2px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.45);
}
.eq i {
  width: 2.5px;
  background: var(--accent);
  border-radius: 1px;
  animation: eq 0.9s ease-in-out infinite;
  transform-origin: bottom;
}
.eq i:nth-child(1) {
  height: 10px;
}
.eq i:nth-child(2) {
  height: 18px;
  animation-delay: 0.25s;
}
.eq i:nth-child(3) {
  height: 13px;
  animation-delay: 0.5s;
}
.eq.paused i {
  animation-play-state: paused;
}
@keyframes eq {
  0%,
  100% {
    transform: scaleY(0.45);
  }
  50% {
    transform: scaleY(1);
  }
}
.info {
  flex: 1;
  min-width: 0;
  cursor: pointer;
}
.name {
  font-size: 15px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sub {
  font-size: 12px;
  margin-top: 4px;
}
.play {
  width: 40px;
  height: 40px;
  border: 0;
  border-radius: 50%;
  background: var(--hover);
  color: inherit;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}
.icon-btn {
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: 10px;
  background: var(--hover);
  color: inherit;
  display: grid;
  place-items: center;
  cursor: pointer;
}
.detail h2.title {
  margin: 0;
  font-size: 18px;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.hero {
  display: flex;
  align-items: center;
  gap: 16px;
  margin: 10px 0 16px;
}
.hero-cover {
  width: 96px;
  height: 96px;
  border-radius: 12px;
  object-fit: cover;
  background: var(--hover);
}
.hero-cover.ph {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.hero .primary {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  background: var(--accent);
  border-color: var(--accent);
  color: #fff;
}
</style>
