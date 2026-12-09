<script setup lang="ts">
// 歌手主页：参考网易云歌手页，突出「作品」——热门单曲可直接播放，另附专辑网格
import { onMounted, ref, watch } from 'vue';
import { api } from '../lib/api';
import { refreshTick } from '../lib/nav';
import { coverSrc } from '../lib/format';
import { playList } from '../lib/player';
import type { Album, ArtistProfile, Track } from '../lib/types';
import Icon from '../components/Icon.vue';
import TrackList from '../components/TrackList.vue';

const props = defineProps<{ id: number }>();
const emit = defineEmits<{ 'album-change': [boolean] }>();

const info = ref<ArtistProfile | null>(null);
const songs = ref<Track[]>([]);
const albums = ref<Album[]>([]);
const tab = ref<'songs' | 'albums'>('songs');

/** 展开查看的专辑 */
const openAlbum = ref<Album | null>(null);
const albumSongs = ref<Track[]>([]);
const albumLoading = ref(false);
const loading = ref(false);
const err = ref('');

function fmtNum(n: number): string {
  if (n >= 100000000) return `${(n / 100000000).toFixed(1)} 亿`;
  if (n >= 10000) return `${(n / 10000).toFixed(1)} 万`;
  return String(n ?? 0);
}

function fmtYear(ms: number): string {
  if (!ms) return '';
  const d = new Date(ms);
  return `${d.getFullYear()}`;
}

function closeAlbum() {
  openAlbum.value = null;
  albumSongs.value = [];
}

watch(openAlbum, (v) => emit('album-change', !!v));

async function showAlbum(a: Album) {
  if (openAlbum.value?.id === a.id) {
    openAlbum.value = null;
    albumSongs.value = [];
    return;
  }
  openAlbum.value = a;
  albumSongs.value = [];
  albumLoading.value = true;
  try {
    const d = await api.albumDetail(a.id);
    if (openAlbum.value?.id === a.id) albumSongs.value = d.songs;
  } catch {
    albumSongs.value = [];
  } finally {
    albumLoading.value = false;
  }
}

async function load() {
  loading.value = true;
  err.value = '';
  info.value = null;
  songs.value = [];
  albums.value = [];
  openAlbum.value = null;
  albumSongs.value = [];
  try {
    info.value = await api.artistProfile(props.id);
    // 作品和专辑并行拉，任何一个失败都不该挡住另一个
    const [s, a] = await Promise.allSettled([
      api.artistTopSongs(props.id),
      api.artistAlbums(props.id, 0, 30),
    ]);
    if (s.status === 'fulfilled') songs.value = s.value;
    if (a.status === 'fulfilled') albums.value = a.value;
    if (s.status === 'rejected' && a.status === 'rejected') {
      err.value = String(s.reason);
    }
  } catch (e) {
    err.value = String(e);
  } finally {
    loading.value = false;
  }
}

onMounted(load);
watch(() => props.id, load);
watch(refreshTick, () => void load());
defineExpose({ closeAlbum });
</script>

