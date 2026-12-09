<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, type Component } from 'vue';
import { initSession, session } from './lib/session';
import { api } from './lib/api';
import { coverSrc } from './lib/format';
import { playList, player, togglePlay } from './lib/player';
import type { Playlist } from './lib/types';
import {
  go,
  page,
  pendingPlaylistId,
  refreshTick,
  sidebarCollapsed,
  sidebarPlaylistsTick,
} from './lib/nav';
import { bindTrayBridge } from './lib/tray';
import { isMobile } from './lib/native';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { convertFileSrc } from '@tauri-apps/api/core';
import { toastText } from './lib/toast';
import { bgDataUrl } from './lib/background';
import { checkForUpdates } from './lib/updater';
import PlayerBar from './components/PlayerBar.vue';
import TopBar from './components/TopBar.vue';
import Icon from './components/Icon.vue';
import BrandMark from './components/BrandMark.vue';
import DailyView from './views/DailyView.vue';
import SearchView from './views/SearchView.vue';
import LocalPlaylistsView from './views/LocalPlaylistsView.vue';
import LocalView from './views/LocalView.vue';
import MyPlaylistsView from './views/MyPlaylistsView.vue';
import ProfileView from './views/ProfileView.vue';
import SettingsView from './views/SettingsView.vue';
import NowPlayingView from './views/NowPlayingView.vue';

const pages: {
  key: string;
  label: string;
  icon: string;
  view: Component;
  /** 桌面侧栏里不显示 */
  hidden?: boolean;
  /** 手机底部导航里显示（即使 hidden） */
  mobile?: boolean;
}[] = [
  { key: 'daily', label: '每日推荐', icon: 'calendar', view: DailyView },
  // 搜索页只从顶栏搜索框进入，侧栏不再列出来
  { key: 'search', label: '搜索', icon: 'search', view: SearchView, hidden: true },
  { key: 'profile', label: '个人主页', icon: 'user', view: ProfileView },
  { key: 'localPlaylists', label: '播放列表', icon: 'music', view: LocalPlaylistsView },
  { key: 'local', label: '本地音乐', icon: 'folder', view: LocalView },
  // 手机端没有侧栏：自己的歌单收在这里，排在「本地音乐」右边
  { key: 'myplaylists', label: '我的歌单', icon: 'list', view: MyPlaylistsView, hidden: true, mobile: true },
  // 设置只从顶栏进入，侧栏不再列出
  { key: 'settings', label: '设置', icon: 'settings', view: SettingsView, hidden: true, mobile: true },
];
/** 侧栏只显示没标 hidden 的页面 */
const navPages = computed(() =>
  pages.filter((p) => (isMobile ? !p.hidden || p.mobile : !p.hidden)),
);
const ready = ref(false);
let splashTimer: number | undefined;

/** 自定义背景图片 */
const bgUrl = computed(() => {
  if (bgDataUrl.value) return bgDataUrl.value;
  const p = session.settings.backgroundImage;
  return p ? convertFileSrc(p) : '';
});
let syncTimer: number | undefined;
let unlistenFocus: (() => void) | undefined;

/** 侧栏「创建的歌单」：只列自己建的（含我喜欢的音乐） */
const myPlaylists = ref<Playlist[]>([]);
async function loadSidebarPlaylists() {
  try {
    // refresh=true：绕过磁盘缓存，直接和网易云同步（新建/删除的歌单立刻体现）
    const hit = await api.myPlaylists(true);
    myPlaylists.value = hit.data.filter((p) => p.owned);
  } catch {
    /* 断网时保留上一条列表 */
  }
}
function openSidebarPlaylist(p: Playlist) {
  pendingPlaylistId.value = p.id;
  go('profile');
}

/** 这张歌单是不是当前的播放来源 */
function isPlaylistActive(p: Playlist) {
  return player.sourceKey === `pl:${p.id}`;
}

/** 点封面：没在播就播这张，正在播就暂停/继续 */
async function onCoverClick(p: Playlist) {
  if (isPlaylistActive(p)) {
    togglePlay();
    return;
  }
  await playSidebarPlaylist(p);
}

