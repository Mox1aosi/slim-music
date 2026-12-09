<script setup lang="ts">
import { isMobile } from '../lib/native';
// 通用歌曲列表。播放：把当前列表设为「播放队列」从该曲开始（不影响本机播放列表内容）。
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';
import type { Playlist, Track } from '../lib/types';
import { api } from '../lib/api';
import { current, enqueue, playList, player, togglePlay } from '../lib/player';
import { coverSrc, fmtTime } from '../lib/format';
import { isLiked, session, toggleLike } from '../lib/session';
import { bumpPlaylistTracks, bumpSidebarPlaylists } from '../lib/nav';
import {
  addTrackToLocal,
  localPl,
  refreshLocalPlaylists,
  removeTrackFromLocal,
} from '../lib/localPlaylists';
import Icon from './Icon.vue';

// 触屏没有双击习惯：移动端单击即播放
const PLAY_ON_SINGLE_CLICK = isMobile;

const props = withDefaults(
  defineProps<{
    tracks: Track[];
    /** 当前若在某本机播放列表内，右键可「从本列表删除」 */
    localPlaylistId?: string | null;
    showReorder?: boolean;
    /** 整列歌曲来自哪里，点播放时记进「来源」 */
    listLabel?: string;
  }>(),
  { localPlaylistId: null, showReorder: false, listLabel: '' },
);

const emit = defineEmits<{
  reorder: [{ from: number; to: number }];
}>();

const menu = reactive({
  show: false,
  x: 0,
  y: 0,
  index: -1,
  /** add（本机播放列表）| remove | nc（加到网易云）| ncr（从网易云移除）| null */
  sub: null as null | 'add' | 'remove' | 'nc' | 'ncr',
});

const busy = ref(false);

const menuTrack = computed(() =>
  menu.index >= 0 ? props.tracks[menu.index] ?? null : null,
);

function playAt(i: number) {
  playList(props.tracks, i, props.listLabel);
}

/** 点行首：正在播的那首就是暂停/继续，其它照旧从这首开始播 */
function onNoClick(i: number) {
  const t = props.tracks[i];
  if (t && current()?.id === t.id) {
    togglePlay();
    return;
  }
  playAt(i);
}
async function openMenu(e: MouseEvent, i: number) {
  if (!localPl.loaded) {
    try {
      await refreshLocalPlaylists();
    } catch {
      /* ignore */
    }
  }
  Object.assign(menu, { show: true, x: e.clientX, y: e.clientY, index: i, sub: null });
}
function closeMenu() {
  menu.show = false;
  menu.sub = null;
}

// 点菜单以外的任何地方 / 按 Esc / 滚动列表，都关掉菜单
function onDocPointerDown(e: PointerEvent) {
  if (!menu.show) return;
  const t = e.target as HTMLElement | null;
  if (t?.closest?.('.menu')) return;
  closeMenu();
}
function onDocKey(e: KeyboardEvent) {
  if (e.key === 'Escape') closeMenu();
}
function onDocScroll() {
  if (menu.show) closeMenu();
}
onMounted(() => {
  document.addEventListener('pointerdown', onDocPointerDown, true);
  document.addEventListener('keydown', onDocKey);
  document.addEventListener('scroll', onDocScroll, true);
});
onUnmounted(() => {
  document.removeEventListener('pointerdown', onDocPointerDown, true);
  document.removeEventListener('keydown', onDocKey);
  document.removeEventListener('scroll', onDocScroll, true);
});
function copyName() {
  const t = menuTrack.value;
  if (t) void navigator.clipboard.writeText(`${t.title} - ${t.artists.join('/')}`);
}
async function onLike(t: Track, e: Event) {
  e.stopPropagation();
  if (t.ncmId == null || !session.profile) return;
  try {
    await toggleLike(t.ncmId);
  } catch (err) {
    alert(String(err));
  }
}

/** 我的网易云歌单（只列自己创建的，别人/收藏的歌单不能往里加） */
const ncPls = ref<Playlist[]>([]);
const ncLoaded = ref(false);
const ncLoading = ref(false);

