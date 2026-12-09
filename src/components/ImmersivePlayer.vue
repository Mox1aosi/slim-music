<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  current,
  cyclePlayMode,
  next,
  playMode,
  player,
  prev,
  seek,
  setVolume,
  togglePlay,
} from '../lib/player';
import { isLiked, session, toggleLike } from '../lib/session';
import { coverSrc, fmtTime } from '../lib/format';
import { useCoverPalette } from '../lib/palette';
import { getDesktopWallpaper } from '../lib/wallpaper';
import type { LyricLine } from '../lib/types';
import AddToPlaylist from './AddToPlaylist.vue';
import Icon from './Icon.vue';

const props = defineProps<{
  lines: LyricLine[];
  activeIdx: number;
  loading: boolean;
  error: string;
}>();

const emit = defineEmits<{ (e: 'close'): void }>();

const THEMES = [
  { id: 'glass', name: '磨砂', hint: '桌面壁纸 · 玻璃' },
  { id: 'aurora', name: '极光', hint: '封面取色 · 光晕' },
  { id: 'minimal', name: '极简', hint: '纯色 · 大字' },
  { id: 'card', name: '卡片', hint: '歌词 · 玻璃卡' },
  { id: 'neon', name: '霓虹', hint: '高饱和 · 流动光带' },
] as const;
type ThemeId = (typeof THEMES)[number]['id'];
const THEME_KEY = 'slim.immersive.theme';
const LYRIC_MODES = [
  { id: 'scroll', name: '滚动', hint: '连续歌词 · 上下渐隐' },
  { id: 'focus', name: '聚焦', hint: '上一句 · 当前 · 下一句' },
  { id: 'single', name: '逐句', hint: '一句一屏 · 大字' },
  { id: 'duet', name: '双行', hint: '当前 · 下一句' },
  { id: 'karaoke', name: '流光', hint: '霓虹扫光 · 逐字呼吸' },
  { id: 'cinema', name: '影院', hint: '宽银幕 · 电影字幕' },
  { id: 'wave', name: '波浪', hint: '3D 起伏 · 多行漂浮' },
  { id: 'typewriter', name: '打字', hint: '逐字敲出 · 光标闪烁' },
  { id: 'words', name: '逐词', hint: '词块弹入 · 呼吸节奏' },
  { id: 'glitch', name: '故障', hint: 'RGB 错位 · 闪入' },
] as const;
type LyricModeId = (typeof LYRIC_MODES)[number]['id'];
const LYRIC_KEY = 'slim.immersive.lyrics';

function loadTheme(): ThemeId {
  try {
    const saved = localStorage.getItem(THEME_KEY);
    if (saved && THEMES.some((item) => item.id === saved)) return saved as ThemeId;
  } catch {
    /* localStorage 不可用时用默认值 */
  }
  return 'glass';
}

const theme = ref<ThemeId>(loadTheme());
const themeOpen = ref(false);
const themeInfo = computed(
  () => THEMES.find((item) => item.id === theme.value) ?? THEMES[0],
);
function setTheme(id: ThemeId) {
  theme.value = id;
  themeOpen.value = false;
  try {
    localStorage.setItem(THEME_KEY, id);
  } catch {
    /* 忽略 */
  }
}

function loadLyricMode(): LyricModeId {
  try {
    const saved = localStorage.getItem(LYRIC_KEY);
    if (saved && LYRIC_MODES.some((item) => item.id === saved)) return saved as LyricModeId;
  } catch {
    /* localStorage 不可用时用默认值 */
  }
  return 'scroll';
}

const lyricMode = ref<LyricModeId>(loadLyricMode());
const lyricOpen = ref(false);
const lyricInfo = computed(
  () => LYRIC_MODES.find((item) => item.id === lyricMode.value) ?? LYRIC_MODES[0],
);
function setLyricMode(id: LyricModeId) {
  lyricMode.value = id;
  lyricOpen.value = false;
  try {
    localStorage.setItem(LYRIC_KEY, id);
  } catch {
    /* 忽略 */
  }
}

const rootEl = ref<HTMLElement | null>(null);
const wallpaper = ref<string | null>(null);
const showWallpaper = computed(() => theme.value === 'glass' && !!wallpaper.value);
const showCover = computed(
  () =>
    theme.value === 'aurora' ||
    theme.value === 'neon' ||
    (theme.value === 'glass' && !wallpaper.value),
);

let win: ReturnType<typeof getCurrentWindow> | null = null;
let restoreFullscreen = false;

const t = computed(() => current());
const artistText = computed(() => (t.value?.artists ?? []).join(' / ') || '未知歌手');
const cover = computed(() => coverSrc(t.value?.cover, '1000y1000'));
const coverOk = ref(true);
const seed = computed(() => t.value?.id ?? 'slim-music');
const palette = useCoverPalette(cover, seed);
const accent = computed(() =>
  theme.value === 'aurora' || theme.value === 'neon' ? palette.value.accent : '#ffffff',
);
const stageStyle = computed(() => ({
  '--imm-accent': accent.value,
  '--imm-accent-2': palette.value.secondary,
  '--imm-glow': palette.value.glow,
  '--imm-base': palette.value.base,
}));

watch(cover, () => (coverOk.value = true));

const visibleLines = computed(() => {
  if (!props.lines.length) return [];
  const active = Math.max(0, props.activeIdx);
  let start = Math.max(0, active - 7);
  let end = Math.min(props.lines.length, active + 8);
  if (lyricMode.value === 'single') {
    start = active;
    end = active + 1;
  } else if (lyricMode.value === 'focus') {
    start = Math.max(0, active - 1);
    end = Math.min(props.lines.length, active + 2);
  } else if (lyricMode.value === 'duet') {
    start = active;
    end = Math.min(props.lines.length, active + 2);
  } else if (
    lyricMode.value === 'karaoke' ||
    lyricMode.value === 'typewriter' ||
    lyricMode.value === 'words' ||
    lyricMode.value === 'glitch'
  ) {
    start = Math.max(0, active - 1);
    end = Math.min(props.lines.length, active + 2);
  } else if (lyricMode.value === 'cinema') {
    start = active;
    end = active + 1;
  } else if (lyricMode.value === 'wave') {
    start = Math.max(0, active - 3);
    end = Math.min(props.lines.length, active + 4);
  }
  return props.lines.slice(start, end).map((line, offset) => ({
    line,
    index: start + offset,
  }));
});

function lineClass(index: number): string {
  const active = Math.max(0, props.activeIdx);
  const distance = Math.max(-6, Math.min(6, index - active));
  return `d${distance}`;
}

function chars(text: string): string[] {
  return Array.from(text);
}

