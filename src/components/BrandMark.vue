<script setup lang="ts">
withDefaults(defineProps<{ size?: number }>(), { size: 18 });
</script>

<template>
  <svg
    class="brand-mark"
    :width="size"
    :height="size"
    viewBox="0 0 64 64"
    aria-hidden="true"
  >
    <rect width="64" height="64" rx="18" fill="#111114" />
    <g fill="#fff">
      <ellipse cx="25" cy="45" rx="9.5" ry="7.2" transform="rotate(-18 25 45)" />
      <rect x="32.5" y="15" width="5" height="29" rx="2.5" />
      <path d="M37.5 15c4.8 1.4 8.2 4.4 9.5 8.8-2.7-2.2-5.6-3.4-9.5-3.8V15z" />
    </g>
  </svg>
</template>

<style scoped>
.brand-mark {
  display: block;
  flex-shrink: 0;
}
</style>
