// 侧栏当前页面（模块级状态，任何视图都可跳转）
import { computed, ref } from 'vue';
import { closeNowPlaying } from './session';

export const page = ref('daily');

/** 桌面侧栏是否收起。窄屏底部导航不使用这个状态。 */
function readSidebarCollapsed(): boolean {
  try {
    return localStorage.getItem('slim.sidebar.collapsed') === '1';
  } catch {
    return false;
  }
}

export const sidebarCollapsed = ref(readSidebarCollapsed());

export function toggleSidebar() {
  sidebarCollapsed.value = !sidebarCollapsed.value;
  try {
    localStorage.setItem('slim.sidebar.collapsed', sidebarCollapsed.value ? '1' : '0');
  } catch {
    /* 本地存储不可用时只保留本次会话状态 */
  }
}

/** 顶栏搜索框 -> 搜索页 的共享关键词 */
export const searchQuery = ref('');

/** 侧栏点歌单 -> 让个人主页打开这张歌单 */
export const pendingPlaylistId = ref<number | null>(null);

/** 某个歌单的歌曲变了（加了/删了），打开着的歌单页去刷新 */
export const playlistTracksTick = ref(0);
export function bumpPlaylistTracks() {
  playlistTracksTick.value++;
}

/** 侧栏歌单列表需要重新拉取的信号 */
export const sidebarPlaylistsTick = ref(0);
export function bumpSidebarPlaylists() {
  sidebarPlaylistsTick.value++;
}

/** 顶栏刷新：+1 表示请求当前页重新加载数据 */
export const refreshTick = ref(0);
export function requestRefresh() {
  refreshTick.value++;
}

/** 当前页如果有内层详情（歌单/专辑/别人的主页），顶栏返回键先关它 */
let detailCloser: (() => boolean) | null = null;
export function setDetailCloser(fn: (() => boolean) | null) {
  detailCloser = fn;
}

/** 页面跳转历史，供顶栏「返回上一页」使用 */
export const history = ref<string[]>([]);

export const canGoBack = computed(() => history.value.length > 0);

export function go(key: string) {
  if (key !== page.value) {
    history.value.push(page.value);
    // 只留最近 50 条，别无限涨
    if (history.value.length > 50) history.value.shift();
  }
  page.value = key;
  // 播放页是叠在内容区上的：切侧栏时先退出，再显示目标页
  closeNowPlaying();
}

/** 返回上一页；优先关掉当前页的内层详情 */
export function back() {
  if (detailCloser && detailCloser()) return;
  const prev = history.value.pop();
  if (prev === undefined) return;
  page.value = prev;
  closeNowPlaying();
}