/** 中文按 1-2 字成词，英文按单词，保留空白以便模板里逐块显示。 */
function words(text: string): string[] {
  return text.match(/[A-Za-z0-9]+(?:['’][A-Za-z0-9]+)?|[\u4e00-\u9fff]{1,2}|\s+|[^\s]/gu) ?? [text];
}

const mode = computed(() => playMode());
const modeIcon = computed(
  () => ({ order: 'order', loop: 'repeat', one: 'repeat-1', shuffle: 'shuffle' })[mode.value],
);
const modeLabel = computed(
  () => ({ order: '顺序播放', loop: '列表循环', one: '单曲循环', shuffle: '随机播放' })[mode.value],
);

const seekEl = ref<HTMLElement | null>(null);
const fillEl = ref<HTMLElement | null>(null);
const thumbEl = ref<HTMLElement | null>(null);
let raf = 0;
let seeking = false;
let seekRatio = 0;

function ratioNow(): number {
  if (seeking) return seekRatio;
  const duration = player.duration;
  if (!duration || !Number.isFinite(duration) || duration <= 0) return 0;
  return Math.min(1, Math.max(0, player.currentTime / duration));
}

function paint(ratio: number) {
  if (fillEl.value) fillEl.value.style.transform = `scaleX(${ratio})`;
  if (thumbEl.value) thumbEl.value.style.left = `${ratio * 100}%`;
}

function tick() {
  paint(ratioNow());
  raf = requestAnimationFrame(tick);
}

function ratioFromEvent(event: PointerEvent): number {
  const el = seekEl.value;
  if (!el) return 0;
  const rect = el.getBoundingClientRect();
  if (rect.width <= 0) return 0;
  return Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
}

function onSeekDown(event: PointerEvent) {
  const el = seekEl.value;
  if (!el) return;
  el.setPointerCapture(event.pointerId);
  seeking = true;
  seekRatio = ratioFromEvent(event);
  paint(seekRatio);
}

function onSeekMove(event: PointerEvent) {
  if (!seeking) return;
  seekRatio = ratioFromEvent(event);
  paint(seekRatio);
}

function onSeekUp(event: PointerEvent) {
  if (!seeking) return;
  seekRatio = ratioFromEvent(event);
  seek(seekRatio * (player.duration || 0));
  seeking = false;
  paint(ratioNow());
}

async function onLike() {
  const id = t.value?.ncmId;
  if (id == null || !session.profile) return;
  try {
    await toggleLike(id);
  } catch (error) {
    console.warn('toggle like failed', error);
  }
}

function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    if (themeOpen.value || lyricOpen.value) {
      event.preventDefault();
      themeOpen.value = false;
      lyricOpen.value = false;
      return;
    }
    event.preventDefault();
    emit('close');
    return;
  }
  const target = event.target as HTMLElement | null;
  if (target?.closest('input, select, textarea, [contenteditable]')) return;
  if (event.code === 'Space') {
    event.preventDefault();
    togglePlay();
  } else if (event.key === 'ArrowRight') {
    event.preventDefault();
    seek(Math.min(player.duration || Infinity, player.currentTime + 5));
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault();
    seek(Math.max(0, player.currentTime - 5));
  } else if (event.key === 'ArrowUp') {
    event.preventDefault();
    setVolume(Math.min(1, player.volume + 0.05));
  } else if (event.key === 'ArrowDown') {
    event.preventDefault();
    setVolume(Math.max(0, player.volume - 0.05));
  }
}

function onDocPointerDown(event: PointerEvent) {
  if (!themeOpen.value && !lyricOpen.value) return;
  const target = event.target as HTMLElement | null;
  if (target?.closest('.imm-theme, .imm-lyric')) return;
  themeOpen.value = false;
  lyricOpen.value = false;
}

onMounted(async () => {
  window.addEventListener('keydown', onKey);
  document.addEventListener('pointerdown', onDocPointerDown, true);
  raf = requestAnimationFrame(tick);
  rootEl.value?.focus({ preventScroll: true });

  void getDesktopWallpaper().then((url) => {
    wallpaper.value = url;
  });

  try {
    win = getCurrentWindow();
    restoreFullscreen = !(await win.isFullscreen());
    if (restoreFullscreen) await win.setFullscreen(true);
    await win.setFocus();
    rootEl.value?.focus({ preventScroll: true });
  } catch {
    /* 浏览器预览或移动端不支持时忽略 */
  }
});

onUnmounted(() => {
  window.removeEventListener('keydown', onKey);
  document.removeEventListener('pointerdown', onDocPointerDown, true);
  cancelAnimationFrame(raf);
  if (win && restoreFullscreen) {
    void win.setFullscreen(false).catch(() => undefined);
  }
});
</script>

<template>
  <div
    ref="rootEl"
    class="imm"
    :class="[`theme-${theme}`, `lyric-${lyricMode}`]"
    :style="stageStyle"
    tabindex="-1"
    role="dialog"
    aria-modal="true"
    aria-label="沉浸式播放"
  >
    <div class="imm-backdrop" aria-hidden="true">
      <Transition name="imm-bg">
        <img
          v-if="showWallpaper"
          :key="wallpaper ?? ''"
          class="imm-wallpaper"
          :src="wallpaper ?? ''"
          alt=""
        />
      </Transition>
      <Transition name="imm-bg">
        <img
          v-if="showCover && cover && coverOk"
          :key="cover"
          class="imm-cover"
          :src="cover"
          alt=""
          @error="coverOk = false"
        />
      </Transition>
      <div class="imm-glass"></div>
      <div class="imm-wash"></div>
      <div class="imm-aurora"></div>
      <div class="imm-rings"><i></i><i></i><i></i></div>
      <div class="imm-vignette"></div>
    </div>

    <header class="imm-top">
      <button class="imm-exit" title="退出沉浸模式 (Esc)" @click="emit('close')">
        <Icon name="down" :size="18" />
        <span>退出沉浸</span>
        <kbd>Esc</kbd>
      </button>

      <div class="imm-now">
        <span class="imm-kicker">IMMERSIVE PLAYBACK</span>
        <span class="imm-track">{{ t?.title ?? '未在播放' }}</span>
        <span class="imm-artist">{{ artistText }}</span>
      </div>

      <div class="imm-top-right">
        <div class="imm-theme">
          <button
            class="imm-theme-btn"
            title="切换沉浸风格"
            @click="themeOpen = !themeOpen; lyricOpen = false"
          >
            <Icon name="sparkles" :size="14" />
            <span>{{ themeInfo.name }}</span>
          </button>
          <Transition name="imm-menu">
            <div v-if="themeOpen" class="imm-theme-menu">
              <button
                v-for="item in THEMES"
                :key="item.id"
                :class="{ on: theme === item.id }"
                @click="setTheme(item.id)"
              >
                <span class="imm-theme-name">{{ item.name }}</span>
                <span class="imm-theme-hint">{{ item.hint }}</span>
              </button>
            </div>
          </Transition>
        </div>
        <div class="imm-lyric">
          <button
            class="imm-theme-btn"
            title="切换歌词形式"
            @click="lyricOpen = !lyricOpen; themeOpen = false"
          >
            <Icon name="rows" :size="14" />
            <span>{{ lyricInfo.name }}</span>
          </button>
          <Transition name="imm-menu">
            <div v-if="lyricOpen" class="imm-theme-menu">
              <button
                v-for="item in LYRIC_MODES"
                :key="item.id"
                :class="{ on: lyricMode === item.id }"
                @click="setLyricMode(item.id)"
              >
                <span class="imm-theme-name">{{ item.name }}</span>
                <span class="imm-theme-hint">{{ item.hint }}</span>
              </button>
            </div>
          </Transition>
        </div>
        <span v-if="t" class="imm-source">
          {{ t.source === 'netease' ? '网易云' : '本地' }}
        </span>
      </div>
    </header>

    <main class="imm-stage" :class="{ empty: !lines.length }">
      <template v-if="lines.length">
        <div class="imm-focus" aria-hidden="true">
          <i></i><i></i><i></i>
        </div>
        <div class="imm-lyrics" aria-live="polite">
          <button
            v-for="item in visibleLines"
            :key="item.index"
            class="imm-line"
            :class="[lineClass(item.index), { on: item.index === activeIdx }]"
            :style="{ '--wave-i': item.index % 7 }"
            :aria-current="item.index === activeIdx ? 'true' : undefined"
            @click="seek(item.line.timeMs / 1000)"
          >
            <span class="imm-orig">
              <template v-if="item.index === activeIdx && lyricMode === 'typewriter'">
                <span
                  v-for="(ch, i) in chars(item.line.text)"
                  :key="i"
                  class="imm-char"
                  :style="{ '--char-i': i }"
                >{{ ch }}</span>
                <i class="imm-caret" aria-hidden="true"></i>
              </template>
              <template v-else-if="item.index === activeIdx && lyricMode === 'words'">
                <span
                  v-for="(word, i) in words(item.line.text)"
                  :key="i"
                  class="imm-word"
                  :class="{ space: !word.trim() }"
                  :style="{ '--word-i': i }"
                >{{ word }}</span>
              </template>
              <template v-else-if="item.index === activeIdx && lyricMode === 'glitch'">
                <span class="imm-glitch" :data-text="item.line.text">{{ item.line.text }}</span>
              </template>
              <template v-else>{{ item.line.text }}</template>
            </span>
            <span
              v-if="item.index === activeIdx && item.line.translation"
              class="imm-trans"
            >{{ item.line.translation }}</span>
          </button>
        </div>
      </template>

      <div v-else class="imm-empty">
        <div
          class="imm-cover-card"
          :class="{ 'has-cover': cover && coverOk }"
          :style="cover && coverOk ? { backgroundImage: `url(${cover})` } : undefined"
        >
          <div v-if="!cover || !coverOk" class="imm-cover-fallback">
            <Icon name="music" :size="54" />
          </div>
          <div class="imm-cover-shine"></div>
        </div>
        <div class="imm-eq" :class="{ paused: !player.playing }" aria-hidden="true">
          <i></i><i></i><i></i><i></i><i></i>
        </div>
        <h1>{{ t?.title ?? '未在播放' }}</h1>
        <p>{{ t ? artistText : '选择一首歌，开始沉浸聆听' }}</p>
        <span class="imm-empty-hint">
          {{ loading ? '正在载入歌词…' : error || '暂无歌词 · 沉浸聆听' }}
        </span>
      </div>
    </main>

    <footer class="imm-dock">
      <div class="imm-dock-row">
        <button class="imm-ctrl" title="上一首" @click="prev">
          <Icon name="previous" :size="18" />
        </button>
        <button
          class="imm-play"
          :title="player.playing ? '暂停' : '播放'"
          @click="togglePlay"
        >
          <Icon :name="player.playing ? 'pause' : 'play'" :size="23" />
        </button>
        <button class="imm-ctrl" title="下一首" @click="next()">
          <Icon name="next" :size="18" />
        </button>

        <div class="imm-dock-meta">
          <span class="imm-dock-title">{{ t?.title ?? '未在播放' }}</span>
          <span class="imm-dock-sub">{{ artistText }}</span>
        </div>

        <button class="imm-ctrl mode" :title="modeLabel" @click="cyclePlayMode">
          <Icon :name="modeIcon" :size="17" />
        </button>
        <AddToPlaylist :track="t" :size="17" />
        <button
          v-if="t?.source === 'netease' && session.profile"
          class="imm-ctrl like"
          :class="{ on: isLiked(t.ncmId) }"
          title="喜欢"
          @click="onLike"
        >
          <Icon :name="isLiked(t.ncmId) ? 'heart-solid' : 'heart'" :size="17" />
        </button>
      </div>

      <div class="imm-progress">
        <span>{{ fmtTime(player.currentTime) }}</span>
        <div
          ref="seekEl"
          class="imm-seek"
          role="slider"
          :aria-valuenow="player.currentTime"
          :aria-valuemax="player.duration || 0"
          tabindex="0"
          @pointerdown.prevent="onSeekDown"
          @pointermove="onSeekMove"
          @pointerup="onSeekUp"
          @pointercancel="onSeekUp"
        >
          <div class="imm-seek-rail"></div>
          <div ref="fillEl" class="imm-seek-fill"></div>
          <div ref="thumbEl" class="imm-seek-thumb"></div>
        </div>
        <span>{{ fmtTime(player.duration) }}</span>
      </div>
    </footer>

    <div class="imm-hint" aria-hidden="true">
      空格 播放/暂停 · ← → 快退/快进 · ↑ ↓ 音量 · Esc 退出
    </div>
  </div>
</template>

<style scoped>
.imm {
  --line-gap: clamp(72px, 9.2vh, 112px);
  position: fixed;
  inset: 0;
  z-index: 1000;
  overflow: hidden;
  color: #fff;
  background: var(--imm-base, #070b15);
  font-family: -apple-system, 'PingFang SC', 'Microsoft YaHei', 'Segoe UI', sans-serif;
  user-select: none;
}

.imm-backdrop,
.imm-cover,
.imm-wash,
.imm-aurora,
.imm-rings,
.imm-vignette {
  position: absolute;
  inset: 0;
  pointer-events: none;
}

.imm-backdrop {
  overflow: hidden;
}

.imm-cover {
  width: 116%;
  height: 116%;
  left: -8%;
  top: -8%;
  object-fit: cover;
  filter: blur(86px) saturate(1.58) brightness(0.56);
  transform: scale(1.12);
  opacity: 0.96;
}

.imm-wallpaper {
  width: 116%;
  height: 116%;
  left: -8%;
  top: -8%;
  object-fit: cover;
  filter: blur(34px) saturate(1.22) brightness(0.56);
  transform: scale(1.1);
  opacity: 0.96;
}

.imm-glass {
  position: absolute;
  inset: 0;
  opacity: 0;
  pointer-events: none;
}
.theme-glass .imm-glass {
  opacity: 1;
  background: rgba(7, 10, 16, 0.24);
  backdrop-filter: blur(38px) saturate(1.28);
  -webkit-backdrop-filter: blur(38px) saturate(1.28);
}
.theme-glass .imm-glass::after {
  content: '';
  position: absolute;
  inset: 0;
  opacity: 0.16;
  mix-blend-mode: soft-light;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='180' height='180'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='2'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='.5'/%3E%3C/svg%3E");
}

.imm-bg-enter-active,
.imm-bg-leave-active {
  transition: opacity 1.1s ease;
}
.imm-bg-enter-from,
.imm-bg-leave-to {
  opacity: 0;
}

.imm-wash {
  background:
    radial-gradient(ellipse at 50% 42%, transparent 0 22%, rgba(4, 7, 14, 0.14) 48%, rgba(4, 7, 14, 0.76) 100%),
    linear-gradient(180deg, rgba(4, 7, 14, 0.66) 0%, rgba(4, 7, 14, 0.16) 36%, rgba(4, 7, 14, 0.8) 100%);
}

.imm-aurora {
  inset: -20%;
  background:
    radial-gradient(circle at 20% 34%, color-mix(in srgb, var(--imm-accent) 32%, transparent) 0, transparent 34%),
    radial-gradient(circle at 78% 62%, color-mix(in srgb, var(--imm-glow) 28%, transparent) 0, transparent 38%),
    radial-gradient(circle at 50% 50%, color-mix(in srgb, var(--imm-accent-2) 25%, transparent) 0, transparent 44%);
  filter: blur(42px) saturate(1.2);
  animation: imm-aurora 20s ease-in-out infinite alternate;
  opacity: 0.92;
}

@keyframes imm-aurora {
  0% {
    transform: translate3d(-1.5%, -1%, 0) scale(1);
  }
  50% {
    transform: translate3d(1.5%, 2%, 0) scale(1.08) rotate(2deg);
  }
  100% {
    transform: translate3d(2.5%, -1.5%, 0) scale(1.02) rotate(-2deg);
  }
}

.imm-rings {
  display: grid;
  place-items: center;
  opacity: 0.5;
}
.imm-rings i {
  position: absolute;
  width: min(72vw, 780px);
  aspect-ratio: 1;
  border: 1px solid color-mix(in srgb, var(--imm-accent) 24%, transparent);
  border-radius: 50%;
  animation: imm-ring 26s linear infinite;
}
.imm-rings i:nth-child(1) {
  width: min(54vw, 560px);
  border-color: color-mix(in srgb, var(--imm-accent) 34%, transparent);
  animation-duration: 18s;
}
.imm-rings i:nth-child(2) {
  width: min(82vw, 900px);
  border-style: dashed;
  opacity: 0.5;
  animation-direction: reverse;
  animation-duration: 34s;
}
.imm-rings i:nth-child(3) {
  width: min(112vw, 1240px);
  opacity: 0.24;
  animation-duration: 48s;
}
@keyframes imm-ring {
  to {
    transform: rotate(360deg);
  }
}

.imm-vignette {
  box-shadow: inset 0 0 180px 60px rgba(0, 0, 0, 0.62);
}

.imm.theme-glass .imm-aurora,
.imm.theme-glass .imm-rings,
.imm.theme-minimal .imm-aurora,
.imm.theme-minimal .imm-rings,
.imm.theme-minimal .imm-glass,
.imm.theme-card .imm-aurora,
.imm.theme-card .imm-rings {
  display: none;
}

.imm.theme-minimal {
  background: #0a0a0c;
}
.imm.theme-minimal .imm-backdrop {
  background: radial-gradient(
    circle at 50% 36%,
    color-mix(in srgb, var(--imm-accent) 16%, transparent) 0,
    transparent 46%
  );
}
.imm.theme-minimal .imm-wash,
.imm.theme-minimal .imm-vignette {
  display: none;
}

.imm.theme-card {
  background: #0b0c10;
}
.imm.theme-card .imm-backdrop {
  background:
    radial-gradient(
      circle at 50% 18%,
      color-mix(in srgb, var(--imm-accent) 18%, transparent) 0,
      transparent 48%
    ),
    #0b0c10;
}
.imm.theme-card .imm-wash,
.imm.theme-card .imm-vignette {
  display: none;
}
.imm.theme-card .imm-stage {
  inset: 8% 9% 16%;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 32px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.065) 0%,
    rgba(255, 255, 255, 0.018) 100%
  );
  box-shadow: 0 30px 90px rgba(0, 0, 0, 0.35);
  backdrop-filter: blur(30px) saturate(1.2);
  -webkit-backdrop-filter: blur(30px) saturate(1.2);
}
.imm.theme-card .imm-lyrics {
  inset: 0;
}
.imm.theme-card .imm-line.on .imm-orig {
  font-size: clamp(30px, 4.2vw, 64px);
}
.imm.theme-card .imm-focus {
  opacity: 0.35;
}

