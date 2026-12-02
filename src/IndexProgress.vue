<script setup>
import { computed } from 'vue'
const props = defineProps({ counts: { type: Object, default: null }, enabled: Boolean, paused: Boolean, running: Boolean, scanning: Boolean, error: { type: String, default: '' }, folders: Number, compact: Boolean })
const total = computed(() => props.counts ? props.counts.indexed + props.counts.pending + props.counts.failed : 0)
const processed = computed(() => props.counts ? props.counts.indexed + props.counts.failed : 0)
const percent = computed(() => total.value ? Math.round(processed.value / total.value * 100) : 0)
const status = computed(() => {
  if (!props.enabled) return 'Disabled'
  if (props.error) return 'Needs attention'
  if (!props.folders) return 'Choose folders to start indexing'
  if (props.scanning) return 'Updating catalog…'
  if (props.running) return ''
  if (props.paused) return ''
  if (!props.counts) return 'Loading…'
  if (!total.value) return 'No photos to index'
  if (props.counts.failed && !props.counts.pending) return 'Completed with errors'
  if (props.counts.pending) return 'Waiting to index'
  return 'All photos indexed'
})
</script>
<template>
  <div :class="['progress-card', { compact, warning: error || (counts?.failed > 0) }]" role="status">
    <div v-if="!compact" class="progress-heading"><span v-if="status" class="status">{{ status }}</span><span v-if="counts && total" class="progress-count">{{ processed }} / {{ total }} <span v-if="!compact">processed</span></span></div>
    <div v-if="counts && total" :class="['track', { 'is-running': running && enabled && !paused }]" role="progressbar" :aria-label="`${running && enabled && !paused ? 'Indexing. ' : ''}Photos processed: ${processed} of ${total}`" :aria-valuenow="processed" :aria-valuemax="total" aria-valuemin="0"><div class="fill" :style="{ width: `${percent}%` }"></div></div>
    <span v-if="compact && counts" class="progress-count">{{ counts.indexed }} / {{ total }}</span>
    <div v-if="!compact && counts && total" class="breakdown"><span>{{ counts.indexed }} indexed</span><span>{{ counts.pending }} remaining</span><span :class="{ failed: counts.failed }">{{ counts.failed }} failed</span></div>
    
  </div>
</template>
<style scoped>
.progress-card.compact{display:flex;align-items:center;gap:10px;padding:0;background:transparent;border:0}.compact .progress-heading{display:contents}.compact .status{order:2;font-size:11px;white-space:nowrap}.compact .progress-count{order:1;font-size:11px}.compact .track{order:0;flex:1;min-width:35px;margin:0}.compact .compact-errors{order:3;margin:0;white-space:nowrap}
.progress-card{padding:13px 14px;background:#252b26;border:1px solid #39443b;border-radius:8px;color:#cbd6cd}.progress-card.compact{margin:0 12px 12px;padding:10px 12px}.progress-heading{display:flex;justify-content:space-between;align-items:center;gap:12px;font-size:12px}.status{display:flex;align-items:center;gap:8px;min-width:0}.dot{width:7px;height:7px;border-radius:50%;background:#a7cbb0;flex:none}.warning .dot{background:#e3a9a5}.dot.running{animation:pulse 1.5s ease-in-out infinite}.progress-count{font-variant-numeric:tabular-nums;white-space:nowrap;color:#aebbb0}.track{height:5px;background:#414d43;border-radius:10px;overflow:hidden;margin-top:10px}.fill{height:100%;background:#9fc7af;border-radius:inherit;transition:width .2s}.breakdown{display:flex;gap:14px;flex-wrap:wrap;margin-top:10px;color:#a7b4a9;font-size:11px}.failed,.compact-errors{color:#e6a5aa}.compact-errors{font-size:11px;margin-top:6px}@keyframes pulse{50%{opacity:.35}}@media(prefers-reduced-motion:reduce){.dot.running{animation:none}.fill{transition:none}}
.progress-card.compact{padding:0;background:transparent;border:0;margin:0}.compact .track{margin:0}
.track{position:relative}.track.is-running::after{content:'';position:absolute;inset:0;background:linear-gradient(100deg,transparent 20%,#d4f5ddaa 50%,transparent 80%);transform:translateX(-100%);animation:ripple 1.6s ease-in-out infinite}@keyframes ripple{to{transform:translateX(100%)}}@media(prefers-reduced-motion:reduce){.track.is-running::after{animation:none;transform:none;opacity:.35}}
</style>