/** 点封面小图标：直接播放整张歌单 */
async function playSidebarPlaylist(p: Playlist) {
  try {
    // 直接播时也要最新内容：网易云里刚加的歌能立即进队列
    const hit = await api.playlistTracks(p.id, true);
    if (hit.data.length) playList(hit.data, 0, p.name, `pl:${p.id}`);
  } catch {
    /* 拿不到就算了 */
  }
}

/** 把播放条实际高度写进 --player-h，全屏歌词页据此让出底部 */
const playerEl = ref<{ $el?: HTMLElement } | null>(null);
let ro: ResizeObserver | undefined;
onMounted(() => {
  const el = playerEl.value?.$el;
  if (!el) return;
  const apply = () => {
    const h = el.offsetHeight;
    // 布局还没算出来时别写 0，否则全屏歌词页会把播放条盖掉
    if (h > 0) document.documentElement.style.setProperty('--player-h', `${h}px`);
  };
  apply();
  ro = new ResizeObserver(apply);
  ro.observe(el);
});
onUnmounted(() => {
  ro?.disconnect();
  if (syncTimer) window.clearInterval(syncTimer);
  unlistenFocus?.();
});

// 顶栏刷新时侧栏歌单也跟着更新
watch(refreshTick, () => void loadSidebarPlaylists());
watch(sidebarPlaylistsTick, () => void loadSidebarPlaylists());
watch(() => session.profile?.userId, () => void loadSidebarPlaylists());

// 手机端左右滑动切换页面
let swipeX = 0;
let swipeY = 0;
let swiping = false;
function onTouchStart(e: TouchEvent) {
  if (!isMobile) return;
  // 裁剪框 / 弹层里拖动图片时不要触发换页
  const el = e.target as HTMLElement | null;
  if (el?.closest?.('.mask, [data-no-swipe]')) {
    swiping = false;
    return;
  }
  const t = e.touches[0];
  swipeX = t.clientX;
  swipeY = t.clientY;
  swiping = true;
}
function onTouchEnd(e: TouchEvent) {
  if (!isMobile || !swiping) return;
  swiping = false;
  const t = e.changedTouches[0];
  const dx = t.clientX - swipeX;
  const dy = t.clientY - swipeY;
  if (Math.abs(dx) < 70 || Math.abs(dy) > Math.abs(dx)) return;
  const keys = navPages.value.map((p) => p.key);
  const i = keys.indexOf(page.value);
  if (i < 0) return;
  const next = dx < 0 ? i + 1 : i - 1;
  if (next >= 0 && next < keys.length) go(keys[next]);
}

// 滚动条平时隐藏：谁在滚就给谁挂 is-scrolling，停手 0.7s 后摘掉
const scrollTimers = new WeakMap<HTMLElement, number>();
function onAnyScroll(e: Event) {
  const el = e.target as HTMLElement | null;
  if (!el || el.nodeType !== 1) return;
  el.classList.add('is-scrolling');
  const prev = scrollTimers.get(el);
  if (prev) window.clearTimeout(prev);
  scrollTimers.set(
    el,
    window.setTimeout(() => el.classList.remove('is-scrolling'), 700),
  );
}
onMounted(() => document.addEventListener('scroll', onAnyScroll, true));
onUnmounted(() => document.removeEventListener('scroll', onAnyScroll, true));

onMounted(async () => {
  splashTimer = window.setTimeout(() => (ready.value = true), 9000);
  await initSession().catch(console.error);
  await bindTrayBridge().catch(console.error);
  await loadSidebarPlaylists().catch(() => {});
  ready.value = true;
  if (splashTimer) window.clearTimeout(splashTimer);

  // 和网易云保持同步：每分钟拉一次，窗口重新聚焦时也拉一次
  syncTimer = window.setInterval(() => void loadSidebarPlaylists(), 60_000);
  if (!isMobile) {
    unlistenFocus = await getCurrentWindow()
      .onFocusChanged(({ payload }) => {
        if (payload) void loadSidebarPlaylists();
      })
      .catch(() => undefined);
    window.setTimeout(() => void checkForUpdates({ silent: true }), 12_000);
  }
});
</script>