.imm.theme-neon {
  background: #05040a;
}
.imm.theme-neon .imm-cover {
  filter: blur(64px) saturate(1.9) brightness(0.4);
  opacity: 0.82;
}
.imm.theme-neon .imm-aurora {
  opacity: 1;
  filter: blur(54px) saturate(1.8) contrast(1.08);
  mix-blend-mode: screen;
}
.imm.theme-neon .imm-rings {
  opacity: 0.82;
}
.imm.theme-neon .imm-rings i {
  border-color: color-mix(in srgb, var(--imm-accent) 52%, transparent);
  box-shadow: 0 0 26px color-mix(in srgb, var(--imm-accent) 22%, transparent);
}
.imm.theme-neon .imm-wash {
  background:
    radial-gradient(ellipse at 50% 48%, transparent 0 18%, rgba(4, 4, 12, 0.18) 48%, rgba(4, 4, 12, 0.78) 100%),
    linear-gradient(180deg, rgba(4, 4, 12, 0.72) 0%, rgba(4, 4, 12, 0.08) 42%, rgba(4, 4, 12, 0.82) 100%);
}
.imm.theme-neon .imm-vignette {
  box-shadow: inset 0 0 220px 70px rgba(0, 0, 0, 0.7);
}

.theme-glass .imm-wallpaper {
  filter: blur(24px) saturate(1.3) brightness(0.72);
  opacity: 0.95;
}
.theme-glass .imm-glass {
  background: rgba(7, 10, 16, 0.12);
  backdrop-filter: blur(24px) saturate(1.22);
  -webkit-backdrop-filter: blur(24px) saturate(1.22);
}
.theme-glass .imm-wash {
  background: linear-gradient(
    180deg,
    rgba(4, 7, 14, 0.46) 0%,
    rgba(4, 7, 14, 0.08) 38%,
    rgba(4, 7, 14, 0.52) 100%
  );
}
.theme-glass .imm-vignette {
  box-shadow: inset 0 0 150px 40px rgba(0, 0, 0, 0.45);
}

