<script setup lang="ts">
// 全屏歌词页：从底部推上来，盖住顶栏和侧边栏（底部播放条保留）。
// 左边黑胶唱片 + 唱臂，右边歌词，版式参考网易云「播放器模式」。
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { current, player, seek } from '../lib/player';
import { closeNowPlaying, isLiked, session, toggleLike } from '../lib/session';
import { api } from '../lib/api';
import { isMobile } from '../lib/native';
import { setTrayLyricLines, clearTrayLyric } from '../lib/tray';
import { coverSrc } from '../lib/format';
import { loadLocalLyricCached, loadLyricCached, peekLyric, peekLyricForTrack } from '../lib/lyrics';
import type { Comment, LyricLine } from '../lib/types';
import Icon from '../components/Icon.vue';
import WindowButtons from '../components/WindowButtons.vue';
import AddToPlaylist from '../components/AddToPlaylist.vue';
import ImmersivePlayer from '../components/ImmersivePlayer.vue';

const lines = ref<LyricLine[]>([]);
const err = ref('');
const loading = ref(false);
const listEl = ref<HTMLElement | null>(null);

/** 手机端：true = 只显示唱片，false = 显示歌词。点唱片切换 */
const coverOnly = ref(isMobile);
const immersive = ref(false);
function toggleCover() {
  if (!isMobile) return;
  coverOnly.value = !coverOnly.value;
  if (!coverOnly.value) void scrollToActive();
}

/** 评论 */
const hotComments = ref<Comment[]>([]);
const comments = ref<Comment[]>([]);
const cmTotal = ref(0);
const cmMore = ref(false);
const cmLoading = ref(false);
const cmErr = ref('');

const t = computed(() => current());
const activeIdx = computed(() => {
  const ms = player.currentTime * 1000;
  let idx = -1;
  for (let i = 0; i < lines.value.length; i++) {
    if (lines.value[i].timeMs <= ms) idx = i;
    else break;
  }
  // 前奏阶段还没有任何一句开始时，把第 0 句当作当前句，避免整页都是暗的
  return idx < 0 && lines.value.length ? 0 : idx;
});

function applyLyric(payload: { lines: LyricLine[] }) {
  lines.value = payload.lines.filter((l) => l.text.trim());
  err.value = lines.value.length ? '' : '暂无歌词';
  setTrayLyricLines(lines.value);
}

async function loadNeteaseLyric(ncmId: number) {
  err.value = '';
  const warm = peekLyric(`ncm:${ncmId}`);
  if (warm) {
    applyLyric(warm);
    loading.value = false;
    return;
  }
  loading.value = true;
  lines.value = [];
  try {
    applyLyric(await loadLyricCached(ncmId));
  } catch (e) {
    err.value = String(e);
    clearTrayLyric();
  } finally {
    loading.value = false;
  }
}

async function loadLocalLyric(trackId: string, path: string) {
  err.value = '';
  const warm = peekLyric(trackId);
  if (warm) {
    applyLyric(warm);
    loading.value = false;
    return;
  }
  loading.value = true;
  lines.value = [];
  try {
    applyLyric(await loadLocalLyricCached(trackId, path));
  } catch (e) {
    err.value = String(e);
    clearTrayLyric();
  } finally {
    loading.value = false;
  }
}

watch(
  () => t.value?.id,
  () => {
    const track = t.value;
    if (!track) {
      lines.value = [];
      err.value = '无歌曲';
      clearTrayLyric();
      return;
    }
    if (track.source === 'netease' && track.ncmId != null) {
      void loadNeteaseLyric(track.ncmId);
      void loadComments(true);
      return;
    }
    comments.value = [];
    cmTotal.value = 0;
    cmMore.value = false;
    if (track.source === 'local' && track.path) {
      const warm = peekLyricForTrack(track);
      if (warm) {
        applyLyric(warm);
        loading.value = false;
        return;
      }
      void loadLocalLyric(track.id, track.path);
      return;
    }
    lines.value = [];
    err.value = '无歌词';
    clearTrayLyric();
  },
  { immediate: true },
);