async function openNcSub() {
  menu.sub = 'nc';
  if (ncLoaded.value) return;
  ncLoading.value = true;
  try {
    const hit = await api.myPlaylists(false);
    ncPls.value = hit.data.filter((p) => p.owned && !p.isLiked);
    ncLoaded.value = true;
  } catch {
    ncPls.value = [];
  } finally {
    ncLoading.value = false;
  }
}

async function addToNc(pid: number) {
  const t = menuTrack.value;
  if (!t || t.ncmId == null || busy.value) return;
  busy.value = true;
  const name = ncPls.value.find((p) => p.id === pid)?.name ?? '歌单';
  try {
    await api.playlistAddTrack(pid, [t.ncmId]);
    bumpPlaylistTracks();
    bumpSidebarPlaylists();
    alert(`已添加到「${name}」`);
  } catch (e) {
    alert(String(e));
  } finally {
    busy.value = false;
    closeMenu();
  }
}

async function openNcRemove() {
  menu.sub = 'ncr';
  if (ncLoaded.value) return;
  ncLoading.value = true;
  try {
    const hit = await api.myPlaylists(false);
    ncPls.value = hit.data.filter((p) => p.owned && !p.isLiked);
    ncLoaded.value = true;
  } catch {
    ncPls.value = [];
  } finally {
    ncLoading.value = false;
  }
}

async function removeFromNc(pid: number) {
  const t = menuTrack.value;
  if (!t || t.ncmId == null || busy.value) return;
  busy.value = true;
  const name = ncPls.value.find((p) => p.id === pid)?.name ?? '歌单';
  try {
    await api.playlistRemoveTrack(pid, [t.ncmId]);
    bumpPlaylistTracks();
    bumpSidebarPlaylists();
    alert(`已从「${name}」移除`);
  } catch (e) {
    alert(String(e));
  } finally {
    busy.value = false;
    closeMenu();
  }
}

async function addTo(plId: string) {
  const t = menuTrack.value;
  if (!t || busy.value) return;
  busy.value = true;
  try {
    await addTrackToLocal(plId, t);
  } catch (e) {
    alert(String(e));
  } finally {
    busy.value = false;
    closeMenu();
  }
}

async function removeFrom(plId: string, useIndex: boolean) {
  const t = menuTrack.value;
  if (!t || busy.value) return;
  busy.value = true;
  try {
    await removeTrackFromLocal(plId, t.id, useIndex ? menu.index : undefined);
  } catch (e) {
    alert(String(e));
  } finally {
    busy.value = false;
    closeMenu();
  }
}

function move(i: number, dir: -1 | 1) {
  const to = i + dir;
  if (to < 0 || to >= props.tracks.length) return;
  emit('reorder', { from: i, to });
}
</script>

