<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  current,
  cyclePlayMode,
  playMode,
  next,
  player,
  prev,
  seek,
  setVolume,
  togglePlay,
} from '../lib/player';
import { coverSrc, fmtTime } from '../lib/format';
import { isLiked, openNowPlaying, session, toggleLike } from '../lib/session';
import Icon from './Icon.vue';
import AddToPlaylist from './AddToPlaylist.vue';
import { api } from '../lib/api';
import type { SongExtra } from '../lib/types';

/** 收藏人数 / 评论数：按歌曲 id 缓存，切歌才重新拉 */
const extra = ref<SongExtra | null>(null);
const extraCache = new Map<number, SongExtra>();

function fmtCount(n: number): string {
  if (n >= 100000000) return `${(n / 100000000).toFixed(1)}亿`;
  if (n >= 10000) return `${(n / 10000).toFixed(1)}万`;
  return String(n);
}

async function loadExtra(id: number | null | undefined) {
  if (id == null) {
    extra.value = null;
    return;
  }
  const cached = extraCache.get(id);
  if (cached) {
    extra.value = cached;
    return;
  }
  extra.value = null;
  try {
    const e = await api.songExtra(id);
    extraCache.set(id, e);
    if (t.value?.ncmId === id) extra.value = e;
  } catch {
    /* 拿不到就不显示 */
  }
}


const t = computed(() => current());
// 歌名旁边显示收藏数 / 评论数（切歌时拉一次）
watch(() => t.value?.ncmId, (id) => void loadExtra(id), { immediate: true });

const mode = computed(() => playMode());
const modeIcon = computed(
  () => ({ order: 'order', loop: 'repeat', one: 'repeat-1', shuffle: 'shuffle' })[mode.value],
);
const modeLabel = computed(
  () => ({ order: '顺序播放', loop: '列表循环', one: '单曲循环', shuffle: '随机播放' })[mode.value],
);
const volumePct = computed(() => Math.round(player.volume * 100));
const volumeIcon = computed(() => (player.volume <= 0.001 ? 'volume-mute' : 'volume'));

/**
 * 自定义进度条：不用 <input type=range>（WebKit 填充轨会每帧重算导致整条左右抖）。
 * 只通过 rAF 写 transform / textContent，拖动时 gated，无 CSS transition。
 */
const trackEl = ref<HTMLElement | null>(null);
const fillEl = ref<HTMLElement | null>(null);
const thumbEl = ref<HTMLElement | null>(null);
const timeCurEl = ref<HTMLElement | null>(null);
const timeDurEl = ref<HTMLElement | null>(null);

let seeking = false;
let seekRatio = 0;
let raf = 0;
let lastCurText = '';
let lastDurText = '';

function ratioNow(): number {
  if (seeking) return seekRatio;
  const d = player.duration;
  if (!d || !isFinite(d) || d <= 0) return 0;
  return Math.min(1, Math.max(0, player.currentTime / d));
}

function paint(r: number) {
  // scaleX 不触发 layout；transform-origin:left
  if (fillEl.value) fillEl.value.style.transform = `scaleX(${r})`;
  if (thumbEl.value) thumbEl.value.style.left = `${r * 100}%`;
  const cur = seeking ? r * (player.duration || 0) : player.currentTime;
  const curT = fmtTime(cur);
  const durT = fmtTime(player.duration);
  if (timeCurEl.value && curT !== lastCurText) {
    timeCurEl.value.textContent = curT;
    lastCurText = curT;
  }
  if (timeDurEl.value && durT !== lastDurText) {
    timeDurEl.value.textContent = durT;
    lastDurText = durT;
  }
}

function tick() {
  paint(ratioNow());
  if (!volDragging) paintVolume(player.volume);
  raf = requestAnimationFrame(tick);
}

function ratioFromEvent(e: PointerEvent): number {
  const el = trackEl.value;
  if (!el) return 0;
  const rect = el.getBoundingClientRect();
  if (rect.width <= 0) return 0;
  return Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
}

function onPointerDown(e: PointerEvent) {
  const el = trackEl.value;
  if (!el) return;
  el.setPointerCapture(e.pointerId);
  seeking = true;
  seekRatio = ratioFromEvent(e);
  paint(seekRatio);
}

function onPointerMove(e: PointerEvent) {
  if (!seeking) return;
  seekRatio = ratioFromEvent(e);
  paint(seekRatio);
}