.imm-top {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  z-index: 4;
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  gap: 20px;
  padding: 22px 30px;
}

.imm-exit {
  justify-self: start;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-height: 38px;
  padding: 7px 12px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 999px;
  background: rgba(8, 11, 18, 0.34);
  color: rgba(255, 255, 255, 0.78);
  backdrop-filter: blur(18px);
  cursor: pointer;
  font-size: 12px;
  transition: background 0.2s, color 0.2s, border-color 0.2s;
}
.imm-exit:hover {
  background: rgba(255, 255, 255, 0.1);
  border-color: rgba(255, 255, 255, 0.22);
  color: #fff;
}
.imm-exit kbd {
  padding: 1px 5px;
  border: 1px solid rgba(255, 255, 255, 0.16);
  border-radius: 5px;
  font-family: inherit;
  font-size: 10px;
  opacity: 0.6;
}

.imm-now {
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  text-align: center;
  opacity: 0.82;
}
.imm-kicker {
  font-size: 9px;
  letter-spacing: 0.32em;
  color: color-mix(in srgb, var(--imm-accent) 70%, white);
  opacity: 0.72;
}
.imm-track {
  max-width: 48vw;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 14px;
  font-weight: 600;
}
.imm-artist {
  max-width: 48vw;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: rgba(255, 255, 255, 0.5);
}

