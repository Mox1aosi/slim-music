import { ref, watch, type Ref } from 'vue';

export interface ImmersivePalette {
  /** 主强调色：当前歌词、进度条、播放键 */
  accent: string;
  /** 辅助色：背景光晕 */
  secondary: string;
  /** 第三种光色，避免画面只有单一色相 */
  glow: string;
  /** 舞台底色 */
  base: string;
}

const CURATED: ImmersivePalette[] = [
  { accent: '#e9b45f', secondary: '#31547d', glow: '#5b8fd6', base: '#070b15' },
  { accent: '#f08a78', secondary: '#3d426f', glow: '#8e7bd8', base: '#0d0a13' },
  { accent: '#8ed7c3', secondary: '#245a67', glow: '#67a9d8', base: '#061114' },
  { accent: '#d9a6e8', secondary: '#56346c', glow: '#8a6bd1', base: '#100915' },
  { accent: '#f1c86b', secondary: '#5b5030', glow: '#d98b55', base: '#111008' },
  { accent: '#9fc4ff', secondary: '#2e4775', glow: '#7de0d4', base: '#080d18' },
];

const cache = new Map<string, ImmersivePalette>();

function hashString(value: string): number {
  let h = 2166136261;
  for (let i = 0; i < value.length; i++) {
    h ^= value.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

/** 封面取色失败时也有一组稳定的主题色，不会所有歌都变成同一种金色。 */
export function paletteForSeed(seed: string): ImmersivePalette {
  return CURATED[hashString(seed || 'slim-music') % CURATED.length];
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  return [h * 60, s, l];
}

function hsl(h: number, s: number, l: number): string {
  return `hsl(${Math.round(((h % 360) + 360) % 360)} ${Math.round(s * 100)}% ${Math.round(l * 100)}%)`;
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.referrerPolicy = 'no-referrer';
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error('cover load failed'));
    img.src = src;
  });
}

/**
 * 从封面缩略图里挑一个能用的主色。
 * 只做本地 canvas 采样，不上传图片；跨域 / 本地 asset 协议不允许读像素时由调用方回退。
 */
export async function extractCoverPalette(src: string): Promise<ImmersivePalette | null> {
  if (!src || typeof document === 'undefined') return null;
  const hit = cache.get(src);
  if (hit) return hit;

  try {
    const img = await loadImage(src);
    const canvas = document.createElement('canvas');
    canvas.width = 36;
    canvas.height = 36;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;

    type Bucket = { r: number; g: number; b: number; n: number; score: number };
    const buckets = new Map<number, Bucket>();
    for (let i = 0; i < data.length; i += 4) {
      const a = data[i + 3];
      if (a < 180) continue;
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      const max = Math.max(r, g, b);
      const min = Math.min(r, g, b);
      const lum = (max + min) / 2;
      // 近黑、近白和灰阶对舞台没什么用
      if (lum < 22 || lum > 242) continue;
      const sat = max === min ? 0 : (max - min) / (255 - Math.abs(max + min - 255));
      if (sat < 0.14) continue;
      const key = (Math.round(r / 24) << 16) | (Math.round(g / 24) << 8) | Math.round(b / 24);
      const bucket = buckets.get(key);
      if (bucket) {
        bucket.r += r;
        bucket.g += g;
        bucket.b += b;
        bucket.n++;
        bucket.score += 0.5 + sat;
      } else {
        buckets.set(key, { r, g, b, n: 1, score: 0.5 + sat });
      }
    }

    const ranked = [...buckets.values()]
      .map((bucket) => ({
        ...bucket,
        r: bucket.r / bucket.n,
        g: bucket.g / bucket.n,
        b: bucket.b / bucket.n,
      }))
      .sort((a, b) => b.score * Math.sqrt(b.n) - a.score * Math.sqrt(a.n));
    if (!ranked.length) return null;

    const pick = ranked[0];
    const [h, s, l] = rgbToHsl(pick.r, pick.g, pick.b);
    const accent = hsl(h, clamp(s * 1.12, 0.48, 0.88), clamp(l, 0.56, 0.7));

    let second = ranked.find((item) => {
      const [ih, is] = rgbToHsl(item.r, item.g, item.b);
      const diff = Math.abs(((ih - h + 540) % 360) - 180);
      return is > 0.12 && diff > 35;
    });
    if (!second) {
      second = {
        r: pick.b,
        g: pick.r,
        b: pick.g,
        n: 1,
        score: 1,
      };
    }
    const [h2, s2, l2] = rgbToHsl(second.r, second.g, second.b);
    const palette: ImmersivePalette = {
      accent,
      secondary: hsl(h2 + 18, clamp(s2 * 0.9, 0.32, 0.7), clamp(l2 * 0.72, 0.16, 0.34)),
      glow: hsl(h + 150, clamp(s * 0.9, 0.38, 0.72), 0.56),
      base: hsl(h + 8, 0.3, 0.055),
    };
    cache.set(src, palette);
    return palette;
  } catch {
    return null;
  }
}

/**
 * 封面变化时异步取色；取不到或还没取完时先用 seed 对应的固定主题，
 * 所以切歌永远不会出现空白或默认灰。
 */
export function useCoverPalette(cover: Ref<string>, seed: Ref<string>) {
  const palette = ref<ImmersivePalette>(paletteForSeed(seed.value));
  let token = 0;

  watch(
    [cover, seed],
    async ([src, key]) => {
      const own = ++token;
      palette.value = paletteForSeed(key);
      if (!src) return;
      const extracted = await extractCoverPalette(src);
      if (own === token && extracted) palette.value = extracted;
    },
    { immediate: true },
  );

  return palette;
}