<template>
  <div
    class="app"
    :class="{
      'np-open': session.nowPlaying,
      'has-bg': !!bgUrl,
      'sidebar-collapsed': sidebarCollapsed,
    }"
  >
    <div v-if="bgUrl" class="app-bg" :style="{ backgroundImage: `url(${bgUrl})` }"></div>
    <TopBar v-if="!isMobile" />
    <nav class="nav">
      <a
        v-for="p in navPages"
        :key="p.key"
        :class="{ on: page === p.key }"
        :title="sidebarCollapsed ? p.label : undefined"
        @click="go(p.key)"
      >
        <Icon :name="p.icon" :size="15" />
        <span>{{ p.label }}</span>
      </a>
      <div class="nav-sep"></div>
      <div class="nav-label">创建的歌单</div>
      <div class="nav-pls">
        <a
          v-for="p in myPlaylists"
          :key="p.id"
          class="nav-pl"
          :title="sidebarCollapsed ? p.name : undefined"
          @click="openSidebarPlaylist(p)"
        >
          <span
            class="pl-cover-wrap"
            :class="{ playing: isPlaylistActive(p) }"
            :title="isPlaylistActive(p) ? (player.playing ? '暂停' : '播放') : '播放这张歌单'"
            @click.stop="onCoverClick(p)"
          >
            <img v-if="p.cover" class="pl-cover" :src="coverSrc(p.cover, '60y60')" alt="" />
            <span v-else class="pl-cover ph"></span>
            <!-- 正在播放：三条跳动的小竖条 -->
            <span class="pl-eq" :class="{ paused: !player.playing }"><i></i><i></i><i></i></span>
            <!-- 悬停：播放 / 暂停 -->
            <span class="pl-ic">
              <Icon :name="isPlaylistActive(p) && player.playing ? 'pause' : 'play'" :size="12" />
            </span>
          </span>
          <span class="pl-name">{{ p.name }}</span>
        </a>
      </div>
    </nav>
    <!-- 播放页必须放在「不滚动」的壳里：若放在 .content 内，列表滚动后 absolute 叠层会跑到视口外，看起来像打不开 -->
    <div class="main-col" @touchstart.passive="onTouchStart" @touchend.passive="onTouchEnd">
      <main class="content" :class="{ locked: session.nowPlaying }">
        <KeepAlive v-if="ready">
          <component
            :is="(pages.find((p) => p.key === page) ?? pages[0]).view"
            :key="page + (session.profile?.userId ?? 0)"
          />
        </KeepAlive>
      </main>
    </div>
    <PlayerBar ref="playerEl" class="player" />
    <!-- 全屏歌词页：盖住顶栏和侧边栏，只留底部播放条 -->
    <Transition name="np">
      <NowPlayingView v-if="session.nowPlaying" class="np-overlay" />
    </Transition>

    <!-- 全局小提示（收藏到歌单等操作后浮现，自动淡出） -->
    <Transition name="toast">
      <div v-if="toastText" class="app-toast">{{ toastText }}</div>
    </Transition>

    <Transition name="splash">
      <div v-if="!ready" class="splash">
        <div class="splash-inner">
          <BrandMark :size="56" />
          <div class="splash-name">SlimMusic</div>
          <div class="splash-line"><i></i></div>
        </div>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.splash {
  position: fixed;
  inset: 0;
  z-index: 2000;
  display: grid;
  place-items: center;
  background: color-mix(in srgb, var(--bg) 92%, #000 8%);
  backdrop-filter: blur(34px) saturate(1.1);
}
.splash-inner {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
}
.splash-inner :deep(.brand-mark) {
  animation: splash-pop 0.8s cubic-bezier(0.2, 0.85, 0.25, 1) both;
}
.splash-name {
  color: var(--muted);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.22em;
  text-transform: uppercase;
}
.splash-line {
  width: 112px;
  height: 2px;
  overflow: hidden;
  border-radius: 99px;
  background: var(--border);
}
.splash-line i {
  display: block;
  width: 42%;
  height: 100%;
  border-radius: inherit;
  background: var(--text);
  animation: splash-slide 1.1s ease-in-out infinite;
}
.splash-leave-active {
  transition: opacity 0.38s ease;
}
.splash-leave-to {
  opacity: 0;
}
@keyframes splash-slide {
  0% {
    transform: translateX(-110%);
  }
  100% {
    transform: translateX(350%);
  }
}
@keyframes splash-pop {
  from {
    opacity: 0;
    transform: scale(0.92);
  }
  to {
    opacity: 1;
    transform: scale(1);
  }
}
</style>