.imm-top-right {
  justify-self: end;
  display: flex;
  align-items: center;
  gap: 10px;
  position: relative;
}

.imm-theme {
  position: relative;
}
.imm-lyric {
  position: relative;
}
.imm-theme-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 12px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  color: rgba(255, 255, 255, 0.78);
  font-size: 12px;
  cursor: pointer;
  backdrop-filter: blur(16px);
  transition: background 0.2s, color 0.2s, border-color 0.2s;
}
.imm-theme-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  border-color: rgba(255, 255, 255, 0.24);
  color: #fff;
}
.imm-theme-menu {
  position: absolute;
  top: calc(100% + 8px);
  right: 0;
  z-index: 30;
  width: 194px;
  max-height: min(70vh, 430px);
  overflow-y: auto;
  padding: 6px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 16px;
  background: rgba(12, 14, 20, 0.9);
  box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(24px) saturate(1.2);
}
.imm-theme-menu button {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  width: 100%;
  padding: 9px 12px;
  border: 0;
  border-radius: 10px;
  background: none;
  color: #fff;
  text-align: left;
  cursor: pointer;
}
.imm-theme-menu button:hover {
  background: rgba(255, 255, 255, 0.08);
}
.imm-theme-menu button.on {
  background: color-mix(in srgb, var(--imm-accent) 24%, transparent);
}
.imm-theme-name {
  font-size: 13px;
  line-height: 1.2;
}
.imm-theme-hint {
  margin-top: 2px;
  color: rgba(255, 255, 255, 0.45);
  font-size: 10px;
  line-height: 1.2;
}
.imm-menu-enter-active,
.imm-menu-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}
.imm-menu-enter-from,
.imm-menu-leave-to {
  opacity: 0;
  transform: translateY(-6px) scale(0.98);
}

/* ---------- 沉浸歌词排布 ---------- */
.imm.lyric-focus .imm-line.d-1 {
  --opacity: 0.34;
}
.imm.lyric-focus .imm-line.d1 {
  --opacity: 0.46;
}
.imm.lyric-focus .imm-line.on .imm-orig {
  font-size: clamp(40px, 5.6vw, 88px);
}

.imm.lyric-single .imm-line.on {
  --scale: 1;
}
.imm.lyric-single .imm-line.on .imm-orig {
  font-size: clamp(44px, 6.8vw, 108px);
  line-height: 1.18;
}
.imm.lyric-single .imm-trans {
  max-width: min(78vw, 1040px);
  margin-top: 18px;
  font-size: clamp(15px, 1.3vw, 22px);
}

.imm.lyric-duet .imm-line.on {
  --y: calc(var(--line-gap) * -0.54);
  --scale: 0.92;
}
.imm.lyric-duet .imm-line.d1 {
  --y: calc(var(--line-gap) * 0.52);
  --scale: 0.72;
  --opacity: 0.48;
}
.imm.lyric-duet .imm-line.on .imm-orig {
  font-size: clamp(38px, 5.2vw, 82px);
}

.imm.lyric-karaoke .imm-line.on .imm-orig {
  background: linear-gradient(
    90deg,
    #fff 0%,
    #fff 26%,
    color-mix(in srgb, var(--imm-accent) 86%, white) 45%,
    #fff 62%,
    #fff 100%
  );
  background-size: 240% 100%;
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
  -webkit-text-fill-color: transparent;
  filter: drop-shadow(0 0 22px color-mix(in srgb, var(--imm-accent) 36%, transparent));
  animation:
    imm-line-in 0.62s cubic-bezier(0.2, 0.85, 0.25, 1) both,
    imm-karaoke 4.2s linear infinite;
}

@keyframes imm-karaoke {
  to {
    background-position: -220% 0;
  }
}

.imm.lyric-cinema .imm-stage::before,
.imm.lyric-cinema .imm-stage::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  z-index: 3;
  height: clamp(42px, 8vh, 88px);
  pointer-events: none;
  background: linear-gradient(180deg, rgba(3, 4, 8, 0.88), transparent);
}
.imm.lyric-cinema .imm-stage::before {
  top: 0;
}
.imm.lyric-cinema .imm-stage::after {
  bottom: 0;
  transform: scaleY(-1);
}
.imm.lyric-cinema .imm-line.on {
  --y: calc(var(--line-gap) * 1.55);
}
.imm.lyric-cinema .imm-line.on .imm-orig {
  font-family: 'Segoe UI', 'PingFang SC', 'Microsoft YaHei', sans-serif;
  font-size: clamp(30px, 4.4vw, 68px);
  font-weight: 500;
  letter-spacing: 0.015em;
}
.imm.lyric-cinema .imm-trans {
  max-width: min(74vw, 940px);
  margin-top: 14px;
  font-size: clamp(14px, 1.2vw, 20px);
}