function onPointerUp(e: PointerEvent) {
  if (!seeking) return;
  seekRatio = ratioFromEvent(e);
  const dur = player.duration || 0;
  seek(seekRatio * dur);
  seeking = false;
  paint(ratioNow());
}

/** 音量条：同进度条 scaleX + thumb，不走 native range */
const volTrackEl = ref<HTMLElement | null>(null);
const volFillEl = ref<HTMLElement | null>(null);
const volThumbEl = ref<HTMLElement | null>(null);
let volDragging = false;

function paintVolume(r: number) {
  const v = Math.min(1, Math.max(0, r));
  if (volFillEl.value) volFillEl.value.style.transform = `scaleX(${v})`;
  if (volThumbEl.value) volThumbEl.value.style.left = `${v * 100}%`;
}

function volRatioFromEvent(e: PointerEvent): number {
  const el = volTrackEl.value;
  if (!el) return player.volume;
  const rect = el.getBoundingClientRect();
  if (rect.width <= 0) return player.volume;
  return Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
}

function onVolDown(e: PointerEvent) {
  const el = volTrackEl.value;
  if (!el) return;
  el.setPointerCapture(e.pointerId);
  volDragging = true;
  const r = volRatioFromEvent(e);
  paintVolume(r);
  setVolume(r);
}

function onVolMove(e: PointerEvent) {
  if (!volDragging) return;
  const r = volRatioFromEvent(e);
  paintVolume(r);
  setVolume(r);
}

function onVolUp(e: PointerEvent) {
  if (!volDragging) return;
  const r = volRatioFromEvent(e);
  paintVolume(r);
  setVolume(r);
  volDragging = false;
}

onMounted(() => {
  paintVolume(player.volume);
  raf = requestAnimationFrame(tick);
});
onUnmounted(() => cancelAnimationFrame(raf));

function openNp() {
  if (t.value) openNowPlaying();
}

async function onLike() {
  const id = t.value?.ncmId;
  if (id == null || !session.profile) return;
  try {
    await toggleLike(id);
  } catch (err) {
    alert(String(err));
  }
}
</script>

<template>
  <footer class="bar" :class="{ full: session.nowPlaying }">
    <div class="now" title="打开播放页" @click="openNp">
      <img v-if="t?.cover" :src="coverSrc(t.cover)" class="cover" />
      <div v-else class="cover ph"><Icon name="music" :size="18" /></div>
      <div v-if="t" class="info">
        <div class="title">{{ t.title }}</div>
        <div class="sub">{{ t.artists.join(' / ') }}</div>
      </div>
      <div v-else class="sub">未在播放</div>
      <div v-if="t?.source === 'netease'" class="stats">
        <button
          class="stat"
          :class="{ on: isLiked(t.ncmId) }"
          :title="`收藏 ${extra?.liked ?? 0}`"
          @click.stop="onLike"
        >
          <Icon :name="isLiked(t.ncmId) ? 'heart-solid' : 'heart'" :size="13" />
          <span v-if="extra && extra.liked > 0">{{ fmtCount(extra.liked) }}</span>
        </button>
        <span class="stat" :title="`评论 ${extra?.comments ?? 0}`">
          <Icon name="chat" :size="13" />
          <span v-if="extra">{{ fmtCount(extra.comments) }}</span>
        </span>
      </div>
    </div>

    <div class="center">
      <div class="ctrls">

        <AddToPlaylist :track="t" :size="16" />
        <button class="opt" title="上一首" @click="prev"><Icon name="previous" :size="16" /></button>
        <button class="big" :title="player.playing ? '暂停' : '播放'" @click="togglePlay">
          <Icon :name="player.playing ? 'pause' : 'play'" :size="22" :class="{ 'play-icon': !player.playing }" />
        </button>
        <button title="下一首" @click="next()"><Icon name="next" :size="16" /></button>
        <button
          class="opt"
          :class="{ on: mode !== 'order' }"
          :title="modeLabel"
          @click="cyclePlayMode"
        >
          <Icon :name="modeIcon" :size="15" />
        </button>
      </div>
      <div class="progress">
        <span ref="timeCurEl" class="time">0:00</span>
        <div
          ref="trackEl"
          class="seek"
          role="slider"
          :aria-valuenow="player.currentTime"
          :aria-valuemax="player.duration || 0"
          tabindex="0"
          @pointerdown.prevent="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointercancel="onPointerUp"
        >
          <div class="seek-rail"></div>
          <div ref="fillEl" class="seek-fill"></div>
          <div ref="thumbEl" class="seek-thumb"></div>
        </div>
        <span ref="timeDurEl" class="time">0:00</span>
      </div>
      <div v-if="player.error" class="err">{{ player.error }}</div>
    </div>

    <div class="vol">
      <Icon :name="volumeIcon" :size="15" />
      <div
        ref="volTrackEl"
        class="vol-seek"
        role="slider"
        :aria-valuenow="volumePct"
        aria-valuemin="0"
        aria-valuemax="100"
        :title="`音量 ${volumePct}%`"
        tabindex="0"
        @pointerdown.prevent="onVolDown"
        @pointermove="onVolMove"
        @pointerup="onVolUp"
        @pointercancel="onVolUp"
      >
        <div class="seek-rail"></div>
        <div ref="volFillEl" class="seek-fill"></div>
        <div ref="volThumbEl" class="seek-thumb"></div>
      </div>
      <span class="pct">{{ volumePct }}%</span>
      <span class="sub queue">{{
        player.queue.length ? `${player.pos + 1}/${player.queue.length}` : ''
      }}</span>
    </div>
  </footer>
