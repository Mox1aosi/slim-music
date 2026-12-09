<script setup lang="ts">
// 线性图标：统一 24 格网格 + 相同描边，和网易云那种细线风格更接近。
// 用 lucide-vue-next（ISC），只在用到时引入，保持调用方 API 不变：<Icon name="play" :size="16" />
import { computed } from 'vue';
import {
  ArrowRight,
  Calendar,
  ChevronDown,
  ChevronLeft,
  Folder,
  Heart,
  LayoutGrid,
  List,
  ListMusic,
  ListPlus,
  MessageSquare,
  Music2,
  Pause,
  PanelLeftClose,
  PanelLeftOpen,
  Play,
  Repeat,
  Repeat1,
  RefreshCw,
  Search,
  Sparkles,
  ThumbsUp,
  Settings,
  Shuffle,
  SkipBack,
  SkipForward,
  User,
  Users,
  Volume2,
  VolumeX,
} from 'lucide-vue-next';

const props = withDefaults(defineProps<{ name: string; size?: number | string }>(), {
  size: 16,
});

const MAP: Record<string, unknown> = {
  play: Play,
  pause: Pause,
  previous: SkipBack,
  next: SkipForward,
  shuffle: Shuffle,
  order: ArrowRight,
  repeat: Repeat,
  refresh: RefreshCw,
  'repeat-1': Repeat1,
  volume: Volume2,
  'volume-mute': VolumeX,
  search: Search,
  sparkles: Sparkles,
  settings: Settings,
  list: ListMusic,
  rows: List,
  grid: LayoutGrid,
  listplus: ListPlus,
  calendar: Calendar,
  folder: Folder,
  heart: Heart,
  'heart-solid': Heart,
  music: Music2,
  user: User,
  users: Users,
  chat: MessageSquare,
  thumb: ThumbsUp,
  back: ChevronLeft,
  down: ChevronDown,
  'sidebar-close': PanelLeftClose,
  'sidebar-open': PanelLeftOpen,
};

/** 需要自定义形状的图标（Lucide 的 pause 两根柱子间距太窄，小尺寸下会糊成一块） */
const CUSTOM: Record<string, string> = {
  pause:
    '<rect x="6.2" y="4" width="3.6" height="16" rx="1.3"/>' +
    '<rect x="14.2" y="4" width="3.6" height="16" rx="1.3"/>',
};

/** 这几个要实心才好看 */
const FILLED = new Set(['heart-solid', 'play', 'pause']);

const icon = computed(() => MAP[props.name] ?? Music2);
const custom = computed(() => CUSTOM[props.name] ?? '');
const filled = computed(() => FILLED.has(props.name));
</script>

<template>
  <svg
    v-if="custom"
    class="icon"
    viewBox="0 0 24 24"
    :width="size"
    :height="size"
    fill="currentColor"
    aria-hidden="true"
    focusable="false"
    v-html="custom"
  ></svg>
  <component
    v-else
    :is="icon"
    :size="size"
    :stroke-width="2"
    absolute-stroke-width
    :fill="filled ? 'currentColor' : 'none'"
    class="icon"
    aria-hidden="true"
    focusable="false"
  />
</template>

<style scoped>
.icon {
  display: inline-block;
  vertical-align: -0.125em;
  flex-shrink: 0;
}
</style>