.imm.lyric-wave .imm-line {
  animation: imm-wave-float 5.2s ease-in-out infinite;
  animation-delay: calc(var(--wave-i, 0) * -0.35s);
  will-change: translate;
}
.imm.lyric-wave .imm-line.on .imm-orig {
  text-shadow:
    0 0 32px color-mix(in srgb, var(--imm-accent) 46%, transparent),
    0 8px 48px rgba(0, 0, 0, 0.55);
}
@keyframes imm-wave-float {
  0%,
  100% {
    translate: 0 0;
  }
  50% {
    translate: 0 -12px;
  }
}

.imm-char {
  display: inline-block;
  white-space: pre;
  animation: imm-char-in 0.42s cubic-bezier(0.2, 0.85, 0.25, 1) both;
  animation-delay: calc(var(--char-i, 0) * 28ms);
}
.imm-caret {
  display: inline-block;
  width: 2px;
  height: 0.88em;
  margin-left: 4px;
  vertical-align: -0.08em;
  border-radius: 2px;
  background: var(--imm-accent);
  animation: imm-caret 0.9s step-end infinite;
}
@keyframes imm-char-in {
  from {
    opacity: 0;
    filter: blur(7px);
    transform: translateY(9px) scale(0.92);
  }
  to {
    opacity: 1;
    filter: blur(0);
    transform: translateY(0) scale(1);
  }
}
@keyframes imm-caret {
  0%,
  48% {
    opacity: 1;
  }
  49%,
  100% {
    opacity: 0;
  }
}

.imm-word {
  display: inline-block;
  white-space: pre-wrap;
  animation: imm-word-in 0.5s cubic-bezier(0.18, 0.9, 0.22, 1) both;
  animation-delay: calc(var(--word-i, 0) * 58ms);
}
.imm-word.space {
  animation: none;
}
@keyframes imm-word-in {
  from {
    opacity: 0;
    transform: translateY(12px) scale(0.86);
    filter: blur(5px);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
    filter: blur(0);
  }
}

.imm-glitch {
  position: relative;
  display: inline-block;
  isolation: isolate;
  animation: imm-glitch-in 0.7s steps(2, end) both;
}
.imm-glitch::before,
.imm-glitch::after {
  content: attr(data-text);
  position: absolute;
  inset: 0;
  z-index: -1;
  pointer-events: none;
  opacity: 0.72;
}
.imm-glitch::before {
  color: #ff3d8d;
  transform: translate(-3px, 1px);
  clip-path: inset(0 0 54% 0);
  animation: imm-glitch-a 0.9s steps(2, end) infinite;
}
.imm-glitch::after {
  color: #4de8ff;
  transform: translate(3px, -1px);
  clip-path: inset(48% 0 0 0);
  animation: imm-glitch-b 0.8s steps(2, end) infinite;
}
@keyframes imm-glitch-in {
  0% {
    opacity: 0;
    transform: translateX(-12px) skewX(-4deg);
  }
  35% {
    opacity: 1;
    transform: translateX(5px) skewX(2deg);
  }
  60% {
    transform: translateX(-2px) skewX(-1deg);
  }
  100% {
    opacity: 1;
    transform: translateX(0) skewX(0);
  }
}
@keyframes imm-glitch-a {
  0%,
  100% {
    transform: translate(-3px, 1px);
  }
  50% {
    transform: translate(2px, -1px);
  }
}
@keyframes imm-glitch-b {
  0%,
  100% {
    transform: translate(3px, -1px);
  }
  50% {
    transform: translate(-2px, 1px);
  }
}

.imm-source {
  padding: 5px 10px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 999px;
  color: rgba(255, 255, 255, 0.58);
  font-size: 11px;
  backdrop-filter: blur(16px);
}

.imm-stage {
  position: absolute;
  inset: 0;
  z-index: 2;
}

.imm-lyrics {
  position: absolute;
  inset: 0;
}

.imm-line {
  --y: 0px;
  --scale: 1;
  --opacity: 0;
  --blur: 0px;
  position: absolute;
  left: 50%;
  top: 50%;
  z-index: 1;
  width: min(90vw, 1440px);
  margin: 0;
  padding: 10px 24px;
  border: 0;
  background: none;
  color: #fff;
  text-align: center;
  cursor: pointer;
  transform: translate(-50%, calc(-50% + var(--y))) scale(var(--scale));
  opacity: var(--opacity);
  filter: blur(var(--blur));
  transition:
    transform 0.7s cubic-bezier(0.22, 0.8, 0.2, 1),
    opacity 0.52s ease,
    filter 0.52s ease;
  will-change: transform, opacity, filter;
}
.imm-line:hover {
  opacity: max(var(--opacity), 0.52);
}

.imm-orig {
  display: block;
  font-family: 'Noto Serif SC', 'Source Han Serif SC', 'Songti SC', 'STSong', 'SimSun', serif;
  font-size: clamp(26px, 2.15vw, 38px);
  font-weight: 600;
  line-height: 1.3;
  letter-spacing: 0.025em;
  text-wrap: balance;
  text-shadow: 0 4px 28px rgba(0, 0, 0, 0.42);
}

.imm-trans {
  display: block;
  max-width: min(76vw, 960px);
  margin: 12px auto 0;
  color: color-mix(in srgb, var(--imm-accent) 74%, white);
  font-size: clamp(13px, 1.1vw, 18px);
  font-weight: 400;
  line-height: 1.45;
  letter-spacing: 0.04em;
  opacity: 0.78;
  text-wrap: balance;
}

.imm-line.on {
  --y: 0px;
  --scale: 1;
  --opacity: 1;
  --blur: 0px;
  z-index: 20;
  cursor: default;
}
.imm-line.on .imm-orig {
  font-size: clamp(38px, 5.1vw, 82px);
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: 0.015em;
  text-shadow:
    0 0 24px color-mix(in srgb, var(--imm-accent) 34%, transparent),
    0 6px 44px rgba(0, 0, 0, 0.52);
  animation: imm-line-in 0.62s cubic-bezier(0.2, 0.85, 0.25, 1) both;
}