<template>
  <div class="list" @click="closeMenu">
    <div
      v-for="(t, i) in tracks"
      :key="t.id + '-' + i"
      class="row"
      :class="{ playing: current()?.id === t.id }"
      @click="PLAY_ON_SINGLE_CLICK && playAt(i)"
      @dblclick="playAt(i)"
      @contextmenu.prevent="openMenu($event, i)"
    >
      <button
        class="no"
        :title="current()?.id === t.id ? (player.playing ? '暂停' : '播放') : '从这首开始播放'"
        @click.stop="onNoClick(i)"
      >
        <template v-if="current()?.id === t.id">
          <!-- 正在播放：三条跳动的示波条，鼠标移上去变成暂停键 -->
          <span class="eq" :class="{ paused: !player.playing }"><i></i><i></i><i></i></span>
          <span class="p"><Icon :name="player.playing ? 'pause' : 'play'" :size="12" /></span>
        </template>
        <template v-else>
          <span class="n">{{ i + 1 }}</span>
          <span class="p"><Icon name="play" :size="12" /></span>
        </template>
      </button>
      <img v-if="t.cover" :src="coverSrc(t.cover)" class="cover" loading="lazy" @click.stop="playAt(i)" />
      <div v-else class="cover ph" @click.stop="playAt(i)"><Icon name="music" :size="16" /></div>
      <div class="main">
        <div class="title">{{ t.title }}</div>
        <div class="sub">{{ t.artists.join(' / ') || '未知歌手' }}</div>
      </div>
      <div class="album">{{ t.album }}</div>
      <button
        v-if="t.source === 'netease'"
        class="heart"
        :class="{ on: isLiked(t.ncmId), hide: !session.profile }"
        title="喜欢"
        @click="onLike(t, $event)"
      >
        <Icon :name="isLiked(t.ncmId) ? 'heart-solid' : 'heart'" :size="14" />
      </button>
      <span v-else class="heart spacer"></span>
      <div class="dur">{{ fmtTime(t.durationMs / 1000) }}</div>
      <div v-if="showReorder" class="ord">
        <button :disabled="i === 0" title="上移" @click.stop="move(i, -1)">↑</button>
        <button :disabled="i === tracks.length - 1" title="下移" @click.stop="move(i, 1)">↓</button>
      </div>
    </div>
    <div v-if="!tracks.length" class="empty">暂无歌曲</div>

    <div
      v-if="menu.show"
      class="menu"
      :style="{ left: menu.x + 'px', top: menu.y + 'px' }"
      @click.stop
    >
      <template v-if="!menu.sub">
        <div @click="playAt(menu.index); closeMenu()">从这首开始播放</div>
        <div @click="enqueue(tracks[menu.index]); closeMenu()">添加到播放队列末尾</div>
        <div
          v-if="menuTrack?.source === 'netease' && session.profile"
          @click="onLike(menuTrack!, $event); closeMenu()"
        >
          {{ isLiked(menuTrack?.ncmId) ? '取消喜欢' : '喜欢' }}
        </div>
        <div
          v-if="menuTrack?.source === 'netease' && session.profile"
          class="has-sub"
          @click="openNcSub()"
        >
          添加到网易云歌单 ▸
        </div>
        <div
          v-if="menuTrack?.source === 'netease' && session.profile"
          class="has-sub"
          @click="openNcRemove()"
        >
          从网易云歌单移除 ▸
        </div>
        <div class="has-sub" @click="menu.sub = 'add'">添加到播放列表 ▸</div>
        <div class="has-sub" @click="menu.sub = 'remove'">从播放列表删除 ▸</div>
        <div
          v-if="localPlaylistId"
          @click="removeFrom(localPlaylistId, true)"
        >
          从当前播放列表删除
        </div>
        <div @click="copyName(); closeMenu()">复制歌名</div>
      </template>
      <template v-else-if="menu.sub === 'nc'">
        <div class="back" @click="menu.sub = null">◂ 返回</div>
        <div v-if="ncLoading" class="muted-item">加载歌单…</div>
        <template v-else>
          <div v-if="!ncPls.length" class="muted-item">
            还没有自建歌单，请先在「我的歌单」里新建
          </div>
          <div v-for="p in ncPls" :key="p.id" @click="addToNc(p.id)">{{ p.name }}</div>
        </template>
      </template>
      <template v-else-if="menu.sub === 'ncr'">
        <div class="back" @click="menu.sub = null">◂ 返回</div>
        <div v-if="ncLoading" class="muted-item">加载歌单…</div>
        <template v-else>
          <div v-if="!ncPls.length" class="muted-item">还没有自建歌单</div>
          <div v-for="p in ncPls" :key="p.id" @click="removeFromNc(p.id)">{{ p.name }}</div>
        </template>
      </template>
      <template v-else-if="menu.sub === 'add'">
        <div class="back" @click="menu.sub = null">◂ 返回</div>
        <div v-if="!localPl.lists.length" class="muted-item">还没有播放列表，请先在「播放列表」里新建</div>
        <div v-for="p in localPl.lists" :key="p.id" @click="addTo(p.id)">{{ p.name }}</div>
      </template>
      <template v-else>
        <div class="back" @click="menu.sub = null">◂ 返回</div>
        <div v-if="!localPl.lists.length" class="muted-item">还没有播放列表</div>
        <div v-for="p in localPl.lists" :key="p.id" @click="removeFrom(p.id, false)">
          {{ p.name }}
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.list {
  width: 100%;
  min-width: 0;
}
.row {
  display: grid;
  /* 固定列宽：主标题列 1fr + minmax(0) 才能正确 ellipsis */
  grid-template-columns: 36px 40px minmax(0, 1fr) minmax(0, 22%) 28px 48px;
  gap: 10px;
  align-items: center;
  padding: 7px 10px;
  border-radius: 10px;
  user-select: none;
  min-width: 0;
}
.row:has(.ord) {
  grid-template-columns: 36px 40px minmax(0, 1fr) minmax(0, 20%) 28px 48px 36px;
}
.row:hover {
  background: var(--hover);
}
.row.playing {
  background: color-mix(in srgb, var(--accent) 7%, transparent);
}
.row.playing:hover {
  background: color-mix(in srgb, var(--accent) 10%, transparent);
}
.row.playing .title {
  color: var(--accent);
  font-weight: 600;
}
.no {
  background: none;
  border: 0;
  color: var(--muted);
  cursor: pointer;
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 10px;
  line-height: 0;
}
.no .p {
  display: none;
  color: var(--accent);
}
/* 正在播放的示波条 */
.no .eq {
  display: inline-flex;
  align-items: flex-end;
  gap: 2px;
  height: 13px;
}
.no .eq i {
  width: 2px;
  background: var(--accent);
  border-radius: 1px;
  animation: eq-bounce 0.9s ease-in-out infinite;
  transform-origin: bottom;
}
.no .eq i:nth-child(1) {
  height: 7px;
}
.no .eq i:nth-child(2) {
  height: 13px;
  animation-delay: 0.25s;
}
.no .eq i:nth-child(3) {
  height: 9px;
  animation-delay: 0.5s;
}
.no .eq.paused i {
  animation-play-state: paused;
}
@keyframes eq-bounce {
  0%,
  100% {
    transform: scaleY(0.45);
  }
  50% {
    transform: scaleY(1);
  }
}
.row:hover .no .n,
.row:hover .no .eq {
  display: none;
}
.row:hover .no .p {
  display: inline-flex;
}
.row:hover .no {
  background: var(--hover);
}
.cover {
  width: 40px;
  height: 40px;
  border-radius: 8px;
  object-fit: cover;
  cursor: pointer;
}
.ph {
  display: grid;
  place-items: center;
  background: var(--hover);
  color: var(--muted);
}
.main {
  min-width: 0;
  overflow: hidden;
}
.title,
.sub,
.album {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  min-width: 0;
}
.sub,
.album,
.dur {
  color: var(--muted);
  font-size: 12.5px;
}
.album {
  min-width: 0;
}
.heart {
  background: none;
  border: 0;
  color: var(--muted);
  cursor: pointer;
  padding: 4px;
  line-height: 0;
  opacity: 0;
}
.row:hover .heart,
.heart.on {
  opacity: 1;
}
.heart.on {
  color: var(--accent);
}
.heart.hide {
  visibility: hidden;
}
.heart.spacer {
  visibility: hidden;
  pointer-events: none;
}
.dur {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.ord {
  display: flex;
  flex-direction: column;
  gap: 0;
}
.ord button {
  background: none;
  border: 0;
  color: var(--muted);
  cursor: pointer;
  padding: 0 4px;
  line-height: 1.1;
  font-size: 11px;
}
.ord button:disabled {
  opacity: 0.3;
}
.empty {
  color: var(--muted);
  padding: 24px;
  text-align: center;
}
.menu {
  position: fixed;
  background: var(--surface-strong);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 4px;
  box-shadow: var(--shadow);
  backdrop-filter: blur(22px) saturate(1.2);
  z-index: 30;
  min-width: 180px;
  max-height: 70vh;
  overflow: auto;
}
.menu div {
  padding: 6px 14px;
  border-radius: 10px;
  cursor: pointer;
}
.menu div:hover {
  background: var(--hover);
}
.menu .back {
  color: var(--muted);
  font-size: 13px;
}
.menu .muted-item {
  color: var(--muted);
  cursor: default;
  font-size: 13px;
}
.menu .muted-item:hover {
  background: transparent;
}

@media (max-width: 700px) {
  .row {
    grid-template-columns: 44px minmax(0, 1fr) 40px;
    gap: 8px;
    padding: 8px 4px;
    min-height: 56px;
  }
  .row .no,
  .row .album,
  .row .dur,
  .row > .badge { display: none; }
  .row:has(.ord) { grid-template-columns: 44px minmax(0, 1fr) 40px 72px; }
  .cover { width: 44px; height: 44px; }
  .heart { min-width: 40px; min-height: 40px; }
}
</style>
