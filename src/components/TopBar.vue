<script setup lang="ts">
// 常驻顶栏（自绘标题栏）：logo / 搜索 / 个人主页入口 / 会员标 / 私信 / 窗口按钮。
// 窗口去掉了系统边框（decorations:false），所以拖动、双击最大化都靠 data-tauri-drag-region。
import { onUnmounted, ref } from 'vue';
import { coverSrc } from '../lib/format';
import {
  back,
  canGoBack,
  go,
  requestRefresh,
  searchQuery,
  sidebarCollapsed,
  toggleSidebar,
} from '../lib/nav';
import { session } from '../lib/session';
import Icon from './Icon.vue';
import BrandMark from './BrandMark.vue';
import WindowButtons from './WindowButtons.vue';
import MessagePanel from './MessagePanel.vue';

const kw = ref('');
const toast = ref('');
const msgOpen = ref(false);
let toastTimer: number | undefined;

function say(msg: string) {
  toast.value = msg;
  if (toastTimer) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (toast.value = ''), 2200);
}

function submit() {
  const q = kw.value.trim();
  if (!q) return;
  searchQuery.value = q;
  go('search');
}

onUnmounted(() => {
  if (toastTimer) window.clearTimeout(toastTimer);
});
</script>

<template>
  <header class="topbar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region @click="go('daily')">
      <BrandMark class="logo" :size="18" />
      <span class="app-name">SlimMusic</span>
    </div>

    <div class="bar-main" data-tauri-drag-region>
      <button
        class="icon-btn sidebar-toggle"
        :title="sidebarCollapsed ? '展开侧栏' : '收起侧栏'"
        :aria-expanded="!sidebarCollapsed"
        @click="toggleSidebar"
      >
        <Icon :name="sidebarCollapsed ? 'sidebar-open' : 'sidebar-close'" :size="16" />
      </button>

      <button
        class="icon-btn nav-back"
        title="返回上一页"
        :disabled="!canGoBack"
        @click="back()"
      >
        <Icon name="back" :size="16" />
      </button>

      <div class="search">
        <Icon name="search" :size="14" />
        <input
          v-model="kw"
          type="text"
          placeholder="搜索歌曲、歌手、专辑"
          spellcheck="false"
          @keydown.enter="submit"
        />
      </div>

      <div class="right" data-tauri-drag-region>
      <button class="who" title="个人主页" @click="go('profile')">
        <img
          v-if="session.profile?.avatar"
          class="avatar"
          :src="coverSrc(session.profile.avatar, '60y60')"
          alt=""
        />
        <span v-else class="avatar ph"><Icon name="user" :size="12" /></span>
        <span class="nick">{{ session.profile?.nickname || '未登录' }}</span>
      </button>

      <button class="icon-btn" title="刷新" @click="requestRefresh">
        <Icon name="refresh" :size="15" />
      </button>

      <button class="icon-btn" title="设置" @click="go('settings')">
        <Icon name="settings" :size="15" />
      </button>

      <button class="icon-btn" title="私信" @click="msgOpen = true">
        <Icon name="chat" :size="15" />
        <i class="badge"></i>
      </button>

      <span class="sep"></span>

        <WindowButtons />
      </div>
    </div>

    <transition name="fade">
      <div v-if="toast" class="toast">{{ toast }}</div>
    </transition>

    <MessagePanel v-if="msgOpen" @close="msgOpen = false" />
  </header>
</template>