@keyframes imm-line-in {
  from {
    opacity: 0;
    transform: translateY(10px) scale(0.985);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

.imm-line.d1 {
  --y: var(--line-gap);
  --scale: 0.86;
  --opacity: 0.34;
  --blur: 0.8px;
}
.imm-line.d-1 {
  --y: calc(var(--line-gap) * -1);
  --scale: 0.86;
  --opacity: 0.25;
  --blur: 0.8px;
}
.imm-line.d2 {
  --y: calc(var(--line-gap) * 2);
  --scale: 0.74;
  --opacity: 0.16;
  --blur: 1.7px;
}
.imm-line.d-2 {
  --y: calc(var(--line-gap) * -2);
  --scale: 0.74;
  --opacity: 0.12;
  --blur: 1.7px;
}
.imm-line.d3 {
  --y: calc(var(--line-gap) * 3);
  --scale: 0.64;
  --opacity: 0.07;
  --blur: 2.8px;
}
.imm-line.d-3 {
  --y: calc(var(--line-gap) * -3);
  --scale: 0.64;
  --opacity: 0.05;
  --blur: 2.8px;
}
.imm-line.d4,
.imm-line.d5,
.imm-line.d6,
.imm-line.d-4,
.imm-line.d-5,
.imm-line.d-6 {
  --opacity: 0;
  pointer-events: none;
}
.imm-line.d4,
.imm-line.d5,
.imm-line.d6 {
  --y: calc(var(--line-gap) * 4);
}
.imm-line.d-4,
.imm-line.d-5,
.imm-line.d-6 {
  --y: calc(var(--line-gap) * -4);
}

.imm-focus {
  position: absolute;
  left: 50%;
  top: 50%;
  width: min(76vw, 1120px);
  height: min(34vh, 260px);
  transform: translate(-50%, -50%);
  pointer-events: none;
  opacity: 0.58;
}
.imm-focus::before {
  content: '';
  position: absolute;
  left: 50%;
  top: 50%;
  width: 46%;
  height: 1px;
  transform: translate(-50%, -50%);
  background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--imm-accent) 54%, transparent), transparent);
}
.imm-focus i {
  position: absolute;
  left: 50%;
  top: 50%;
  border: 1px solid color-mix(in srgb, var(--imm-accent) 18%, transparent);
  border-radius: 50%;
  transform: translate(-50%, -50%);
  animation: imm-breathe 5.4s ease-in-out infinite;
}
.imm-focus i:nth-child(1) {
  width: 130px;
  height: 130px;
}
.imm-focus i:nth-child(2) {
  width: 260px;
  height: 260px;
  animation-delay: -1.8s;
  opacity: 0.55;
}
.imm-focus i:nth-child(3) {
  width: 420px;
  height: 420px;
  animation-delay: -3.6s;
  opacity: 0.26;
}
@keyframes imm-breathe {
  0%,
  100% {
    transform: translate(-50%, -50%) scale(0.96);
    opacity: 0.18;
  }
  50% {
    transform: translate(-50%, -50%) scale(1.06);
    opacity: 0.5;
  }
}

.imm-empty {
  position: absolute;
  left: 50%;
  top: 47%;
  width: min(90vw, 560px);
  transform: translate(-50%, -50%);
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}
.imm-cover-card {
  position: relative;
  width: min(42vw, 260px);
  aspect-ratio: 1;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 28px;
  background: rgba(255, 255, 255, 0.06);
  background-position: center;
  background-size: cover;
  box-shadow:
    0 30px 80px rgba(0, 0, 0, 0.52),
    0 0 70px color-mix(in srgb, var(--imm-accent) 18%, transparent);
}
.imm-cover-card::before {
  content: '';
  position: absolute;
  inset: -20%;
  border: 1px solid color-mix(in srgb, var(--imm-accent) 38%, transparent);
  border-radius: 50%;
  animation: imm-ring 30s linear infinite;
}
.imm-cover-card.has-cover::after {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.18), transparent 38% 64%, rgba(0, 0, 0, 0.2));
}
.imm-cover-fallback {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  color: color-mix(in srgb, var(--imm-accent) 62%, white);
  background:
    radial-gradient(circle at 32% 28%, color-mix(in srgb, var(--imm-accent) 28%, transparent), transparent 42%),
    radial-gradient(circle at 72% 70%, color-mix(in srgb, var(--imm-glow) 24%, transparent), transparent 44%),
    rgba(255, 255, 255, 0.04);
}
.imm-cover-shine {
  position: absolute;
  inset: 0;
  background: linear-gradient(115deg, transparent 32%, rgba(255, 255, 255, 0.13) 48%, transparent 62%);
  transform: translateX(-60%);
  animation: imm-shine 7s ease-in-out infinite;
}
@keyframes imm-shine {
  0%,
  55% {
    transform: translateX(-70%);
  }
  80%,
  100% {
    transform: translateX(70%);
  }
}

.imm-eq {
  display: flex;
  align-items: center;
  gap: 4px;
  height: 26px;
  margin-top: 30px;
}
.imm-eq i {
  width: 3px;
  height: 10px;
  border-radius: 99px;
  background: color-mix(in srgb, var(--imm-accent) 76%, white);
  animation: imm-eq 1.1s ease-in-out infinite;
}
.imm-eq i:nth-child(2) {
  height: 18px;
  animation-delay: -0.18s;
}
.imm-eq i:nth-child(3) {
  height: 13px;
  animation-delay: -0.36s;
}
.imm-eq i:nth-child(4) {
  height: 21px;
  animation-delay: -0.54s;
}
.imm-eq i:nth-child(5) {
  height: 12px;
  animation-delay: -0.72s;
}
.imm-eq.paused i {
  animation-play-state: paused;
  opacity: 0.4;
}
@keyframes imm-eq {
  0%,
  100% {
    transform: scaleY(0.5);
  }
  50% {
    transform: scaleY(1);
  }
}

.imm-empty h1 {
  margin: 18px 0 0;
  font-family: 'Noto Serif SC', 'Source Han Serif SC', 'Songti SC', 'STSong', 'SimSun', serif;
  font-size: clamp(26px, 3.2vw, 42px);
  line-height: 1.25;
}
.imm-empty p {
  margin: 8px 0 0;
  color: rgba(255, 255, 255, 0.58);
  font-size: 14px;
}
.imm-empty-hint {
  margin-top: 16px;
  color: color-mix(in srgb, var(--imm-accent) 62%, white);
  font-size: 12px;
  letter-spacing: 0.08em;
}

.imm-dock {
  position: absolute;
  left: 50%;
  bottom: max(24px, env(safe-area-inset-bottom));
  z-index: 6;
  width: min(690px, calc(100vw - 40px));
  padding: 12px 18px 10px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 24px;
  background: transparent;
  box-shadow:
    0 18px 50px rgba(0, 0, 0, 0.42),
    inset 0 1px 0 rgba(255, 255, 255, 0.06);
  transform: translateX(-50%);
  isolation: isolate;
}
.imm-dock::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  border-radius: inherit;
  background: rgba(7, 10, 17, 0.54);
  backdrop-filter: blur(28px) saturate(1.3);
  pointer-events: none;
}
.imm-dock-row {
  display: flex;
  align-items: center;
  gap: 4px;
}

.imm-ctrl,
.imm-play {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  border: 0;
  color: rgba(255, 255, 255, 0.7);
  background: none;
  cursor: pointer;
  line-height: 0;
  transition: color 0.2s, background 0.2s, transform 0.2s;
}
.imm-ctrl {
  width: 34px;
  height: 34px;
  border-radius: 50%;
}
.imm-ctrl:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.08);
}
.imm-ctrl.mode {
  color: color-mix(in srgb, var(--imm-accent) 76%, white);
}
.imm-ctrl.like.on {
  color: var(--imm-accent);
}