/** 把当前歌词滚到歌词区的正中间 */
async function scrollToActive() {
  await nextTick();
  const root = listEl.value;
  const i = activeIdx.value;
  const el = root?.querySelector(`[data-i="${i}"]`) as HTMLElement | null;
  if (!root || !el || i < 0) return;
  const top = el.offsetTop - root.clientHeight / 2 + el.offsetHeight / 2;
  root.scrollTo({ top: Math.max(0, top), behavior: 'smooth' });
}

watch(activeIdx, () => void scrollToActive());
// 歌词加载完 / 打开播放页时也要定位到当前那句
watch(lines, () => void scrollToActive());
onMounted(() => {
  setTimeout(() => void scrollToActive(), 120);
});

function fmtDate(ms: number): string {
  if (!ms) return '';
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

async function loadComments(reset = true) {
  const id = t.value?.ncmId;
  if (id == null) return;
  if (reset) {
    hotComments.value = [];
    comments.value = [];
    cmTotal.value = 0;
    cmMore.value = false;
  }
  cmLoading.value = true;
  cmErr.value = '';
  try {
    const page = await api.songComments(id, reset ? 0 : comments.value.length, 30);
    cmTotal.value = page.total;
    if (reset) hotComments.value = page.hot;
    comments.value = reset ? page.comments : [...comments.value, ...page.comments];
    cmMore.value = page.more;
  } catch (e) {
    cmErr.value = String(e);
  } finally {
    cmLoading.value = false;
  }
}

onMounted(() => {
  if (t.value?.source === 'netease') void loadComments(true);
});

function onImmersiveKey(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null;
  if (el?.closest('input, textarea, select, [contenteditable]')) return;
  if ((e.key === 'f' || e.key === 'F') && !e.ctrlKey && !e.metaKey && !e.altKey) {
    e.preventDefault();
    immersive.value = true;
  }
}
onMounted(() => window.addEventListener('keydown', onImmersiveKey));
onUnmounted(() => window.removeEventListener('keydown', onImmersiveKey));

async function onLike() {
  const id = t.value?.ncmId;
  if (id == null || !session.profile) return;
  try {
    await toggleLike(id);
  } catch (e) {
    alert(String(e));
  }
}
</script>

<template>
  <div class="np" :class="{ 'cover-only': coverOnly }">
    <!-- 播放页自己的顶栏：收起 + 窗口按钮 -->
    <header class="np-bar" data-tauri-drag-region>
      <button class="np-collapse" title="收起" @click="closeNowPlaying">
        <Icon name="down" :size="22" />
      </button>
      <button class="np-immersive" title="沉浸模式 (F)" @click="immersive = true">
        <Icon name="sparkles" :size="16" />
        <span>沉浸</span>
      </button>
      <div class="np-bar-right">
        <WindowButtons />
      </div>
    </header>

    <div class="np-scroll">
      <div class="np-stage">
        <div class="np-body">
      <div class="np-left">
        <div class="disc-wrap" data-no-swipe @click="toggleCover">
          <div class="disc" :class="{ playing: player.playing }">
            <img v-if="t?.cover" class="label" :src="coverSrc(t.cover, '500y500')" alt="" />
            <div v-else class="label ph"><Icon name="music" :size="44" /></div>
          </div>
          <svg class="tonearm" :class="{ down: player.playing }" viewBox="0 0 120 120" aria-hidden="true">
            <circle cx="96" cy="18" r="9" fill="#dedede" />
            <circle cx="96" cy="18" r="3.4" fill="#8a8a8a" />
            <path
              d="M94 26 L64 74 L56 86"
              fill="none"
              stroke="#d6d6d6"
              stroke-width="7"
              stroke-linecap="round"
            />
            <rect
              x="46"
              y="82"
              width="20"
              height="13"
              rx="4"
              fill="#ececec"
              transform="rotate(42 56 88)"
            />
          </svg>
          <div v-if="isMobile && coverOnly" class="tap-hint">轻点唱片查看歌词</div>
        </div>
      </div>

      <div class="np-right">
        <div class="np-head">
          <div class="song">{{ t?.title ?? '未在播放' }}</div>
          <div class="meta">
            <span v-if="t" class="tag">{{ t.source === 'netease' ? '网易云' : '本地' }}</span>
            <template v-if="t?.album">专辑：{{ t.album }}<span class="dot">·</span></template>
            歌手：{{ (t?.artists ?? []).join(' / ') || '未知' }}
            <template v-if="t">
              <span class="dot">·</span>来源：{{
                player.sourceLabel || (t.source === 'netease' ? '网易云音乐' : '本地音乐')
              }}
            </template>
            <button
              v-if="t?.source === 'netease' && session.profile"
              class="like"
              :class="{ on: isLiked(t.ncmId) }"
              title="喜欢"
              @click="onLike"
            >
              <Icon :name="isLiked(t?.ncmId) ? 'heart-solid' : 'heart'" :size="17" />
            </button>
            <AddToPlaylist :track="t" />
          </div>
        </div>

        <div class="lyrics" ref="listEl">
          <p v-if="loading" class="muted">加载歌词…</p>
          <p v-else-if="err" class="muted">{{ err }}</p>
          <div
            v-for="(l, i) in lines"
            :key="i"
            class="line"
            :data-i="i"
            :class="{ on: i === activeIdx }"
            @click="seek(l.timeMs / 1000)"
          >
            <div class="orig">{{ l.text }}</div>
            <div v-if="l.translation" class="trans">{{ l.translation }}</div>
          </div>
        </div>
      </div>
        </div>
      </div>

      <section class="np-comments">
        <p v-if="cmLoading && !comments.length" class="muted">加载评论…</p>
        <p v-else-if="cmErr" class="muted">{{ cmErr }}</p>

        <!-- 热门评论 -->
        <template v-if="hotComments.length">
          <header class="cm-head">
            <h3>热门评论</h3>
            <span class="cm-total">共 {{ cmTotal }} 条</span>
          </header>
          <ul class="cm-list">
            <li v-for="c in hotComments" :key="'h' + c.id" class="cm-item">
              <img v-if="c.avatar" class="cm-avatar" :src="coverSrc(c.avatar, '80y80')" alt="" />
              <span v-else class="cm-avatar ph">{{ c.nickname.slice(0, 1) }}</span>
              <div class="cm-main">
                <div class="cm-nick">
                  {{ c.nickname }}
                  <span v-if="c.vipType >= 110" class="cm-vip svip">SVIP</span>
                  <span v-else-if="c.vipType >= 10" class="cm-vip">VIP</span>
                </div>
                <div class="cm-body">{{ c.content }}</div>
                <div class="cm-meta">
                  <span>{{ fmtDate(c.time) }}</span>
                  <span class="cm-like"><Icon name="thumb" :size="13" /> {{ c.likedCount }}</span>
                </div>
              </div>
            </li>
          </ul>
        </template>

        <!-- 最新评论 -->
        <header class="cm-head">
          <h3>最新评论</h3>
          <span class="cm-total">共 {{ cmTotal }} 条</span>
        </header>
        <p v-if="!comments.length && !cmLoading" class="muted">还没有评论</p>
        <ul class="cm-list">
          <li v-for="c in comments" :key="c.id" class="cm-item">
            <img v-if="c.avatar" class="cm-avatar" :src="coverSrc(c.avatar, '80y80')" alt="" />
            <span v-else class="cm-avatar ph">{{ c.nickname.slice(0, 1) }}</span>
            <div class="cm-main">
              <div class="cm-nick">
                {{ c.nickname }}
                <span v-if="c.vipType >= 110" class="cm-vip svip">SVIP</span>
                <span v-else-if="c.vipType >= 10" class="cm-vip">VIP</span>
              </div>
              <div class="cm-body">{{ c.content }}</div>
              <div class="cm-meta">
                <span>{{ fmtDate(c.time) }}</span>
                <span class="cm-like"><Icon name="thumb" :size="13" /> {{ c.likedCount }}</span>
              </div>
            </div>
          </li>
        </ul>
        <div v-if="cmMore" class="cm-more">
          <button :disabled="cmLoading" @click="loadComments(false)">
            {{ cmLoading ? '加载中…' : '查看更多评论' }}
          </button>
        </div>
      </section>
    </div>

    <Teleport to="body">
      <Transition name="imm">
        <ImmersivePlayer
          v-if="immersive"
          :lines="lines"
          :active-idx="activeIdx"
          :loading="loading"
          :error="err"
          @close="immersive = false"
        />
      </Transition>
    </Teleport>
  </div>
</template>

<style scoped>
.np {
  /* 定位/尺寸交给全局 .np-overlay（scoped 选择器优先级更高，这里不能再写 position） */
  display: flex;
  flex-direction: column;
  overflow: hidden;
  /* 和主界面同一个透明度；下面的页面内容在 np-open 时被隐藏，所以只会透出壁纸 */
  background: var(--bg);
  backdrop-filter: blur(28px) saturate(1.15);
  -webkit-backdrop-filter: blur(28px) saturate(1.15);
}
.np-bar {
  display: flex;
  align-items: center;
  height: 48px;
  padding-left: 14px;
  flex-shrink: 0;
}
.np-collapse {
  width: 34px;
  height: 34px;
  padding: 0;
  border: 0;
  border-radius: 10px;
  background: none;
  color: inherit;
  display: grid;
  place-items: center;
  cursor: pointer;
  line-height: 0;
}
.np-collapse :deep(svg) {
  display: block;
  /* 图标自身带 0.125em 基线偏移，这里抵消掉，保证正好居中 */
  vertical-align: 0;
}
.np-collapse:hover {
  background: var(--hover);
}
.np-immersive {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  margin-left: 6px;
  padding: 0 11px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: color-mix(in srgb, var(--hover) 72%, transparent);
  color: var(--muted);
  font-size: 12px;
  cursor: pointer;
  transition: color 0.2s, background 0.2s, border-color 0.2s;
}
.np-immersive:hover {
  color: var(--accent);
  border-color: color-mix(in srgb, var(--accent) 32%, var(--border));
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}
.np-bar-right {
  margin-left: auto;
  height: 100%;
  display: flex;
}

/* 整页可滚动：首屏是唱片+歌词，往下滑是评论 */
.np-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
}
.np-stage {
  height: calc(100vh - var(--player-h, 80px) - 48px);
  display: flex;
  min-height: 320px;
}
.np-body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(280px, 1fr) minmax(320px, 1fr);
  gap: 36px;
  padding: 8px 56px 24px 44px;
}
.np-left {
  display: grid;
  place-items: center;
  min-height: 0;
}
.disc-wrap {
  position: relative;
  width: min(88%, 340px, 46vh);
  aspect-ratio: 1;
}
.disc {
  width: 100%;
  height: 100%;
  border-radius: 50%;
  background:
    repeating-radial-gradient(circle at 50% 50%, rgba(255, 255, 255, 0.045) 0 1px, transparent 1px 5px),
    radial-gradient(circle at 50% 50%, #232323 0 38%, #141414 38% 62%, #0d0d0d 62% 100%);
  box-shadow:
    0 24px 60px rgba(0, 0, 0, 0.45),
    inset 0 0 60px rgba(0, 0, 0, 0.7);
  display: grid;
  place-items: center;
  animation: spin 22s linear infinite;
  animation-play-state: paused;
  transition: box-shadow 0.3s;
}
.disc.playing {
  animation-play-state: running;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
.label {
  width: 56%;
  height: 56%;
  border-radius: 50%;
  object-fit: cover;
  background: #0f0f0f;
}
.label.ph {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.tonearm {
  position: absolute;
  top: -13%;
  right: -14%;
  width: 62%;
  height: 62%;
  transform: rotate(-14deg);
  transform-origin: 80% 15%;
  transition: transform 0.6s cubic-bezier(0.22, 0.61, 0.36, 1);
  filter: drop-shadow(0 6px 14px rgba(0, 0, 0, 0.35));
  pointer-events: none;
}
.tonearm.down {
  transform: rotate(1deg);
}

.np-right {
  display: flex;
  flex-direction: column;
  min-height: 0;
  /* 限制歌词栏宽度：窗口拉宽时歌词不会一路顶到右边缘 */
  max-width: 620px;
}
.np-head {
  flex-shrink: 0;
  /* 整体往下挪一点，别贴着窗口顶边 */
  padding: 30px 0 10px;
}
.song {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 26px;
  font-weight: 700;
}
.tag {
  font-size: 11px;
  font-weight: 500;
  padding: 1px 7px;
  border-radius: 5px;
  border: 1px solid var(--border);
  background: var(--hover);
  color: var(--muted);
  white-space: nowrap;
  flex-shrink: 0;
}
.meta {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-top: 10px;
  font-size: 13px;
  color: var(--muted);
}
.meta .dot {
  margin: 0 4px;
  opacity: 0.6;
}
.pl-wrap {
  position: relative;
  display: inline-flex;
}
.pl-menu {
  position: absolute;
  top: 28px;
  left: 50%;
  transform: translateX(-50%);
  min-width: 160px;
  max-width: 260px;
  max-height: 260px;
  overflow-y: auto;
  padding: 4px;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.4);
  z-index: 30;
}
.pl-menu .pl-item {
  padding: 7px 12px;
  border-radius: 7px;
  font-size: 13px;
  cursor: pointer;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pl-menu .pl-item:hover {
  background: var(--hover);
}
.pl-menu .pl-empty {
  padding: 8px 12px;
  font-size: 13px;
  color: var(--muted);
}
.like {
  background: none;
  border: 0;
  color: var(--muted);
  cursor: pointer;
  padding: 2px 4px;
  display: inline-flex;
}
.like.on {
  color: var(--accent);
}

.lyrics {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 32% 8px 40% 0;
  mask-image: linear-gradient(transparent, #000 14%, #000 86%, transparent);
  -webkit-mask-image: linear-gradient(transparent, #000 14%, #000 86%, transparent);
}
.line {
  padding: 10px 6px;
  font-size: 17px;
  line-height: 1.5;
  color: var(--muted);
  cursor: pointer;
  border-radius: 10px;
  transition: color 0.15s, font-size 0.15s;
}
.line:hover {
  color: inherit;
}
.line.on {
  color: inherit;
  font-size: 21px;
  font-weight: 700;
}
.trans {
  font-size: 0.82em;
  opacity: 0.7;
  margin-top: 2px;
}
.muted {
  color: var(--muted);
}

/* ---------- 评论 ---------- */
.np-comments {
  padding: 4px 44px 48px;
}
.cm-head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding: 14px 0 6px;
  border-top: 1px solid var(--border);
}
.cm-head h3 {
  margin: 0;
  font-size: 16px;
}
.cm-total {
  font-size: 12px;
  color: var(--muted);
}
.cm-list {
  list-style: none;
  margin: 0;
  padding: 0;
}
.cm-item {
  display: flex;
  gap: 14px;
  padding: 16px 0;
  border-bottom: 1px solid var(--border);
}
.cm-avatar {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  background: var(--hover);
}
.cm-avatar.ph {
  display: grid;
  place-items: center;
  color: var(--muted);
  font-size: 15px;
}
.cm-main {
  flex: 1;
  min-width: 0;
}
.cm-nick {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: var(--muted);
}
.cm-vip {
  font-size: 10px;
  padding: 0 5px;
  line-height: 15px;
  border-radius: 4px;
  border: 1px solid currentColor;
  opacity: 0.75;
}
.cm-vip.svip {
  color: #e0b23a;
}
.cm-body {
  margin-top: 8px;
  font-size: 14px;
  line-height: 1.65;
  white-space: pre-wrap;
  word-break: break-word;
}
.cm-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 10px;
  font-size: 12px;
  color: var(--muted);
}
.cm-like {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.cm-more {
  display: flex;
  justify-content: center;
  padding: 20px 0 0;
}

@media (max-width: 700px) {
  /* 唱片模式：只显示唱片，歌词整块隐藏；歌词模式反过来 */
  .np.cover-only .np-right {
    display: none;
  }
  .np.cover-only .np-body {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    align-items: center;
  }
  .np:not(.cover-only) .np-left {
    display: none;
  }
  .np:not(.cover-only) .np-body {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
  }
  .tap-hint {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(100% + 10px);
    text-align: center;
    font-size: 12px;
    color: var(--muted);
  }
  .np-body {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    gap: 10px;
    padding: 4px 16px 8px;
  }
  .disc-wrap {
    width: min(70%, 220px);
  }
  .tonearm {
    top: -4%;
    right: -6%;
  }
  .song {
    font-size: 20px;
  }
  .np-stage {
    height: calc(100dvh - var(--player-h, 112px) - 48px);
  }
  .np-comments {
    padding: 4px 16px 32px;
  }
  .np-immersive span {
    display: none;
  }
  .np-immersive {
    width: 34px;
    padding: 0;
    justify-content: center;
  }
  .lyrics {
    padding-top: 30%;
  }
}
</style>