<style scoped>
.topbar {
  /* 关键：横跨整个窗口，否则会挤在侧栏那一列里，右侧按钮贴不到最右边 */
  grid-column: 1 / -1;
  grid-row: 1;
  position: relative;
  display: grid;
  /* 左边留给侧栏区域，宽度和 .app 的 --sidebar-w 同步 */
  grid-template-columns: var(--sidebar-w, 196px) minmax(0, 1fr);
  align-items: center;
  height: 52px;
  padding-left: 16px;
  background: transparent;
  user-select: none;
  -webkit-user-select: none;
  transition: grid-template-columns var(--sidebar-anim-duration) var(--sidebar-anim-ease);
}
.bar-main {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 100%;
  padding-left: 16px;
  min-width: 0;
}
.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  cursor: pointer;
  flex-shrink: 0;
  transition: gap var(--sidebar-anim-duration) var(--sidebar-anim-ease);
}
.logo {
  opacity: 0.96;
}
.app-name {
  font-weight: 650;
  font-size: 14.5px;
  letter-spacing: -0.01em;
  line-height: 1;
  max-width: 120px;
  overflow: hidden;
  white-space: nowrap;
  opacity: 1;
  transform: translateX(0);
  transition:
    max-width var(--sidebar-anim-duration) var(--sidebar-anim-ease),
    opacity 160ms ease,
    transform var(--sidebar-anim-duration) var(--sidebar-anim-ease);
}
:global(.app.sidebar-collapsed .app-name) {
  max-width: 0;
  opacity: 0;
  transform: translateX(-4px);
}
:global(.app.sidebar-collapsed .brand) {
  gap: 0;
}

.nav-back {
  width: 32px;
  height: 30px;
  padding: 0;
  border-radius: 9px;
  border: 1px solid var(--border);
  background: var(--hover);
  flex-shrink: 0;
  color: var(--muted);
}
.nav-back:disabled {
  opacity: 0.6;
  cursor: default;
}
.nav-back:disabled:hover {
  background: var(--hover);
}

.search {
  flex: 1;
  max-width: 320px;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 34px;
  padding: 0 12px;
  border: 1px solid var(--border);
  border-radius: 10px;
  color: var(--muted);
  background: var(--surface);
  transition: border-color 0.2s, background 0.2s;
}
.search:focus-within {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
  background: var(--surface-strong);
}
.search input {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  color: inherit;
  padding: 0;
  outline: none;
  font-size: 13px;
}
.search input::placeholder {
  color: var(--muted);
}

.right {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 4px;
  height: 100%;
  flex-shrink: 0;
}

/* 窗口变窄时按优先级收：先缩搜索框，再藏昵称，最后藏搜索框 */
@media (max-width: 1040px) {
  .search {
    max-width: 200px;
  }
  .who .nick {
    display: none;
  }
}
@media (max-width: 860px) {
  .search {
    display: none;
  }
}
.who {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 4px 8px;
  border: 0;
  background: none;
  color: inherit;
  border-radius: 10px;
  cursor: pointer;
  max-width: 240px;
}
.who:hover {
  background: var(--hover);
}
.avatar {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  background: var(--hover);
}
.avatar.ph {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.nick {
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.icon-btn {
  position: relative;
  width: 34px;
  height: 32px;
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  border-radius: 9px;
  display: grid;
  place-items: center;
  cursor: pointer;
}
.icon-btn:hover {
  background: var(--hover);
}
.sidebar-toggle {
  width: 30px;
  flex-shrink: 0;
  color: var(--muted);
}
.sidebar-toggle:hover {
  color: inherit;
}
.icon-btn.win {
  width: 52px;
  height: 48px;
  border-radius: 0;
  color: var(--muted);
}
.icon-btn.win:hover {
  border-radius: 8px;
}
.icon-btn.win:hover {
  background: var(--hover);
  color: inherit;
}
.icon-btn.win.close:hover {
  background: #e81123;
  color: #fff;
}
.badge {
  position: absolute;
  top: 6px;
  right: 7px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
}
.sep {
  width: 1px;
  height: 18px;
  background: var(--border);
  margin: 0 6px;
}

.toast {
  position: absolute;
  right: 16px;
  top: 52px;
  padding: 8px 14px;
  border-radius: 12px;
  background: rgba(0, 0, 0, 0.78);
  color: #fff;
  font-size: 13px;
  z-index: 50;
  pointer-events: none;
}
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.2s;
}
.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>