.imm-play {
  width: 44px;
  height: 44px;
  margin: 0 2px;
  border-radius: 50%;
  color: #10131a;
  background: color-mix(in srgb, var(--imm-accent) 88%, white);
  box-shadow: 0 0 24px color-mix(in srgb, var(--imm-accent) 28%, transparent);
}
.imm-play:hover {
  transform: scale(1.05);
  background: color-mix(in srgb, var(--imm-accent) 74%, white);
}
.imm-ctrl:focus-visible,
.imm-play:focus-visible {
  outline: none;
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--imm-accent) 56%, transparent);
}

.imm-dock-meta {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 0 12px;
}
.imm-dock-title,
.imm-dock-sub {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.imm-dock-title {
  font-size: 13px;
  font-weight: 600;
}
.imm-dock-sub {
  font-size: 10px;
  color: rgba(255, 255, 255, 0.42);
}

.imm-dock :deep(.atp-btn) {
  width: 34px;
  height: 34px;
  padding: 0;
  display: grid;
  place-items: center;
  border-radius: 10px;
  color: rgba(255, 255, 255, 0.7);
}
.imm-dock :deep(.atp-btn:hover) {
  color: #fff;
  background: rgba(255, 255, 255, 0.08);
}
.imm-dock :deep(.atp-menu) {
  color: #fff;
  background: rgba(8, 11, 18, 0.94);
  border-color: rgba(255, 255, 255, 0.14);
}
.imm-dock :deep(.atp-title) {
  color: rgba(255, 255, 255, 0.48);
}
.imm-dock :deep(.atp-item:hover) {
  background: rgba(255, 255, 255, 0.08);
}

.imm-progress {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
  color: rgba(255, 255, 255, 0.4);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.imm-progress > span {
  min-width: 34px;
  text-align: center;
}
.imm-seek {
  position: relative;
  flex: 1;
  height: 16px;
  cursor: pointer;
  touch-action: none;
}
.imm-seek-rail,
.imm-seek-fill {
  position: absolute;
  left: 0;
  right: 0;
  top: 7px;
  height: 2px;
  border-radius: 99px;
  pointer-events: none;
}
.imm-seek-rail {
  background: rgba(255, 255, 255, 0.14);
}
.imm-seek-fill {
  right: auto;
  width: 100%;
  background: color-mix(in srgb, var(--imm-accent) 84%, white);
  transform: scaleX(0);
  transform-origin: left center;
  box-shadow: 0 0 10px color-mix(in srgb, var(--imm-accent) 46%, transparent);
}
.imm-seek-thumb {
  position: absolute;
  left: 0;
  top: 50%;
  width: 9px;
  height: 9px;
  margin: -4.5px 0 0 -4.5px;
  border-radius: 50%;
  background: color-mix(in srgb, var(--imm-accent) 84%, white);
  box-shadow: 0 0 0 3px rgba(7, 10, 17, 0.7);
  pointer-events: none;
  opacity: 0;
  transition: opacity 0.2s;
}
.imm-seek:hover .imm-seek-thumb {
  opacity: 1;
}

.imm-hint {
  position: absolute;
  left: 50%;
  bottom: 8px;
  z-index: 5;
  transform: translateX(-50%);
  color: rgba(255, 255, 255, 0.28);
  font-size: 9px;
  letter-spacing: 0.04em;
  white-space: nowrap;
  pointer-events: none;
}

@media (max-width: 700px) {
  .imm {
    --line-gap: clamp(58px, 8.6vh, 82px);
  }
  .imm-top {
    grid-template-columns: 1fr auto;
    padding: calc(12px + env(safe-area-inset-top)) 14px 10px;
  }
  .imm-exit {
    min-height: 36px;
    padding: 6px 10px;
  }
  .imm-exit span,
  .imm-exit kbd,
  .imm-now,
  .imm-hint {
    display: none;
  }
  .imm-source {
    padding: 4px 9px;
  }
  .imm-theme-btn {
    width: 36px;
    padding: 0;
    justify-content: center;
  }
  .imm-theme-btn span {
    display: none;
  }
  .imm-top-right {
    gap: 6px;
  }
  .imm.theme-card .imm-stage {
    inset: calc(64px + env(safe-area-inset-top)) 8px
      calc(150px + env(safe-area-inset-bottom));
    border-radius: 24px;
  }
  .imm.theme-card .imm-line.on .imm-orig {
    font-size: clamp(26px, 7.4vw, 40px);
  }
  .imm-line {
    width: 100vw;
    padding: 8px 14px;
  }
  .imm-orig {
    font-size: clamp(20px, 5.6vw, 28px);
  }
  .imm-line.on .imm-orig {
    font-size: clamp(31px, 9.2vw, 46px);
  }
  .imm-trans {
    max-width: 90vw;
    margin-top: 9px;
    font-size: 13px;
  }
  .imm-line.d2,
  .imm-line.d-2 {
    --opacity: 0.08;
  }
  .imm-line.d3,
  .imm-line.d-3 {
    --opacity: 0;
  }
  .imm-focus {
    width: 100vw;
  }
  .imm-focus i:nth-child(3) {
    display: none;
  }
  .imm-empty {
    top: 43%;
  }
  .imm-cover-card {
    width: min(54vw, 220px);
    border-radius: 24px;
  }
  .imm-empty h1 {
    font-size: 24px;
  }
  .imm-dock {
    bottom: calc(10px + env(safe-area-inset-bottom));
    width: calc(100vw - 20px);
    padding: 10px 12px 8px;
    border-radius: 20px;
  }
  .imm-ctrl.mode,
  .imm-dock :deep(.atp),
  .imm-dock .like {
    display: none;
  }
  .imm-play {
    width: 48px;
    height: 48px;
  }
  .imm-dock-meta {
    padding: 0 10px;
  }
  .imm-dock-title {
    font-size: 12px;
  }
  .imm-dock-sub {
    font-size: 9px;
  }
  .imm-progress {
    margin-top: 4px;
  }
}

@media (max-height: 620px) {
  .imm {
    --line-gap: clamp(52px, 8.5vh, 72px);
  }
  .imm-dock {
    bottom: 10px;
  }
  .imm-hint {
    display: none;
  }
}

@media (prefers-reduced-motion: reduce) {
  .imm-aurora,
  .imm-rings i,
  .imm-focus i,
  .imm-cover-card::before,
  .imm-cover-shine,
  .imm-eq i,
  .imm-line.on .imm-orig {
    animation: none;
  }
  .imm-line,
  .imm-bg-enter-active,
  .imm-bg-leave-active {
    transition-duration: 0.01ms;
  }
}
</style>