<template>
  <div class="artist">
    <p v-if="loading" class="muted">加载中…</p>
    <p v-if="err" class="error">{{ err }}</p>

    <template v-if="info">
      <div v-if="!openAlbum" class="hero">
        <div
          class="hero-bg"
          :style="info.avatar ? { backgroundImage: `url(${coverSrc(info.avatar, '1000y1000')})` } : {}"
        ></div>
        <div class="hero-inner">
          <img v-if="info.avatar" class="avatar" :src="coverSrc(info.avatar, '400y400')" alt="" />
          <div v-else class="avatar placeholder">{{ info.name.slice(0, 1) }}</div>
          <div class="meta">
            <div class="name">
              {{ info.name }}
              <span class="tag">歌手</span>
            </div>
            <div class="nums">
              <span>粉丝 {{ fmtNum(info.fans) }}</span>
              <span>歌曲 {{ fmtNum(info.musicSize) }}</span>
              <span>专辑 {{ fmtNum(info.albumSize) }}</span>
            </div>
            <div v-if="info.briefDesc" class="desc">{{ info.briefDesc }}</div>
          </div>
        </div>
      </div>

      <nav v-if="!openAlbum" class="tabs">
        <a :class="{ on: tab === 'songs' }" @click="tab = 'songs'">单曲</a>
        <a :class="{ on: tab === 'albums' }" @click="tab = 'albums'">专辑 {{ albums.length }}</a>
      </nav>

      <template v-if="tab === 'songs'">
        <header class="head sub">
          <span class="muted">共 {{ songs.length }} 首</span>
          <button :disabled="!songs.length" @click="playList(songs, 0, info.name)">播放全部</button>
        </header>
        <p v-if="!songs.length && !loading" class="muted">暂时拿不到这个歌手的作品</p>
        <TrackList v-else :tracks="songs" />
      </template>

      <template v-else>
        <!-- 打开的专辑：整页详情，排版参考网易云歌单页 -->
        <div v-if="openAlbum" class="pd">
          <div class="pd-hero">
            <div
              class="pd-bg"
              :style="{ backgroundImage: `url(${coverSrc(openAlbum.cover, '600y600')})` }"
            ></div>
            <div class="pd-inner">
              <img v-if="openAlbum.cover" class="pd-cover" :src="coverSrc(openAlbum.cover, '400y400')" alt="" />
              <div v-else class="pd-cover cover-empty"><Icon name="music" :size="40" /></div>
              <div class="pd-meta">
                <div class="pd-kind">专辑</div>
                <h2 class="pd-title">{{ openAlbum.name }}</h2>
                <div class="pd-by">
                  <span>{{ info.name }}</span>
                  <template v-if="fmtYear(openAlbum.publishTime)">
                    <span class="dot">·</span>
                    <span>{{ fmtYear(openAlbum.publishTime) }} 年</span>
                  </template>
                  <span class="dot">·</span>
                  <span>{{ albumSongs.length || openAlbum.songCount }} 首</span>
                </div>
                <div class="pd-actions">
                  <button
                    class="primary"
                    :disabled="!albumSongs.length"
                    @click="playList(albumSongs, 0, openAlbum.name)"
                  >
                    <Icon name="play" :size="13" /> 播放全部
                  </button>
                </div>
              </div>
            </div>
          </div>

          <header class="table-head">
            <span>歌曲</span>
            <span v-if="albumSongs.length" class="muted">{{ albumSongs.length }} 首</span>
          </header>
          <p v-if="albumLoading" class="muted">加载中…</p>
          <p v-else-if="!albumSongs.length" class="muted">这张专辑里没有歌</p>
          <TrackList v-else :tracks="albumSongs" />
        </div>

        <template v-else>
          <p v-if="!albums.length && !loading" class="muted">暂时拿不到专辑</p>
          <div v-else class="grid">
            <div v-for="a in albums" :key="a.id" class="card" @click="showAlbum(a)">
              <div class="cover">
                <img v-if="a.cover" :src="coverSrc(a.cover, '300y300')" alt="" />
                <div v-else class="cover-empty"><Icon name="music" :size="28" /></div>
              </div>
              <div class="title">{{ a.name }}</div>
              <div class="sub muted">
                {{ fmtYear(a.publishTime) }}<span v-if="a.songCount"> · {{ a.songCount }} 首</span>
              </div>
            </div>
          </div>
        </template>
      </template>
    </template>
  </div>
</template>

<style scoped>
.hero {
  position: relative;
  overflow: hidden;
  border-radius: 16px;
  background: #2a2a2c;
}
.hero-bg {
  position: absolute;
  inset: -20%;
  background-size: cover;
  background-position: center;
  filter: blur(30px) saturate(1.2);
  opacity: 0.55;
  transform: scale(1.1);
}
.hero-inner {
  position: relative;
  display: flex;
  gap: 22px;
  align-items: center;
  padding: 26px 24px;
  color: #fff;
  background: linear-gradient(180deg, rgba(0, 0, 0, 0.25), rgba(0, 0, 0, 0.55));
}
.avatar {
  width: 140px;
  height: 140px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  border: 3px solid rgba(255, 255, 255, 0.25);
  background: rgba(0, 0, 0, 0.3);
}
.avatar.placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 44px;
  color: rgba(255, 255, 255, 0.8);
}
.meta {
  min-width: 0;
}
.name {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 28px;
  font-weight: 700;
}
.tag {
  font-size: 12px;
  font-weight: 500;
  border: 1px solid currentColor;
  border-radius: 6px;
  padding: 1px 6px;
  opacity: 0.9;
}
.nums {
  display: flex;
  gap: 18px;
  margin-top: 10px;
  font-size: 13px;
  opacity: 0.92;
}
.desc {
  margin-top: 10px;
  font-size: 13px;
  line-height: 1.5;
  opacity: 0.75;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.tabs {
  display: flex;
  gap: 26px;
  margin: 16px 0 12px;
  border-bottom: 1px solid var(--border);
}
.tabs a {
  padding: 8px 2px;
  cursor: pointer;
  color: var(--muted);
  border-bottom: 2px solid transparent;
  margin-bottom: -1px;
}
.tabs a.on {
  color: inherit;
  font-weight: 600;
  border-bottom-color: var(--accent);
}
.head.sub {
  font-size: 13px;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 18px 16px;
  margin-top: 8px;
}
.card {
  cursor: pointer;
}
.card:hover .title {
  color: var(--accent);
}
/* ---------- 专辑详情（排版参考网易云歌单页） ---------- */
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
.card .cover {
  aspect-ratio: 1 / 1;
  border-radius: 12px;
  overflow: hidden;
  background: var(--hover);
}
.card .cover img {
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
.card .title {
  margin-top: 8px;
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.card .sub {
  font-size: 12px;
  margin-top: 2px;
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
}
</style>