</template>

<style scoped>
.bar {
  display: grid;
  grid-template-columns: 1fr 1.4fr 1fr;
  align-items: center;
  gap: 12px;
  padding: 10px 20px;
  background: transparent;
}
.now {
  display: flex;
  gap: 10px;
  align-items: center;
  min-width: 0;
  cursor: pointer;
  border-radius: 12px;
  padding: 2px 4px;
}
.now:hover {
  background: var(--hover);
}
.stats {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-left: 4px;
  flex-shrink: 0;
}
.stats .stat {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  background: none;
  color: var(--muted);
  font-size: 12px;
  cursor: pointer;
}
.stats .stat.on {
  color: var(--accent);
}
.stats .stat:hover {
  color: inherit;
}
.cover {
  width: 44px;
  height: 44px;
  border-radius: 9px;
  object-fit: cover;
}
.ph {
  display: grid;
  place-items: center;
  background: var(--hover);
  color: var(--muted);
}
.info {
  min-width: 0;
  flex: 1;
}
.title,
.sub {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sub {
  color: var(--muted);
  font-size: 12px;
}
.heart {
  background: none;
  border: 0;
  color: var(--muted);
  cursor: pointer;
  padding: 6px;
  line-height: 0;
}
.heart.on {
  color: var(--accent);
}
.center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.ctrls {
  display: flex;
  align-items: center;
  gap: 4px;
}
/* 收藏到歌单按钮：和红心、上下首保持同一条中线 */
.ctrls :deep(.atp) {
  display: inline-flex;
  align-items: center;
}
.ctrls :deep(.atp-btn) {
  width: 28px;
  height: 28px;
  padding: 0;
  display: grid;
  place-items: center;
  line-height: 0;
}
.ctrls button {
  width: 32px;
  height: 32px;
  padding: 0;
  background: none;
  border: 0;
  color: inherit;
  cursor: pointer;
  opacity: 0.72;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  line-height: 0;
}
.ctrls button:hover {
  opacity: 1;
  background: var(--hover);
}
.ctrls button.on {
  opacity: 1;
  color: var(--accent);
}
.ctrls .big {
  opacity: 1;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: var(--solid);
  color: var(--solid-text);
}
.ctrls button:focus-visible {
  outline: none;
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 52%, transparent);
}
.ctrls .big:focus-visible {
  box-shadow:
    0 0 0 2px color-mix(in srgb, var(--accent) 58%, transparent),
    0 0 22px color-mix(in srgb, var(--accent) 18%, transparent);
}
.ctrls .big :deep(svg),
.ctrls .big > * {
  display: block;
}
/* 三角形居中显示 */
.ctrls .big .play-icon {
  transform: none;
}
.ctrls .big:hover {
  background: color-mix(in srgb, var(--solid) 86%, var(--accent));
}
.progress {
  display: flex;
  gap: 8px;
  align-items: center;
  width: 100%;
  font-size: 12px;
  color: var(--muted);
}
.time {
  font-variant-numeric: tabular-nums;
  min-width: 36px;
  text-align: center;
}
.seek {
  position: relative;
  flex: 1;
  height: 16px;
  cursor: pointer;
  touch-action: none;
  /* 禁止任何过渡，避免填充宽度动画造成左右抖 */
  transition: none;
}
.seek-rail,
.seek-fill {
  position: absolute;
  left: 0;
  right: 0;
  top: 1px;
  height: 2px;
  margin-top: 0;
  border-radius: 0;
  transition: none;
  pointer-events: none;
}
.seek-rail {
  background: var(--border);
}
.seek-fill {
  right: auto;
  width: 100%;
  background: var(--accent);
  transform: scaleX(0);
  transform-origin: left center;
  will-change: transform;
}
.seek-thumb {
  position: absolute;
  top: 50%;
  width: 12px;
  height: 12px;
  margin: -6px 0 0 -6px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 2px var(--bg);
  left: 0%;
  transition: none;
  pointer-events: none;
  will-change: left;
}
.err {
  color: #c62f2f;
  font-size: 12px;
}
.vol {
  display: flex;
  gap: 8px;
  align-items: center;
  justify-content: flex-end;
  color: var(--muted);
  min-width: 0;
}
.vol-seek {
  position: relative;
  width: 90px;
  height: 16px;
  cursor: pointer;
  touch-action: none;
  transition: none;
  flex-shrink: 0;
}
.vol-seek .seek-rail,
.vol-seek .seek-fill {
  position: absolute;
  left: 0;
  right: 0;
  top: 50%;
  height: 4px;
  margin-top: -2px;
  border-radius: 2px;
  transition: none;
  pointer-events: none;
}
.vol-seek .seek-rail {
  background: var(--border);
}
.vol-seek .seek-fill {
  right: auto;
  width: 100%;
  background: var(--accent);
  transform: scaleX(0);
  transform-origin: left center;
  will-change: transform;
}
.vol-seek .seek-thumb {
  position: absolute;
  top: 50%;
  width: 12px;
  height: 12px;
  margin: -6px 0 0 -6px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 2px var(--bg);
  left: 0%;
  transition: none;
  pointer-events: none;
  will-change: left;
}
.pct {
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  min-width: 36px;
  text-align: right;
  color: var(--muted);
}
.queue {
  min-width: 40px;
  text-align: right;
}

