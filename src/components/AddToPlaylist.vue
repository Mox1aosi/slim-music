<script setup lang="ts">
// 「收藏到歌单」按钮 + 歌单下拉。歌词页和播放条各放一个，逻辑只在这里维护。
import { onMounted, onUnmounted, ref, watch } from 'vue';
import { api } from '../lib/api';
import { bumpPlaylistTracks, bumpSidebarPlaylists } from '../lib/nav';
import { showToast } from '../lib/toast';
import { session } from '../lib/session';
import type { Playlist, Track } from '../lib/types';
import Icon from './Icon.vue';

const props = withDefaults(defineProps<{ track: Track | null; size?: number }>(), { size: 17 });

const open = ref(false);
const lists = ref<Playlist[]>([]);
const busy = ref(false);
const loading = ref(false);
const anchor = ref<HTMLElement | null>(null);
const menu = ref<HTMLElement | null>(null);
const pos = ref({ left: 0, top: 0 });

function place() {
  const r = anchor.value?.getBoundingClientRect();
  if (!r) return;
  const w = 280;
  pos.value = {
    left: Math.max(8, Math.min(r.left, window.innerWidth - w - 12)),
    top: Math.max(8, Math.min(r.bottom + 6, window.innerHeight - 312)),
  };
}

function closable() {
  open.value = false;
}

async function toggle() {
  if (!props.track?.ncmId) return;
  open.value = !open.value;
  if (!open.value) return;
  place();
  loading.value = true;
  try {
    const hit = await api.myPlaylists(false);
    lists.value = hit.data.filter((p) => p.owned && !p.isLiked);
  } catch {
    lists.value = [];
  } finally {
    loading.value = false;
  }
}

async function pick(p: Playlist) {
  const id = props.track?.ncmId;
  if (id == null || busy.value) return;
  busy.value = true;
  try {
    await api.playlistAddTrack(p.id, [id]);
    bumpPlaylistTracks();
    bumpSidebarPlaylists();
    open.value = false;
    showToast(`已添加到「${p.name}」`);
  } catch (e) {
    open.value = false;
    showToast(String(e), 3000);
  } finally {
    busy.value = false;
  }
}

function onDocPointerDown(e: PointerEvent) {
  if (!open.value) return;
  const t = e.target as HTMLElement | null;
  if (anchor.value?.contains(t ?? null) || menu.value?.contains(t ?? null)) return;
  open.value = false;
}
function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') open.value = false;
}

// 换歌时收起菜单
watch(
  () => props.track?.id,
  () => (open.value = false),
);

onMounted(() => {
  document.addEventListener('pointerdown', onDocPointerDown, true);
  document.addEventListener('keydown', onKey);
});
onUnmounted(() => {
  document.removeEventListener('pointerdown', onDocPointerDown, true);
  document.removeEventListener('keydown', onKey);
});
</script>

<template>
  <span v-if="track?.source === 'netease' && session.profile" ref="anchor" class="atp">
    <button class="atp-btn" title="收藏到歌单" @click.stop="toggle">
      <Icon name="listplus" :size="size" />
    </button>

    <Teleport to="body">
      <div
        v-if="open"
        ref="menu"
        class="atp-menu"
        :style="{ left: pos.left + 'px', top: pos.top + 'px' }"
        @click.stop
      >
        <div class="atp-title">收藏到歌单</div>
        <div v-if="loading" class="atp-item muted">加载中…</div>
        <div v-else-if="!lists.length" class="atp-item muted">还没有自建歌单</div>
        <div
          v-for="p in lists"
          :key="p.id"
          class="atp-item"
          :class="{ disabled: busy }"
          @click="pick(p)"
        >
          {{ p.name }}
        </div>
      </div>
    </Teleport>
  </span>
</template>

<style scoped>
.atp {
  position: relative;
  display: inline-flex;
}
.atp-btn {
  background: none;
  border: 0;
  padding: 4px;
  color: var(--muted);
  cursor: pointer;
  display: inline-flex;
  border-radius: 8px;
  line-height: 0;
}
.atp-btn:hover {
  color: inherit;
  background: var(--hover);
}
.atp-menu {
  position: fixed;
  z-index: 1100;
  min-width: 180px;
  max-width: 280px;
  max-height: 300px;
  overflow-y: auto;
  padding: 6px;
  background: var(--surface-strong);
  border: 1px solid var(--border);
  border-radius: 12px;
  box-shadow: var(--shadow);
  backdrop-filter: blur(24px) saturate(1.2);
}
.atp-title {
  font-size: 12px;
  color: var(--muted);
  padding: 4px 10px 6px;
}
.atp-item {
  padding: 8px 12px;
  border-radius: 8px;
  font-size: 13px;
  cursor: pointer;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.atp-item:hover {
  background: var(--hover);
}
.atp-item.muted {
  color: var(--muted);
  cursor: default;
}
.atp-item.disabled {
  opacity: 0.6;
  pointer-events: none;
}
</style>