/* 手机：底部迷你播放条（封面+标题+播放/下一首）；播放页打开时展开完整控制 */
/* 进度条：整条贴在最上面，通栏，不显示时间数字 */
.bar {
  position: relative;
  padding-top: 14px;
}
.progress {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  margin: 0;
  /* 留点边，滑动圆点不会在两端被切掉 */
  padding: 0 6px;
}
.progress .time {
  display: none;
}
.seek {
  height: 16px;
}

/* ---------- 播放页模式（全屏歌词页打开时）：版式参考网易云播放页底栏 ---------- */
.bar.full {
  padding-top: 16px;
}
.bar.full .cover {
  display: none;
}
.bar.full .now {
  gap: 8px;
}
.bar.full .title {
  font-size: 15px;
}
/* 控制键绝对居中，播放键做成圆形 */
.bar.full .ctrls {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  gap: 14px;
}
.bar.full .ctrls .big {
  width: 44px;
  height: 44px;
  border-radius: 50%;
}
.bar.full .err {
  display: none;
}
/* 进度条不显示圆点，保持一条干净的线 */
.progress .seek-thumb {
  display: none;
}

@media (max-width: 700px) {
  .bar {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px;
    padding: 6px 8px;
  }
  .vol { display: none; }
  .cover { width: 42px; height: 42px; }
  .heart { padding: 10px; }
  .center .progress, .ctrls .opt { display: none; }
  .ctrls button { min-width: 44px; min-height: 44px; }
  .ctrls .big { width: 44px; height: 44px; border-radius: 16px; }
  .err { display: none; }
  .bar.full {
    grid-template-columns: minmax(0, 1fr);
    padding: 8px 16px calc(12px + env(safe-area-inset-bottom));
  }
  .bar.full .now { display: none; }
  .bar.full .center .progress, .bar.full .ctrls .opt { display: flex; }
  .bar.full .ctrls { gap: 18px; }
  .bar.full .ctrls .big { width: 56px; height: 56px; }
  .bar.full .err { display: block; }
  .seek { height: 28px; }
  .seek-thumb { width: 16px; height: 16px; margin: -8px 0 0 -8px; }
}
</style>
